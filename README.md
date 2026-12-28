<img src="assets/Tux_Nimbus.png" width="96" alt="Nimbus4Linux">

# Nimbus4Linux

[Italiano](README.it.md) | English

Makes the **SteelSeries Nimbus** controller (Bluetooth, Model GC-00004) work on Linux as a normal gamepad, through a small HID kernel driver distributed with DKMS.
The Nimbus, launched in 2015, was designed as an MFi device and is therefore only compatible with Apple devices. This project implements its HID handling for Linux.

## How it works

1. **Kernel HID driver** – The `nimbus4linux_hid` module matches the Nimbus HID device (`HID_BLUETOOTH_DEVICE(0x0111, 0x1420)`; the USB charging interface is `1038:1420`). A HID device can only have one driver, so `hid-generic` never binds: the controller exists exactly once, as a single input device named **"Steelseries Nimbus"**.
2. **No evdev hiding** – There is no physical "Nimbus" input node to hide, so no `EVIOCGRAB` and no udev hacks on `ID_INPUT_JOYSTICK`: SDL, Steam and games see only the one real device. The USB HID interface is claimed by the driver and exposed only as `hidraw`, so it does not appear as a second controller.
3. **Correct mapping** – On top of the standard `hid-input` handling, the driver fixes up:
   - d-pad: four separate Generic Desktop fields (0x90–0x93) combined into `ABS_HAT0X/Y`
   - menu button: Consumer AC Home (0x223) → `BTN_START`
   - right stick: `Z`/`Rz` exposed as `ABS_RX`/`ABS_RY`
   - Y and RY inverted (the controller reports "up" as positive, evdev expects negative)
4. **SDL mapping** – The installer also writes `~/.config/environment.d/50-nimbus4linux.conf` with `SDL_GAMECONTROLLERCONFIG`, so bundled SDLs (e.g. Steam) use the d-pad as a proper hat.
5. **Icons** – The installer registers the project icons in the freedesktop `hicolor` theme.

## Why a kernel driver (and not just the SDL mapping)?

The SDL mapping alone already fixes the layout for SDL-based applications such as Steam: it can reorder buttons and axes (`a:b0`, `rightx:a2`, `dpup:h0.1`), invert an axis (`lefty:a1~`) and remap the menu button by index. For Steam/SDL apps, the DKMS driver is therefore not strictly required.

The kernel driver stays because it fixes the **device**, not just the interpretation:

1. **Non-SDL consumers** – RetroArch (udev driver), Godot, emulators and native Linux games that read evdev directly never see the SDL mapping: for them only the evdev layout of the device matters.
2. **No environment dependency** – `SDL_GAMECONTROLLERCONFIG` only works if the app inherits it (flatpaks, other users, remote sessions may not).
3. **One canonical device** – With the driver there is no physical "Nimbus" plus a virtual device: a single input device with clean capabilities (hat range -1..1, RX/RY for the right stick) and a proper name.
4. **HID-level correctness** – The driver owns the HID device, so `hid-generic` never binds and no grab/hiding tricks are needed.

In short: the SDL mapping fixes the **interpretation** in Steam, the driver fixes the **device** for everyone.

## Requirements

- Linux kernel headers for the running kernel (`/lib/modules/$(uname -r)/build`)
- `dkms`
- `input` group (or the udev ACL provided by the installed rules)
- Nimbus controller paired over Bluetooth
- Rust (the installers build the userspace tools)

## Installation

```bash
./install.sh            # bash installer
# or
./install.fish          # fish equivalent
```

`install.sh`:

- builds and installs the userspace tools (`nimbus4linux`, `nimbus4linux-tray`)
- installs the user systemd units and enables the tray service (the userspace
  daemon unit is installed but left disabled: it conflicts with the kernel driver)
- installs the udev rules
- installs the icons
- installs the SDL mapping
- installs the kernel module via DKMS (removing any stale build first)

Then **reboot** (or disconnect/reconnect the controller) so the driver binds to the Nimbus.

Uninstall:

```bash
./install.sh --uninstall
# or
./install.fish --uninstall
```

### USB charging and tray (optional)

When the Nimbus is plugged in for charging while Bluetooth is active, the
driver also claims the USB HID interface (`1038:1420`) and exposes it only as
`hidraw`: it no longer appears as a second controller in Steam.

`install.sh` installs `nimbus4linux-tray` and enables its user service. The tray
shows the Nimbus icon, `charging (USB)` when the controller is plugged in, and
the Bluetooth state.

To run it without the service:

```bash
cargo build --release --bin nimbus4linux-tray
./target/release/nimbus4linux-tray
```

The `nimbus4linux.service` unit (userspace daemon) is installed but not enabled:
it conflicts with the kernel driver. Enable it manually only if you want the
fallback daemon:

```bash
systemctl --user enable --now nimbus4linux.service
```

### Packaging

- **Arch**: `packaging/arch/PKGBUILD` (`makepkg -si`)
- **Debian/Ubuntu**: `debian/` (`dpkg-buildpackage -us -uc -b`)
- **Fedora/RHEL**: `packaging/rpm/nimbus4linux.spec` (`rpmbuild -ba`)

The packages install the DKMS driver, udev rules, SDL mapping and icons; the
userspace daemon (`src/bin/nimbus4linux`) and its systemd unit remain optional
and are not installed.

Flatpak and AppImage are not suitable for this project: they sandbox userspace
applications and cannot install kernel modules, DKMS sources or udev rules.

## Building from source

```bash
# userspace tools
cargo build --release

# kernel module (auto-detects clang-built kernels such as CachyOS)
cd kernel && make
```

## Verifying

```bash
# the device must be bound to our driver
ls /sys/bus/hid/drivers/nimbus4linux/

# single input device, named "Steelseries Nimbus"
cat /proc/bus/input/devices | grep -A6 "Steelseries Nimbus"

# test buttons, d-pad and sticks
evtest
```

In Steam the controller appears as `Steelseries Nimbus` and is usable out of the box; if the d-pad is not recognized, reset the device layout in Steam (Settings → Controller).

## Troubleshooting

- **The old "Nimbus" device is still there**: it means `hid-generic` owns the device. Reconnect Bluetooth, or:
  ```bash
  echo 0005:0111:1420.0011 | sudo tee /sys/bus/hid/drivers/hid-generic/unbind
  echo 0005:0111:1420.0011 | sudo tee /sys/bus/hid/drivers/nimbus4linux/bind
  ```
- **Code changes are not applied**: DKMS can reuse a stale build tree. Always remove and re-add the package (`install.sh` does this), or:
  ```bash
  sudo dkms remove -m nimbus4linux -v 0.2.4 --all
  sudo dkms add -m nimbus4linux -v 0.2.4
  sudo dkms install -m nimbus4linux -v 0.2.4
  sudo reboot
  ```
- **Steam does not see the d-pad**: reset the controller layout in Steam, and make sure the SDL mapping file is installed (re-login required for `environment.d`).
- **The Nimbus does not respond in-game when a second controller is connected**: Steam/Proton assigns slots in connection order; a USB DualSense can take slot 0 (player 1) while the Nimbus gets slot 1 (player 2). Many single-player games (e.g. Slime Rancher) only read slot 0. Unplug the other controller, or try reordering controllers in Steam (Big Picture → Settings → Controller → Reorder Controllers) to move the Nimbus to first place.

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
| L2 | Button 7 | ABS_Z |
| R2 | Button 8 | ABS_RZ |
| menu | Consumer AC Home (0x223) | BTN_START |
| left stick | X, Y | ABS_X, ABS_Y |
| right stick | Z, Rz | ABS_RX, ABS_RY |

## Project structure

```
kernel/
├── nimbus4linux_hid.c   # HID kernel driver
├── Makefile             # kbuild (auto LLVM detection)
└── dkms.conf            # DKMS package
src/bin/nimbus4linux/    # userspace daemon (fallback, no tray)
src/bin/nimbus4linux-tray.rs # optional tray icon (charging/Bluetooth state)
src/bin/device-finder.rs # HID device listing utility
packaging/50-nimbus4linux.conf  # SDL controller mapping
udev/99-nimbus4linux.rules
systemd/nimbus4linux.service    # optional, only for the userspace daemon
systemd/nimbus4linux-tray.service # optional tray autostart
install.sh / install.fish
run.fish / run.sh, debug.fish / debug.sh
docs/dkms-approach.md          # design notes
```

## Notes and limitations

- Battery level is not exposed by this controller under Linux (no HID battery field, no BlueZ battery): reading it would require reverse engineering. The `--layout` and `--battery` options dump the HID descriptor and the feature reports, to check whether the controller exposes it.
- Steam's controller UI always shows its built-in generic icon; per-device custom icons are not supported by Steam.
- The kernel approach replaces the previous userspace daemon: the two must not run together.
- Tested with Steam on CachyOS.

## Disclaimer

This project was created with **OpenCode** using the **SubQ Savant 1.4 Free** model, and was tested with Steam on CachyOS.

Version **0.2.4** is a maintenance revision prepared by an AI coding assistant (Qwen) at the author's request: it applies the fixes that came out of a code review (HID descriptor long-item parsing, fatal-error handling in the userspace daemon, systemd restart limits, tray warning spam) while keeping all previous credits, authorship and references unchanged.

The current version is **0.2.4**: this is a project in development, so behavior and mappings may change. The software is provided "as is", without warranty of any kind (see License).

"MFi" is a trademark of Apple Inc.

## License

BSD-3-Clause - see the [LICENSE](LICENSE) file.

Copyright (c) 2026, Manuel Balbi. All rights reserved.

## Credits, BSD-3-Clause Scope & Trademarks

The project logo (Tux holding a stylized game controller) was generated with Google Gemini based on earlier visual iterations and user-provided reference imagery.

Source code is licensed under the BSD 3-Clause License; nothing in that license or this notice grants any trademark rights or authorization to use third-party names or marks for endorsement. This project is independent and unofficial, and is not affiliated with, endorsed by, or sponsored by SteelSeries, the Linux Foundation, or the creators of Tux. SteelSeries and related marks are trademarks of their respective owners.
