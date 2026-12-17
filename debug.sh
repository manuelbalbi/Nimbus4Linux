#!/bin/bash
# Script di diagnostica per Nimbus4Linux.

echo "Nimbus4Linux - Diagnostica"
echo "=========================="

echo
echo "1. Dispositivi hidraw"
ls -la /dev/hidraw* 2>/dev/null || echo "  nessun /dev/hidraw*"

echo
echo "2. /dev/uinput"
ls -la /dev/uinput 2>/dev/null || echo "  /dev/uinput assente (modprobe uinput?)"

echo
echo "3. Dispositivi HID (con nome prodotto)"
if [ -x ./target/release/nimbus4linux ]; then
    ./target/release/nimbus4linux --list
else
    echo "  esegui prima: cargo build --release"
fi

echo
echo "4. Bluetooth"
if command -v bluetoothctl &>/dev/null; then
    bluetoothctl devices 2>/dev/null || echo "  bluetoothctl non disponibile"
else
    echo "  bluetoothctl non installato"
fi

echo
echo "5. Gruppi dell'utente"
groups

echo
echo "6. Controller virtuali esistenti"
grep -l "Nimbus4Linux" /proc/bus/input/devices 2>/dev/null && echo "  trovato" || echo "  nessun device virtuale attivo"

echo
echo "Diagnostica completata."
