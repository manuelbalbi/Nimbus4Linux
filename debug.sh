#!/bin/bash
# Script di diagnostica per Nimbus4Linux.
cd "$(dirname "$0")" || exit 1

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
echo "6. Controller Nimbus esistenti"
if grep -Eq "Steelseries Nimbus|Nimbus4Linux" /proc/bus/input/devices 2>/dev/null; then
    grep -E -A6 "Steelseries Nimbus|Nimbus4Linux" /proc/bus/input/devices
else
    echo "  nessun device Nimbus attivo"
fi

echo
echo "7. Driver DKMS"
if command -v dkms &>/dev/null; then
    dkms status
else
    echo "  dkms non installato"
fi
if lsmod | grep -q nimbus4linux; then
    echo "  modulo caricato"
else
    echo "  modulo non caricato"
fi
if [ -d /sys/bus/hid/drivers/nimbus4linux ]; then
    ls /sys/bus/hid/drivers/nimbus4linux/
else
    echo "  driver nimbus4linux non registrato"
fi

echo
echo "Diagnostica completata."
