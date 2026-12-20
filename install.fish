#!/usr/bin/env fish
# Installa (o disinstalla) Nimbus4Linux - driver HID via DKMS.
#
# Uso:
#   ./install.fish              installa driver, tool utente, tray, udev, icone e mapping SDL
#   ./install.fish --uninstall  rimuove tutto
set -g project_dir (cd (dirname (status filename)); and pwd)
set -g pkg nimbus4linux
set -g module nimbus4linux_hid
set -g pkg_version (grep -m1 '^version' $project_dir/Cargo.toml | cut -d'"' -f2)
set -g dkms_version (sed -n 's/^PACKAGE_VERSION="\([^"]*\)"/\1/p' $project_dir/kernel/dkms.conf)
if test "$pkg_version" != "$dkms_version"
    echo "Errore: versione in Cargo.toml ($pkg_version) diversa da kernel/dkms.conf ($dkms_version)" >&2
    exit 1
end
set -g src_dir /usr/src/$pkg-$pkg_version
set -g udev_rule /etc/udev/rules.d/99-nimbus4linux.rules
set -g sdl_mapping $HOME/.config/environment.d/50-nimbus4linux.conf
set -g bin_dir /usr/bin
set -g user_unit_dir $HOME/.config/systemd/user

function usage
    sed -n '2,6p' $project_dir/install.fish | sed 's/^# \{0,1\}//'
end

function check_dependencies
    set -l missing
    command -q dkms; or set -a missing dkms
    command -q cargo; or set -a missing cargo
    command -q git; or set -a missing git
    test -d /lib/modules/(uname -r)/build; or set -a missing "header del kernel"

    if test (count $missing) -eq 0
        echo "==> Dipendenze presenti"
        return 0
    end

    echo "==> Dipendenze mancanti: $missing"

    if command -q pacman
        echo "    Installo con pacman (serve sudo)..."
        sudo pacman -S --needed dkms cargo git
        or exit 1
        if not test -d /lib/modules/(uname -r)/build
            echo "    Header del kernel mancanti: installa il pacchetto *-headers del tuo kernel (es. linux-headers, linux-cachyos-headers)."
            sudo pacman -S --needed linux-headers
            or true
        end
    else if command -q apt-get
        echo "    Installo con apt (serve sudo)..."
        sudo apt-get update
        sudo apt-get install -y dkms git cargo build-essential "linux-headers-"(uname -r)
    else
        echo "Errore: installa manualmente dkms, cargo, git e gli header del kernel." >&2
        return 1
    end

    if not command -q dkms
        echo "Errore: dkms non disponibile dopo l'installazione." >&2
        return 1
    end
    return 0
end

function uninstall
    echo "==> Rimuovo i servizi utente"
    if systemctl --user show-environment >/dev/null 2>&1
        systemctl --user disable --now nimbus4linux-tray.service 2>/dev/null
        or true
        systemctl --user disable --now nimbus4linux.service 2>/dev/null
        or true
        systemctl --user daemon-reload
        or true
    end
    pkill -f '(target/release|/usr/bin)/nimbus4linux-tray' 2>/dev/null
    or true
    rm -f $user_unit_dir/nimbus4linux.service $user_unit_dir/nimbus4linux-tray.service

    echo "==> Rimuovo gli eseguibili userspace"
    sudo rm -f $bin_dir/nimbus4linux $bin_dir/nimbus4linux-tray

    echo "==> Rimuovo il modulo DKMS $pkg"
    for old_version in (sudo dkms status 2>/dev/null | sed -n "s#^$pkg/\([^,]*\),.*#\1#p" | sort -u)
        sudo dkms remove -m $pkg -v $old_version --all 2>/dev/null
        or true
    end
    sudo rm -rf $src_dir

    echo "==> Rimuovo la regola udev"
    sudo rm -f $udev_rule
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=hidraw

    echo "==> Rimuovo le icone"
    for size in 16 22 24 32 48 64 128 256
        sudo rm -f /usr/share/icons/hicolor/{$size}x{$size}/apps/nimbus4linux.png
    end
    sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null
    or true

    echo "==> Rimuovo il mapping SDL"
    rm -f $sdl_mapping

    echo
    echo "Disinstallazione completata. Riavvia (o riconnetti il controller) per scaricare il modulo."
end

function install_all
    check_dependencies
    or exit 1
    echo "==> Build degli eseguibili utente"
    cargo build --release --manifest-path $project_dir/Cargo.toml
    or exit 1

    echo "==> Installo gli eseguibili userspace in $bin_dir"
    sudo install -Dm755 $project_dir/target/release/nimbus4linux $bin_dir/nimbus4linux
    or exit 1
    sudo install -Dm755 $project_dir/target/release/nimbus4linux-tray $bin_dir/nimbus4linux-tray
    or exit 1

    echo "==> Installo le unit systemd utente"
    install -Dm644 $project_dir/systemd/nimbus4linux.service $user_unit_dir/nimbus4linux.service
    or exit 1
    install -Dm644 $project_dir/systemd/nimbus4linux-tray.service $user_unit_dir/nimbus4linux-tray.service
    or exit 1
    if systemctl --user show-environment >/dev/null 2>&1
        systemctl --user daemon-reload
        # Evita due tray contemporanei (es. avviato a mano).
        pkill -f '(target/release|/usr/bin)/nimbus4linux-tray' 2>/dev/null
        or true
        systemctl --user enable --now nimbus4linux-tray.service
        or echo "Avviso: impossibile abilitare il tray, fallo a mano con systemctl --user enable --now nimbus4linux-tray.service"
        echo "    tray abilitato; il daemon userspace resta disabilitato (confligge col driver kernel)."
    else
        echo "    sessione systemd utente non disponibile: unit installate ma non abilitate."
    end

    echo "==> Installo la regola udev"
    sudo install -Dm644 $project_dir/udev/99-nimbus4linux.rules $udev_rule
    or exit 1
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=hidraw

    echo "==> Installo le icone (tema hicolor)"
    for size in 16 22 24 32 48 64 128 256
        sudo install -Dm644 $project_dir/assets/nimbus4linux-$size.png /usr/share/icons/hicolor/{$size}x{$size}/apps/nimbus4linux.png
        or exit 1
    end
    sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null
    or true

    echo "==> Installo il mapping SDL per il controller (d-pad come hat)"
    install -Dm644 $project_dir/packaging/50-nimbus4linux.conf $sdl_mapping
    or exit 1

    echo "==> Installo il modulo $module via DKMS ($pkg/$pkg_version)"
    sudo mkdir -p $src_dir
    sudo install -m644 $project_dir/kernel/nimbus4linux_hid.c $src_dir/
    sudo install -m644 $project_dir/kernel/Makefile $src_dir/
    sudo install -m644 $project_dir/kernel/dkms.conf $src_dir/
    # Rimuove tutte le versioni DKMS del pacchetto: il modulo installato ha un
    # nome non versionato, quindi una versione vecchia blocca la nuova.
    for old_version in (sudo dkms status 2>/dev/null | sed -n "s#^$pkg/\([^,]*\),.*#\1#p" | sort -u)
        sudo dkms remove -m $pkg -v $old_version --all 2>/dev/null
        or true
    end
    sudo dkms add -m $pkg -v $pkg_version
    or exit 1
    sudo dkms install -m $pkg -v $pkg_version
    or sudo dkms install -m $pkg -v $pkg_version --force
    or exit 1

    echo
    echo "Installazione completata."
    echo "Riavvia il PC (o riconnetti il controller) perché il driver si agganci al Nimbus."
    echo "Verifica: ls /sys/bus/hid/drivers/nimbus4linux/ && evtest /dev/input/eventX"
end

switch "$argv[1]"
    case ''
        install_all
    case --uninstall
        uninstall
    case -h --help
        usage
    case '*'
        echo "Opzione sconosciuta: $argv[1]" >&2
        usage
        exit 1
end
