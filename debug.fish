#!/usr/bin/env fish
# Script di diagnostica per Nimbus4Linux.

echo "Nimbus4Linux - Diagnostica"
echo "=========================="

echo
echo "1. Dispositivi hidraw"
ls -la /dev/hidraw* 2>/dev/null
or echo "  nessun /dev/hidraw*"

echo
echo "2. /dev/uinput"
ls -la /dev/uinput 2>/dev/null
or echo "  /dev/uinput assente (modprobe uinput?)"

echo
echo "3. Dispositivi HID (con nome prodotto)"
if test -x ./target/release/nimbus4linux
    ./target/release/nimbus4linux --list
else
    echo "  esegui prima: cargo build --release"
end

echo
echo "4. Bluetooth"
if command -q bluetoothctl
    bluetoothctl devices 2>/dev/null
    or echo "  bluetoothctl non disponibile"
else
    echo "  bluetoothctl non installato"
end

echo
echo "5. Gruppi dell'utente"
groups

echo
echo "6. Controller virtuali esistenti"
if grep -q "Nimbus4Linux" /proc/bus/input/devices 2>/dev/null
    echo "  device Nimbus4Linux attivo"
else
    echo "  nessun device virtuale attivo"
end

echo
echo "Diagnostica completata."
