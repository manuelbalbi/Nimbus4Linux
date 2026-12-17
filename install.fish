#!/usr/bin/env fish
# Installa Nimbus4Linux come servizio utente systemd con tray.
set -l project_dir (cd (dirname (status filename)); and pwd)
set -l bin /usr/local/bin/nimbus4linux

echo "==> Build release"
cargo build --release --manifest-path $project_dir/Cargo.toml
or exit 1

echo "==> Installo il binario in $bin (sudo)"
sudo install -Dm755 $project_dir/target/release/nimbus4linux $bin
or exit 1

echo "==> Installo la regola udev (sudo)"
sudo install -Dm644 $project_dir/udev/99-nimbus4linux.rules /etc/udev/rules.d/99-nimbus4linux.rules
sudo udevadm control --reload-rules
sudo udevadm trigger

echo "==> Installo le icone (sudo)"
for size in 16 22 24 32 48 64 128 256
    sudo install -Dm644 $project_dir/assets/nimbus4linux-$size.png /usr/share/icons/hicolor/{$size}x{$size}/apps/nimbus4linux.png
end
sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null
or true

echo "==> Carico il modulo uinput"
sudo modprobe uinput
or true
echo uinput | sudo tee /etc/modules-load.d/nimbus4linux.conf >/dev/null

echo "==> Aggiungo l'utente $USER al gruppo input"
sudo usermod -aG input $USER
if not contains input (groups)
    echo "Avviso: il gruppo 'input' non è attivo in questa sessione: fai logout/login prima di usare il servizio."
end

echo "==> Installo il servizio utente"
mkdir -p $HOME/.config/systemd/user
install -m644 $project_dir/systemd/nimbus4linux.service $HOME/.config/systemd/user/nimbus4linux.service
systemctl --user daemon-reload
systemctl --user enable --now nimbus4linux.service

echo
echo "Installazione completata."
echo "Importante: effettua logout/login (o 'newgrp input') per applicare il gruppo 'input'."
echo "Stato del servizio:  systemctl --user status nimbus4linux.service"
echo "Log:                 journalctl --user -u nimbus4linux.service -f"
