<img src="assets/Tux_Nimbus.png" width="96" alt="Nimbus4Linux">

# Nimbus4Linux

Italiano | [English](README.md)

Rende funzionante su Linux il controller **SteelSeries Nimbus** (Bluetooth, Model GC-00004) come un normale gamepad, tramite un piccolo driver HID del kernel distribuito con DKMS.
Il controller Nimbus lanciato nel 2015 nasce come dispositivo MFi, pertanto compatibile solo con dispositivi Apple. Questo progetto implementa la gestione HID per Linux.

## Come funziona

1. **Driver HID kernel** – Il modulo `nimbus4linux_hid` si aggancia al device HID del Nimbus (`HID_BLUETOOTH_DEVICE(0x0111, 0x1420)`; l'interfaccia USB di ricarica è `1038:1420`). Un device HID può avere un solo driver, quindi `hid-generic` non viene mai caricato: il controller esiste una volta sola, come unico input device chiamato **"Steelseries Nimbus"**.
2. **Niente occultamento evdev** – Non c'è alcun nodo input fisico "Nimbus" da occultare: niente `EVIOCGRAB` e niente hack udev su `ID_INPUT_JOYSTICK`. SDL, Steam e i giochi vedono solo il device reale. L'interfaccia HID USB viene agganciata dal driver ed esposta solo come `hidraw`, quindi non compare come secondo controller.
3. **Mappatura corretta** – Oltre alla gestione standard di `hid-input`, il driver corregge:
   - d-pad: quattro campi Generic Desktop separati (0x90–0x93) combinati in `ABS_HAT0X/Y`
   - tasto menu: Consumer AC Home (0x223) → `BTN_START`
   - stick destro: `Z`/`Rz` esposti come `ABS_RX`/`ABS_RY`
   - Y e RY invertiti (il controller riporta "su" come positivo, evdev vuole negativo)
4. **Mapping SDL** – L'installer scrive anche `~/.config/environment.d/50-nimbus4linux.conf` con `SDL_GAMECONTROLLERCONFIG`, così le SDL incluse nelle app (es. Steam) trattano il d-pad come hat.
5. **Icone** – L'installer registra le icone del progetto nel tema freedesktop `hicolor`.

## Perché un driver kernel (e non solo il mapping SDL)?

Il mapping SDL da solo corregge già il layout per le applicazioni basate su SDL come Steam: può riordinare pulsanti e assi (`a:b0`, `rightx:a2`, `dpup:h0.1`), invertire un asse (`lefty:a1~`) e rimappare il tasto menu per indice. Per le app Steam/SDL il driver DKMS quindi non è strettamente necessario.

Il driver kernel resta perché corregge il **dispositivo**, non solo l'interpretazione:

1. **Consumatori non-SDL** – RetroArch (driver udev), Godot, emulatori e giochi Linux nativi che leggono evdev direttamente non vedono mai il mapping SDL: per loro conta solo il layout evdev del device.
2. **Nessuna dipendenza dall'ambiente** – `SDL_GAMECONTROLLERCONFIG` funziona solo se l'app la eredita (flatpak, altri utenti o sessioni remote potrebbero non farlo).
3. **Un solo device canonico** – Con il driver non c'è un "Nimbus" fisico più un device virtuale: un unico input device con capability pulite (range hat -1..1, RX/RY per lo stick destro) e un nome corretto.
4. **Correttezza a livello HID** – Il driver possiede il device HID, quindi `hid-generic` non si aggancia e non servono trucchi di grab/occultamento.

In sintesi: il mapping SDL corregge l'**interpretazione** in Steam, il driver corregge il **dispositivo** per tutti.

## Requisiti

- Header del kernel in uso (`/lib/modules/$(uname -r)/build`)
- `dkms`
- Gruppo `input` (o l'ACL udev fornita dalle regole installate)
- Controller Nimbus associato via Bluetooth
- Rust (gli installer compilano gli strumenti userspace)

## Installazione

```bash
./install.sh            # installer bash
# oppure
./install.fish          # equivalente fish
```

`install.sh`:

- compila e installa gli strumenti userspace (`nimbus4linux`, `nimbus4linux-tray`)
- installa le unit systemd utente e abilita il servizio del tray (la unit del
  daemon userspace viene installata ma lasciata disabilitata: confligge col driver kernel)
- installa le regole udev
- installa le icone
- installa il mapping SDL
- installa il modulo kernel via DKMS (rimuovendo prima eventuali build stantie)

Poi **riavvia** (o disconnetti/riconnetti il controller) perché il driver si agganci al Nimbus.

Disinstallazione:

```bash
./install.sh --uninstall
# oppure
./install.fish --uninstall
```

### Ricarica USB e tray (opzionali)

Quando il Nimbus è collegato via USB per la ricarica mentre il Bluetooth è attivo,
il driver aggancia anche l'interfaccia HID USB (`1038:1420`) e la espone solo come
`hidraw`: non compare più come secondo controller in Steam.

`install.sh` installa `nimbus4linux-tray` e abilita il suo servizio utente. Il
tray mostra l'icona del Nimbus, `charging (USB)` quando il controller è
collegato e lo stato del Bluetooth.

Per eseguirlo senza servizio:

```bash
cargo build --release --bin nimbus4linux-tray
./target/release/nimbus4linux-tray
```

La unit `nimbus4linux.service` (daemon userspace) viene installata ma non
abilitata: confligge col driver kernel. Abilitala a mano solo se vuoi usare il
daemon di fallback:

```bash
systemctl --user enable --now nimbus4linux.service
```

### Packaging

- **Arch**: `packaging/arch/PKGBUILD` (`makepkg -si`)
- **Debian/Ubuntu**: `debian/` (`dpkg-buildpackage -us -uc -b`)
- **Fedora/RHEL**: `packaging/rpm/nimbus4linux.spec` (`rpmbuild -ba`)

I pacchetti installano driver DKMS, regole udev, mapping SDL e icone; il daemon
userspace (`src/bin/nimbus4linux`) e la sua unit systemd restano opzionali e
non vengono installati.

Flatpak e AppImage non sono adatti a questo progetto: sandboxano applicazioni
userspace e non possono installare moduli kernel, sorgenti DKMS o regole udev.

## Compilazione dai sorgenti

```bash
# strumenti userspace
cargo build --release

# modulo kernel (rileva automaticamente kernel compilati con clang, es. CachyOS)
cd kernel && make
```

## Verifica

```bash
# il device deve essere agganciato al nostro driver
ls /sys/bus/hid/drivers/nimbus4linux/

# un solo input device, chiamato "Steelseries Nimbus"
cat /proc/bus/input/devices | grep -A6 "Steelseries Nimbus"

# test tasti, d-pad e stick
evtest
```

Su Steam il controller appare come `Steelseries Nimbus` ed è utilizzabile subito; se il d-pad non viene riconosciuto, azzera il layout del device in Steam (Impostazioni → Controller).

## Risoluzione problemi

- **C'è ancora il vecchio device "Nimbus"**: significa che il device è in mano a `hid-generic`. Riconnetti il Bluetooth, oppure:
  ```bash
  echo 0005:0111:1420.0011 | sudo tee /sys/bus/hid/drivers/hid-generic/unbind
  echo 0005:0111:1420.0011 | sudo tee /sys/bus/hid/drivers/nimbus4linux/bind
  ```
- **Le modifiche al codice non vengono applicate**: DKMS può riusare un albero di build stantio. Rimuovi e ri-aggiungi sempre il pacchetto (`install.sh` lo fa), oppure:
  ```bash
  sudo dkms remove -m nimbus4linux -v 0.2.4 --all
  sudo dkms add -m nimbus4linux -v 0.2.4
  sudo dkms install -m nimbus4linux -v 0.2.4
  sudo reboot
  ```
- **Steam non vede il d-pad**: azzera il layout del controller in Steam e assicurati che il file di mapping SDL sia installato (serve un re-login per `environment.d`).
- **Il Nimbus non risponde in gioco con un secondo controller collegato**: Steam/Proton assegna gli slot in ordine di connessione; il DualSense via USB può prendere lo slot 0 (player 1) e il Nimbus lo slot 1 (player 2). Molti giochi single-player (es. Slime Rancher) leggono solo lo slot 0. Scollega l'altro controller, oppure prova a riordinare i controller in Steam (Big Picture → Impostazioni → Controller → Riordina controller) portando il Nimbus in prima posizione.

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
| L2 | Button 7 | ABS_Z |
| R2 | Button 8 | ABS_RZ |
| menu | Consumer AC Home (0x223) | BTN_START |
| stick sinistro | X, Y | ABS_X, ABS_Y |
| stick destro | Z, Rz | ABS_RX, ABS_RY |

## Struttura del progetto

```
kernel/
├── nimbus4linux_hid.c   # driver HID kernel
├── Makefile             # kbuild (rilevamento LLVM automatico)
└── dkms.conf            # pacchetto DKMS
src/bin/nimbus4linux/    # daemon userspace (fallback, senza tray)
src/bin/nimbus4linux-tray.rs # tray opzionale (stato ricarica/Bluetooth)
src/bin/device-finder.rs # utility di elenco dispositivi HID
packaging/50-nimbus4linux.conf  # mapping controller SDL
udev/99-nimbus4linux.rules
systemd/nimbus4linux.service    # opzionale, solo per il daemon userspace
systemd/nimbus4linux-tray.service # autostart opzionale del tray
install.sh / install.fish
run.fish / run.sh, debug.fish / debug.sh
docs/dkms-approach.md          # note di design
```

## Note e limiti

- La batteria non è esposta da questo controller su Linux (nessun campo HID, nessuna batteria BlueZ): leggerla richiederebbe reverse engineering. Le opzioni `--layout` e `--battery` mostrano il report descriptor HID e i feature report, per verificare se il controller la espone.
- L'interfaccia controller di Steam mostra sempre la sua icona generica: Steam non supporta icone personalizzate per device.
- L'approccio kernel sostituisce il vecchio daemon userspace: i due non devono girare insieme.
- Testato con Steam su CachyOS.

## Disclaimer

Questo progetto è stato creato con **OpenCode** usando il modello **SubQ Savant 1.4 Free**, ed è stato testato con Steam su CachyOS.

La versione **0.2.4** è una revisione di manutenzione preparata da un assistente AI (Qwen) su richiesta dell'autore: applica le correzioni emerse dalla revisione del codice (parser dei long item nel descriptor HID, gestione degli errori fatali nel daemon userspace, limiti di riavvio della unit systemd, spam dei warning del tray), mantenendo invariati i crediti, l'autorevolezza e i riferimenti precedenti.

La versione attuale è la **0.2.4**: è un progetto in sviluppo, quindi comportamento e mappature possono cambiare. Il software è fornito "così com'è" senza garanzie di alcun tipo (vedi Licenza).

"MFi" è un marchio di Apple Inc.

## Licenza

BSD-3-Clause - vedi il file [LICENSE](LICENSE).

Copyright (c) 2026, Manuel Balbi. Tutti i diritti riservati.

## Crediti, ambito della licenza BSD-3-Clause e marchi

Il logo del progetto (Tux con un game controller stilizzato) è stato generato con Google Gemini a partire da precedenti iterazioni visive e da immagini di riferimento fornite dall'utente.

Il codice sorgente è distribuito con licenza BSD 3-Clause; nulla in tale licenza o in questo avviso concede diritti sui marchi o autorizza l'uso di nomi o marchi di terzi per suggerire approvazione. Questo progetto è indipendente e non ufficiale, e non è affiliato, approvato o sponsorizzato da SteelSeries, dalla Linux Foundation o dai creatori di Tux. SteelSeries e i relativi marchi sono di proprietà dei rispettivi titolari.
