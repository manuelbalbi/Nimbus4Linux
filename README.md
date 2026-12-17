# Nimbus4Linux

Trasforma il tuo controller **Nimbus** (Bluetooth) in un controller virtuale
Linux chiamato **Nimbus4Linux**, nascondendo il dispositivo fisico alle altre
applicazioni (SDL, Steam, ecc.). Gira in background come servizio utente e
mostra un'icona nella barra dei servizi (system tray).

## Come funziona

1. **Individuazione** – Cerca tra i dispositivi HID quello con "Nimbus" nel
   nome prodotto e apre il relativo `/dev/hidrawX`.
2. **Cattura** – Legge i report HID grezzi dal nodo hidraw e li decodifica
   automaticamente grazie al *HID report descriptor* del dispositivo
   (`HIDIOCGRDESC`): pulsanti, assi analogici e hat switch vengono riconosciuti
   senza hardcoded layout.
3. **Nascondere il controller fisico** – Apre in modo esclusivo (`EVIOCGRAB`)
   tutti i nodi `/dev/input/eventX` associati al Nimbus: SDL, Steam e le altre
   applicazioni evdev non ricevono più i suoi eventi. In più la regola udev
   azzera `ID_INPUT_JOYSTICK` sul dispositivo fisico, così SDL/Steam non lo
   elencano proprio tra i controller (il nostro servizio apre i nodi
   direttamente e non è influenzato).
4. **Controller virtuale** – Crea un device `uinput` chiamato **Nimbus4Linux**
   con le stesse capability di un gamepad e vi inoltra tutti gli eventi
   catturati.
5. **Background** – Con `--daemon` si sdoppia, oppure gira in foreground sotto
   systemd (`nimbus4linux.service`, unità utente).
6. **Tray** – Espone una StatusNotifierItem (`ksni`) con stato e menu
   (Riavvia servizio / Esci). Su GNOME serve l'estensione
   *AppIndicator and KStatusNotifierItem Support*; KDE, Xfce e altri la
   supportano nativamente.

## Requisiti

- Rust (edition 2021)
- Linux con `uinput` e `hidraw`
- Controller Nimbus associato via Bluetooth
- Gruppo `input` (per `/dev/uinput`, `/dev/hidrawX` e `/dev/input/eventX`)

## Compilazione

```bash
cargo build --release
```

## Installazione come servizio

```bash
./install.sh
```

Lo script:

- installa il binario in `/usr/local/bin/nimbus4linux`
- installa la regola udev `udev/99-nimbus4linux.rules` (usa `HID_NAME` per
  riconoscere il Nimbus e assegna `/dev/hidrawX` al gruppo `input`)
- carica il modulo `uinput`
- aggiunge l'utente al gruppo `input`
- installa e avvia l'unità utente `nimbus4linux.service`

Dopo l'installazione serve un logout/login per applicare il gruppo `input`.
Se il servizio fallisce con `Permission denied` su `/dev/hidrawX`, ricarica le regole:

```bash
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
ls -la /dev/hidraw*   # il nodo del Nimbus deve essere root:input 660
systemctl --user restart nimbus4linux.service
```

## Uso manuale

```bash
# Elenca i dispositivi HID
./target/release/nimbus4linux --list

# Avvio in foreground (utile per debug)
./target/release/nimbus4linux

# Debug: stampa i report HID grezzi
./target/release/nimbus4linux --dump

# Avvio in background
./target/release/nimbus4linux --daemon

# Opzioni
--no-grab    non nascondere il controller fisico
--no-tray    senza icona nella tray
--name NAME  nome del controller virtuale (default Nimbus4Linux)
```

Con systemd:

```bash
systemctl --user status nimbus4linux.service
systemctl --user restart nimbus4linux.service
journalctl --user -u nimbus4linux.service -f
```

## Verifica del controller virtuale

```bash
# Il device virtuale deve apparire qui
cat /proc/bus/input/devices | grep -A5 Nimbus4Linux

# Test input
evtest            # seleziona "Nimbus4Linux"
jstest /dev/input/jsX
```

## Struttura del progetto

```
src/bin/nimbus4linux/
├── main.rs            # orchestrazione, CLI, daemon, tray
├── controller.rs      # discovery Nimbus, hidraw, decodifica report
├── descriptor.rs      # parser del HID report descriptor
├── grab.rs            # EVIOCGRAB per nascondere il device fisico
├── tray.rs            # icona e menu StatusNotifierItem
└── virtual_device.rs  # controller virtuale uinput "Nimbus4Linux"
src/bin/device-finder.rs  # utility di elenco dispositivi HID
systemd/nimbus4linux.service
udev/99-nimbus4linux.rules
install.sh
```

## Mappatura del controller Nimbus

Verificata su un Nimbus reale:

| Tasto fisico | Campo HID | evdev |
|---|---|---|
| d-pad | Up/Down/Left/Right (0x90–0x93, analogici) | ABS_HAT0X / ABS_HAT0Y |
| A | Button 1 | BTN_SOUTH |
| B | Button 2 | BTN_EAST |
| X | Button 3 | BTN_NORTH |
| Y | Button 4 | BTN_WEST |
| L1 | Button 5 | BTN_TL |
| R1 | Button 6 | BTN_TR |
| L2 | Button 7 | BTN_TL2 |
| R2 | Button 8 | BTN_TR2 |
| menu | Consumer AC Home (0x223) | BTN_START |
| stick sinistro | X, Y | ABS_X, ABS_Y |
| stick destro | Z, Rz | ABS_RX, ABS_RY |

L'asse Y (e Rz) viene invertito perché il controller riporta "su" come positivo
mentre evdev usa negativo.

## Note e limiti

- Il controller fisico viene nascosto agli *event reader* (SDL, Steam, giochi)
  tramite `EVIOCGRAB`. Alcune applicazioni potrebbero comunque elencarlo nelle
  impostazioni finché resta aperto un file descriptor già esistente; un
  riavvio dell'app o un reconnect risolve.
- La mappatura dei pulsanti segue l'ordine standard HID del descriptor
  (`BUTTON_MAP` in `controller.rs`): se il tuo Nimbus riporta i pulsanti in
  ordine diverso basta modificare quella tabella.
- `systemctl --user` richiede una sessione utente attiva (DBus); la tray
  richiede l'ambiente grafico (`DISPLAY`/`WAYLAND_DISPLAY`).
- Esecuzione da root non necessaria se il gruppo `input` è configurato.

## Disclaimer

Questo progetto è stato creato con **OpenCode** usando il modello **SubQ
Savant 1.4 Free**, ed è stato testato con Steam su CachyOS.

La versione attuale è la **0.1.0**: è un progetto in sviluppo, quindi
comportamento e mappature possono cambiare. Il software è fornito "così com'è"
senza garanzie di alcun tipo (vedi Licenza).

## Licenza

MIT License

Copyright (c) 2026 Your Name

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
