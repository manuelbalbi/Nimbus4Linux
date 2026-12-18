# Approccio DKMS (sperimentale)

Questo documento descrive la realizzazione di Nimbus4Linux come modulo kernel
distribuito via DKMS, in alternativa al daemon userspace basato su
`hidraw` + `uinput`.

## Idea

Un vero **driver HID** che si aggancia al controller Nimbus
(`HID_ID=0005:00000111:00001420`, bus Bluetooth):

- `hid_parse` / `hid_hw_start`: legge il report descriptor fornito dal device
  e registra l'input device
- registra un `input_dev` chiamato **Steelseries Nimbus** con le capability corrette
  (`EV_KEY` per A/B/X/Y/L1/R1/L2/R2/menu, `EV_ABS` per stick e d-pad)
- `hid_hw_stop` alla rimozione: deregistra input device e driver

Esempi nel kernel da cui prendere spunto: `drivers/hid/hid-nintendo.c`,
`hid-playstation.c`, `hid-logitech-hidpp.c`.

## Perché non serve più nascondere il dispositivo

Un HID device può essere servito da **un solo driver HID**. Se il nostro
modulo fa il bind al Nimbus:

- `hid-generic` non viene caricato per quel device
- il nodo `/dev/input/eventX` fisico **non esiste**
- SDL/Steam vedono solo il device creato dal nostro driver

Quindi `EVIOCGRAB` e le regole udev che nascondono il device diventano
inutili; restano utili solo le regole di permesso per il daemon opzionale
(`hidraw`/`uinput`).

## Pro

- Nessuna "doppia personalità" del controller (nessun grab, nessun hack udev)
- Latency minima, nessun layer userspace
- Il device virtuale è un normalissimo input device kernel
- Si può esporre anche un nodo hidraw virtuale? (no: input_dev basta)

## Contro

- DKMS: ricompilazione a ogni aggiornamento del kernel
- Le API interne del kernel cambiano: manutenzione continua
- Un bug nel modulo = kernel oops/panic, debug più difficile
- Servono header del kernel e privilegi root per installare
- Test difficile senza hardware reale collegato

## Alternative intermedie

1. **uhid userspace**: il daemon crea un HID device virtuale via `/dev/uhid`.
   SDL/Steam lo vedono come HID "vero" (utile per Steam Input), ma il device
   fisico va comunque nascosto.
2. **unbind di hid-generic**: `echo <HID_ID> > /sys/bus/hid/drivers/hid-generic/unbind`
   da un servizio system con root; elimina il nodo fisico senza scrivere un
   modulo kernel. Più semplice del DKMS, ma meno elegante.
3. **Approccio precedente**: daemon userspace `hidraw` + `uinput` +
   `EVIOCGRAB` (oggi fallback opzionale, senza tray).

## Piano di implementazione

1. Skeleton modulo `nimbus4linux_hid.c` con match table 0111:1420
2. `dkms.conf` + `Makefile` (obj-m)
3. Parsing report: si appoggia a `hidinput` per gli assi/pulsanti standard,
   con fixup custom per d-pad (0x90-0x93) e menu (0x223)
4. Confronto test con il daemon userspace su hardware reale
5. Dashboard/tray: rimossa (il modulo kernel non ne ha bisogno)

## Compilazione

```bash
cd kernel
make            # rileva automaticamente clang se il kernel è compilato con LLVM
```

Installazione rapida (bash, consigliata):

```bash
./install.sh              # modulo DKMS + udev + icone + mapping SDL
./install.sh --uninstall  # rimozione
```

Oppure a mano via DKMS (versione del modulo == versione del progetto):

```bash
sudo mkdir -p /usr/src/nimbus4linux-0.2.3
sudo cp -r kernel/* /usr/src/nimbus4linux-0.2.3/
sudo dkms add nimbus4linux/0.2.3
sudo dkms build nimbus4linux/0.2.3
sudo dkms install nimbus4linux/0.2.3
sudo modprobe nimbus4linux_hid
```

Per verificare che il driver abbia preso il controller al posto di hid-generic:

```bash
ls -l /sys/bus/hid/drivers/hid-generic/ | grep 0111
ls -l /sys/bus/hid/drivers/nimbus4linux/ 2>/dev/null
cat /proc/bus/input/devices | grep -A6 "Steelseries Nimbus"
```

## Stato

- Skeleton del driver HID implementato (`kernel/nimbus4linux_hid.c`) e
  compilato senza warning contro il kernel CachyOS 7.3.9 (clang).
- Tray rimossa dal daemon userspace.
- Testato su hardware reale con Steam su CachyOS (bind e mappatura).
