#!/usr/bin/env fish
# Script di diagnostica per Nimbus4Linux.
cd (dirname (status filename))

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
echo "6. Controller Nimbus esistenti"
if grep -Eq "Steelseries Nimbus|Nimbus4Linux" /proc/bus/input/devices 2>/dev/null
    grep -E -A6 "Steelseries Nimbus|Nimbus4Linux" /proc/bus/input/devices
else
    echo "  nessun device Nimbus attivo"
end

echo
echo "7. Driver DKMS"
if command -q dkms
    dkms status
else
    echo "  dkms non installato"
end
if lsmod | grep -q nimbus4linux
    echo "  modulo caricato"
else
    echo "  modulo non caricato"
end
if test -d /sys/bus/hid/drivers/nimbus4linux
    ls /sys/bus/hid/drivers/nimbus4linux/
else
    echo "  driver nimbus4linux non registrato"
end

echo
echo "Diagnostica completata."
