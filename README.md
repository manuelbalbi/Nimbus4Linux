<img src="assets/Nimbus.png" width="96" alt="Nimbus4Linux">

# Nimbus4Linux

[Italiano](README.it.md) | English

Turns your **SteelSeries Nimbus** controller (Bluetooth, Model GC-00004) into a Linux virtual controller named **Nimbus4Linux**, hiding the physical device from other applications (SDL, Steam, etc.). It runs in the background as a user service and shows an icon in the system tray.
The Nimbus controller, launched in 2015, was designed as an MFi device and is therefore only compatible with Apple devices. This project aims to make the controller work under Linux.

## How it works

1. **Discovery** – Scans the HID devices for one with "Nimbus" in the product name and opens its `/dev/hidrawX`.
2. **Capture** – Reads raw HID reports from the hidraw node and decodes them automatically using the device's *HID report descriptor*
   (`HIDIOCGRDESC`): buttons, analog axes and hat switches are recognized without any hardcoded layout.
3. **Hiding the physical controller** – Takes an exclusive grab (`EVIOCGRAB`) on every `/dev/input/eventX` node of the Nimbus: SDL, Steam and other evdev applications no longer receive its events. Additionally, a udev rule clears `ID_INPUT_JOYSTICK` on the physical device, so SDL/Steam do not even list it as a controller (our service opens the nodes directly and is unaffected).
4. **Virtual controller** – Creates a `uinput` device named **Nimbus4Linux** with the same capabilities as a gamepad and forwards all captured events to it.
5. **Background** – With `--daemon` it forks into the background, or it runs in the foreground under systemd (`nimbus4linux.service`, user unit).
6. **Tray** – Exposes a StatusNotifierItem (`ksni`) with status and a menu (Restart service / Quit). On GNOME the *AppIndicator and KStatusNotifierItem Support* extension is required; KDE, Xfce and others support it natively.

## Requirements

- Rust (edition 2021)
- Linux with `uinput` and `hidraw`
- Nimbus controller paired over Bluetooth
- `input` group (for `/dev/uinput`, `/dev/hidrawX` and `/dev/input/eventX`)

## Building

```bash
cargo build --release
```

## Installing as a service

```bash
./install.fish
```

The script:

- installs the binary to `/usr/local/bin/nimbus4linux`
- installs the udev rule `udev/99-nimbus4linux.rules` (matches the Nimbus by
  `HID_NAME` and assigns `/dev/hidrawX` to the `input` group)
- loads the `uinput` module
- adds the user to the `input` group
- installs and starts the user unit `nimbus4linux.service`

After installing, log out and back in for the `input` group to take effect.
If the service fails with `Permission denied` on `/dev/hidrawX`, reload the rules:

```bash
sudo udevadm control --reload-rules
sudo udevadm trigger --subsystem-match=hidraw
ls -la /dev/hidraw*   # the Nimbus node must be root:input 660
systemctl --user restart nimbus4linux.service
```

If the node permissions are correct but the service still reports
`Permission denied`, the `input` group is not active in the `systemd --user`
manager session (it inherits the groups from login): log out and back in.

## Manual usage

```bash
# List HID devices
./target/release/nimbus4linux --list

# Run in foreground (useful for debugging)
./target/release/nimbus4linux

# Debug: print raw HID reports
./target/release/nimbus4linux --dump

# Run in background
./target/release/nimbus4linux --daemon

# Options
--no-grab    do not hide the physical controller
--no-tray    no tray icon
--name NAME  name of the virtual controller (default Nimbus4Linux)
```

With systemd:

```bash
systemctl --user status nimbus4linux.service
systemctl --user restart nimbus4linux.service
journalctl --user -u nimbus4linux.service -f
```

## Verifying the virtual controller

```bash
# The virtual device should appear here
cat /proc/bus/input/devices | grep -A5 Nimbus4Linux

# Input test
evtest            # select "Nimbus4Linux"
jstest /dev/input/jsX
```

## Project structure

```
src/bin/nimbus4linux/
├── main.rs            # orchestration, CLI, daemon, tray
├── controller.rs      # Nimbus discovery, hidraw, report decoding
├── descriptor.rs      # HID report descriptor parser
├── grab.rs            # EVIOCGRAB to hide the physical device
├── tray.rs            # StatusNotifierItem icon and menu
└── virtual_device.rs  # "Nimbus4Linux" uinput virtual controller
src/bin/device-finder.rs  # HID device listing utility
systemd/nimbus4linux.service
udev/99-nimbus4linux.rules
install.fish  (installation)
run.fish / run.sh  (quick run)
debug.fish / debug.sh  (diagnostics)
```

## Nimbus controller mapping

Verified on a real Nimbus:

| Physical button | HID field | evdev |
|---|---|---|
| d-pad | Up/Down/Left/Right (0x90–0x93, analog) | ABS_HAT0X / ABS_HAT0Y |
| A | Button 1 | BTN_SOUTH |
| B | Button 2 | BTN_EAST |
| X | Button 3 | BTN_NORTH |
| Y | Button 4 | BTN_WEST |
| L1 | Button 5 | BTN_TL |
| R1 | Button 6 | BTN_TR |
| L2 | Button 7 | BTN_TL2 |
| R2 | Button 8 | BTN_TR2 |
| menu | Consumer AC Home (0x223) | BTN_START |
| left stick | X, Y | ABS_X, ABS_Y |
| right stick | Z, Rz | ABS_RX, ABS_RY |

The Y (and Rz) axis is inverted because the controller reports "up" as positive
while evdev uses negative.

## Notes and limitations

- The physical controller is hidden from *event readers* (SDL, Steam, games) via `EVIOCGRAB`. Some applications may still list it in their settings while an already-open file descriptor exists; restarting the app or reconnecting solves it.
- Button mapping follows the standard HID order from the descriptor (`BUTTON_MAP` in `controller.rs`): if your Nimbus reports buttons in a different order, just edit that table.
- `systemctl --user` requires an active user session (DBus); the tray requires the graphical environment (`DISPLAY`/`WAYLAND_DISPLAY`).
- Running as root is not necessary when the `input` group is configured.
- Battery level detection would require reverse engineering.

## Disclaimer

This project was created with **OpenCode** using the **SubQ Savant 1.4 Free** model, and was tested with Steam on CachyOS.
Stylized controller icons created using Google Gemini based on a reference photo of the SteelSeries Nimbus controller.

The current version is **0.1.2**: this is a project in development, so behavior and mappings may change. The software is provided "as is", without warranty of any kind (see License).

## License

BSD-3-Clause - see the [LICENSE](LICENSE) file.

Copyright (c) 2026, Manuel Balbi. All rights reserved.
