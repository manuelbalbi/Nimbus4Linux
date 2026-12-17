#!/usr/bin/env bash
# Installa Nimbus4Linux come servizio utente systemd con tray.
set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN="/usr/local/bin/nimbus4linux"

echo "==> Build release"
cargo build --release --manifest-path "$PROJECT_DIR/Cargo.toml"

echo "==> Installo il binario in $BIN (sudo)"
sudo install -Dm755 "$PROJECT_DIR/target/release/nimbus4linux" "$BIN"

echo "==> Installo la regola udev (sudo)"
sudo install -Dm644 "$PROJECT_DIR/udev/99-nimbus4linux.rules" /etc/udev/rules.d/99-nimbus4linux.rules
sudo udevadm control --reload-rules
sudo udevadm trigger

echo "==> Installo le icone (sudo)"
sudo install -Dm644 "$PROJECT_DIR/assets/nimbus4linux.svg" /usr/share/icons/hicolor/scalable/apps/nimbus4linux.svg
for size in 16 22 24 32 48 64 128 256; do
    sudo install -Dm644 "$PROJECT_DIR/assets/nimbus4linux-$size.png" \
        "/usr/share/icons/hicolor/${size}x${size}/apps/nimbus4linux.png"
done
sudo gtk-update-icon-cache -f -t /usr/share/icons/hicolor 2>/dev/null || true

echo "==> Carico il modulo uinput"
sudo modprobe uinput || true
echo uinput | sudo tee /etc/modules-load.d/nimbus4linux.conf >/dev/null

echo "==> Aggiungo l'utente $USER al gruppo input"
sudo usermod -aG input "$USER"

echo "==> Installo il servizio utente"
mkdir -p "$HOME/.config/systemd/user"
install -m644 "$PROJECT_DIR/systemd/nimbus4linux.service" "$HOME/.config/systemd/user/nimbus4linux.service"
systemctl --user daemon-reload
systemctl --user enable --now nimbus4linux.service

echo
echo "Installazione completata."
echo "Importante: effettua logout/login (o 'newgrp input') per applicare il gruppo 'input'."
echo "Stato del servizio:  systemctl --user status nimbus4linux.service"
echo "Log:                 journalctl --user -u nimbus4linux.service -f"
