#!/usr/bin/env bash
# Installa (o disinstalla) Nimbus4Linux - driver HID via DKMS.
#
# Uso:
#   ./install.sh              installa driver, tool utente, tray, udev, icone e mapping SDL
#   ./install.sh --uninstall  rimuove tutto
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PKG="nimbus4linux"
MODULE="nimbus4linux_hid"
VERSION="$(grep -m1 '^version' "$PROJECT_DIR/Cargo.toml" | cut -d'"' -f2)"
DKMS_VERSION="$(sed -n 's/^PACKAGE_VERSION="\([^"]*\)"/\1/p' "$PROJECT_DIR/kernel/dkms.conf")"
if [ "$VERSION" != "$DKMS_VERSION" ]; then
    echo "Errore: versione in Cargo.toml ($VERSION) diversa da kernel/dkms.conf ($DKMS_VERSION)" >&2
    exit 1
fi
SRC_DIR="/usr/src/${PKG}-${VERSION}"
UDEV_RULE="/etc/udev/rules.d/99-nimbus4linux.rules"
SDL_MAPPING="$HOME/.config/environment.d/50-nimbus4linux.conf"
BIN_DIR="/usr/bin"
USER_UNIT_DIR="$HOME/.config/systemd/user"

usage() {
    sed -n '2,6p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'
}

check_dependencies() {
    local missing=()
    command -v dkms >/dev/null 2>&1 || missing+=("dkms")
    command -v cargo >/dev/null 2>&1 || missing+=("cargo")
    command -v git >/dev/null 2>&1 || missing+=("git")
    [ -d "/lib/modules/$(uname -r)/build" ] || missing+=("header del kernel")

    if [ ${#missing[@]} -eq 0 ]; then
        echo "==> Dipendenze presenti"
        return 0
    fi

    echo "==> Dipendenze mancanti: ${missing[*]}"

    if command -v pacman >/dev/null 2>&1; then
        echo "    Installo con pacman (serve sudo)..."
        sudo pacman -S --needed dkms cargo git
        if [ ! -d "/lib/modules/$(uname -r)/build" ]; then
            echo "    Header del kernel mancanti: installa il pacchetto *-headers del tuo kernel (es. linux-headers, linux-cachyos-headers)."
            sudo pacman -S --needed linux-headers || true
        fi
    elif command -v apt-get >/dev/null 2>&1; then
        echo "    Installo con apt (serve sudo)..."
        sudo apt-get update
        sudo apt-get install -y dkms git cargo build-essential "linux-headers-$(uname -r)"
    else
        echo "Errore: installa manualmente dkms, cargo, git e gli header del kernel." >&2
        return 1
    fi

    if ! command -v dkms >/dev/null 2>&1; then
        echo "Errore: dkms non disponibile dopo l'installazione." >&2
        return 1
    fi
    return 0
}

uninstall() {
    echo "==> Rimuovo i servizi utente"
    if systemctl --user show-environment >/dev/null 2>&1; then
        systemctl --user disable --now nimbus4linux-tray.service 2>/dev/null || true
        systemctl --user disable --now nimbus4linux.service 2>/dev/null || true
        systemctl --user daemon-reload || true
    fi
    pkill -f '(target/release|/usr/bin)/nimbus4linux-tray' 2>/dev/null || true
    rm -f "$USER_UNIT_DIR/nimbus4linux.service" "$USER_UNIT_DIR/nimbus4linux-tray.service"

    echo "==> Rimuovo gli eseguibili userspace"
    sudo rm -f "$BIN_DIR/nimbus4linux" "$BIN_DIR/nimbus4linux-tray"

    echo "==> Rimuovo il modulo DKMS ${PKG}"
    while read -r old_version; do
        [ -n "$old_version" ] || continue
        sudo dkms remove -m "$PKG" -v "$old_version" --all 2>/dev/null || true
    done < <(sudo dkms status 2>/dev/null | sed -n "s#^${PKG}/\([^,]*\),.*#\1#p" | sort -u)
    sudo rm -rf "$SRC_DIR"

    echo "==> Rimuovo la regola udev"
    sudo rm -f "$UDEV_RULE"
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=hidraw

    echo "==> Rimuovo le icone"
    for size in 16 22 24 32 48 64 128 256; do
        sudo rm -f "/usr/share/icons/hicolor/${size}x${size}/apps/nimbus4linux.png"
    done
    sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true

    echo "==> Rimuovo il mapping SDL"
    rm -f "$SDL_MAPPING"

    echo
    echo "Disinstallazione completata. Riavvia (o riconnetti il controller) per scaricare il modulo."
}

install_all() {
    check_dependencies
    echo "==> Build degli eseguibili utente"
    cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml"

    echo "==> Installo gli eseguibili userspace in ${BIN_DIR}"
    sudo install -Dm755 "$PROJECT_DIR/target/release/nimbus4linux" "$BIN_DIR/nimbus4linux"
    sudo install -Dm755 "$PROJECT_DIR/target/release/nimbus4linux-tray" "$BIN_DIR/nimbus4linux-tray"

    echo "==> Installo le unit systemd utente"
    install -Dm644 "$PROJECT_DIR/systemd/nimbus4linux.service" "$USER_UNIT_DIR/nimbus4linux.service"
    install -Dm644 "$PROJECT_DIR/systemd/nimbus4linux-tray.service" "$USER_UNIT_DIR/nimbus4linux-tray.service"
    if systemctl --user show-environment >/dev/null 2>&1; then
        systemctl --user daemon-reload
        # Evita due tray contemporanei (es. avviato a mano).
        pkill -f '(target/release|/usr/bin)/nimbus4linux-tray' 2>/dev/null || true
        systemctl --user enable --now nimbus4linux-tray.service
        echo "    tray abilitato; il daemon userspace resta disabilitato (confligge col driver kernel)."
    else
        echo "    sessione systemd utente non disponibile: unit installate ma non abilitate."
    fi

    echo "==> Installo la regola udev"
    sudo install -Dm644 "$PROJECT_DIR/udev/99-nimbus4linux.rules" "$UDEV_RULE"
    sudo udevadm control --reload-rules
    sudo udevadm trigger --subsystem-match=hidraw

    echo "==> Installo le icone (tema hicolor)"
    for size in 16 22 24 32 48 64 128 256; do
        sudo install -Dm644 "$PROJECT_DIR/assets/nimbus4linux-$size.png" \
            "/usr/share/icons/hicolor/${size}x${size}/apps/nimbus4linux.png"
    done
    sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true

    echo "==> Installo il mapping SDL per il controller (d-pad come hat)"
    install -Dm644 "$PROJECT_DIR/packaging/50-nimbus4linux.conf" "$SDL_MAPPING"

    echo "==> Installo il modulo ${MODULE} via DKMS (${PKG}/${VERSION})"
    sudo mkdir -p "$SRC_DIR"
    sudo install -m644 "$PROJECT_DIR/kernel/nimbus4linux_hid.c" "$SRC_DIR/"
    sudo install -m644 "$PROJECT_DIR/kernel/Makefile" "$SRC_DIR/"
    sudo install -m644 "$PROJECT_DIR/kernel/dkms.conf" "$SRC_DIR/"
    # Rimuove tutte le versioni DKMS del pacchetto: il modulo installato ha un
    # nome non versionato, quindi una versione vecchia blocca la nuova.
    while read -r old_version; do
        [ -n "$old_version" ] || continue
        sudo dkms remove -m "$PKG" -v "$old_version" --all 2>/dev/null || true
    done < <(sudo dkms status 2>/dev/null | sed -n "s#^${PKG}/\([^,]*\),.*#\1#p" | sort -u)
    sudo dkms add -m "$PKG" -v "$VERSION"
    if ! sudo dkms install -m "$PKG" -v "$VERSION"; then
        echo "==> Modulo già installato, riprovo con --force"
        sudo dkms install -m "$PKG" -v "$VERSION" --force
    fi

    echo
    echo "Installazione completata."
    echo "Riavvia il PC (o riconnetti il controller) perché il driver si agganci al Nimbus."
    echo "Verifica: ls /sys/bus/hid/drivers/nimbus4linux/ && evtest /dev/input/eventX"
}

case "${1:-}" in
    "")
        install_all
        ;;
    --uninstall)
        uninstall
        ;;
    -h|--help)
        usage
        ;;
    *)
        echo "Opzione sconosciuta: $1" >&2
        usage
        exit 1
        ;;
esac
