//! Nimbus controller discovery, raw HID access and report decoding.

use anyhow::{Context, Result};
use hidapi::HidApi;
use std::fs::File;
use std::io::Read;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

use crate::descriptor::{
    extract_value, field_value, parse_descriptor, FieldKind, RawField, ReportLayout, ReportType,
};

/// Kernel struct for HIDIOCGRDESC.
#[repr(C)]
struct HidrawReportDescriptor {
    size: u32,
    value: [u8; 4096],
}

nix::ioctl_read!(hidraw_get_report_descriptor_size, b'H', 0x01, libc::c_int);
nix::ioctl_read!(hidraw_get_report_descriptor, b'H', 0x02, HidrawReportDescriptor);

/// Buffer per HIDIOCGFEATURE(len): il primo byte è il report ID.
#[repr(C)]
struct HidrawFeatureReport {
    value: [u8; 256],
}

nix::ioctl_readwrite!(hidraw_get_feature_report, b'H', 0x07, HidrawFeatureReport);

/// ID massimo provato quando il descriptor non dichiara feature report.
const FEATURE_PROBE_MAX: u8 = 15;

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub path: PathBuf,
    pub product: String,
    pub manufacturer: Option<String>,
    pub serial: Option<String>,
}

/// Enumerate all HID devices.
pub fn list_devices() -> Result<Vec<DeviceInfo>> {
    let api = HidApi::new().context("impossibile inizializzare hidapi")?;
    let mut out = Vec::new();
    for dev in api.device_list() {
        out.push(DeviceInfo {
            path: PathBuf::from(dev.path().to_string_lossy().into_owned()),
            product: dev.product_string().unwrap_or("<sconosciuto>").to_string(),
            manufacturer: dev.manufacturer_string().map(|s| s.to_string()),
            serial: dev.serial_number().map(|s| s.to_string()),
        });
    }
    Ok(out)
}

/// Find the first HID device whose product name contains "nimbus".
pub fn find_nimbus() -> Result<Option<DeviceInfo>> {
    let devices = list_devices()?;
    Ok(devices
        .into_iter()
        .find(|d| d.product.to_lowercase().contains("nimbus")))
}

/// Raw HID device opened directly on /dev/hidrawX.
pub struct RawHid {
    file: File,
    pub layout: ReportLayout,
}

impl RawHid {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).with_context(|| {
            format!(
                "impossibile aprire {} (permessi insufficienti? verifica la regola udev, il gruppo input e fai logout/login)",
                path.display()
            )
        })?;

        let mut size: libc::c_int = 0;
        unsafe {
            hidraw_get_report_descriptor_size(file.as_raw_fd(), &mut size)
                .context("HIDIOCGRDESCSIZE fallita")?;
        }

        let mut descriptor = HidrawReportDescriptor {
            size: size.max(0) as u32,
            value: [0u8; 4096],
        };
        if size > 0 {
            unsafe {
                hidraw_get_report_descriptor(file.as_raw_fd(), &mut descriptor)
                    .context("HIDIOCGRDESC fallita")?;
            }
        }

        let len = (descriptor.size as usize).min(4096);
        let layout = parse_descriptor(&descriptor.value[..len]);

        Ok(Self {
            file,
            layout,
        })
    }

    /// Blocking read of one input report (report id included when numbered).
    pub fn read_report(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.file.read(buf)
    }

    /// Legge un feature report dal device (il primo byte del buffer è l'ID).
    fn read_feature_report(&self, id: u8) -> nix::Result<(usize, HidrawFeatureReport)> {
        let mut report = HidrawFeatureReport { value: [0u8; 256] };
        report.value[0] = id;
        let n = unsafe { hidraw_get_feature_report(self.file.as_raw_fd(), &mut report) }?;
        let n = (n as usize).min(report.value.len());
        Ok((n, report))
    }

    /// Legge i feature report dichiarati dal descriptor e ne decodifica i campi.
    /// Prova anche gli ID non dichiarati (read-only) per scovare report nascosti.
    pub fn dump_feature_reports(&self) -> Result<()> {
        let mut ids: Vec<u8> = self
            .layout
            .raw_fields
            .iter()
            .filter(|f| f.report_type == ReportType::Feature)
            .map(|f| f.report_id)
            .collect();
        ids.sort_unstable();
        ids.dedup();

        if ids.is_empty() {
            println!("Nessun feature report dichiarato nel descriptor HID.");
        }

        for &id in &ids {
            let fields: Vec<&RawField> = self
                .layout
                .raw_fields
                .iter()
                .filter(|f| f.report_type == ReportType::Feature && f.report_id == id)
                .collect();
            let max_bits = fields
                .iter()
                .map(|f| f.bit_offset + f.bit_size)
                .max()
                .unwrap_or(0);
            let expected = (max_bits as usize).div_ceil(8).max(1);

            match self.read_feature_report(id) {
                Ok((n, report)) => {
                    println!(
                        "feature report id={id} ({expected} byte attesi, {n} letti): {:02x?}",
                        &report.value[..n]
                    );
                    // Per i report numerati il primo byte è il report ID.
                    let payload = if id != 0 && n > 0 {
                        &report.value[1..n]
                    } else {
                        &report.value[..n]
                    };
                    for field in fields {
                        let value = extract_value(
                            payload,
                            field.bit_offset,
                            field.bit_size,
                            field.logical_min < 0,
                        );
                        let mut tags = Vec::new();
                        if field.is_battery() {
                            tags.push("batteria");
                        }
                        if field.is_vendor() {
                            tags.push("vendor");
                        }
                        println!(
                            "    usage={:04x}:{:04x} offset={} size={} valore={} logical={}..{} [{}]",
                            field.usage_page,
                            field.usage,
                            field.bit_offset,
                            field.bit_size,
                            value,
                            field.logical_min,
                            field.logical_max,
                            tags.join(", ")
                        );
                    }
                }
                Err(e) => println!("feature report id={id}: errore ({e})"),
            }
        }

        println!("Provo feature report non dichiarati (id 0..={FEATURE_PROBE_MAX}):");
        let mut found = false;
        for id in 0..=FEATURE_PROBE_MAX {
            if ids.contains(&id) {
                continue;
            }
            if let Ok((n, report)) = self.read_feature_report(id) {
                found = true;
                println!("feature report id={id}: {n} byte: {:02x?}", &report.value[..n]);
            }
        }
        if !found {
            println!("  nessuna risposta");
        }

        Ok(())
    }
}

/// A single mapped event ready to be written to the virtual device.
#[derive(Debug, Clone, Copy)]
pub enum MappedCode {
    Key(u16),
    Abs(u16),
}

#[derive(Debug, Clone, Copy)]
pub struct MappedEvent {
    pub code: MappedCode,
    pub value: i32,
}

// Standard Linux gamepad key codes.
const BTN_SOUTH: u16 = 0x130;
const BTN_EAST: u16 = 0x131;
const BTN_NORTH: u16 = 0x133;
const BTN_WEST: u16 = 0x134;
const BTN_TL: u16 = 0x136;
const BTN_TR: u16 = 0x137;
const BTN_TL2: u16 = 0x138;
const BTN_TR2: u16 = 0x139;
const BTN_START: u16 = 0x13b;

/// Button number (1-based, as declared in the HID descriptor) -> evdev code.
/// Verified on a real Nimbus: 1=A, 2=B, 3=X, 4=Y, 5=L1, 6=R1, 7=L2, 8=R2.
/// SDL maps by evdev code name: BTN_X (0x133 = NORTH) is X, BTN_Y (0x134 = WEST) is Y.
pub const BUTTON_MAP: [u16; 16] = [
    BTN_SOUTH,  // 1  A
    BTN_EAST,   // 2  B
    BTN_NORTH,  // 3  X
    BTN_WEST,   // 4  Y
    BTN_TL,     // 5  L1
    BTN_TR,     // 6  R1
    BTN_TL2,    // 7  L2
    BTN_TR2,    // 8  R2
    0, 0, 0, 0, 0, 0, 0, 0,
];

// evdev absolute axis codes.
pub const ABS_X: u16 = 0x00;
pub const ABS_Y: u16 = 0x01;
pub const ABS_RX: u16 = 0x03;
pub const ABS_RY: u16 = 0x04;
pub const ABS_HAT0X: u16 = 0x10;
pub const ABS_HAT0Y: u16 = 0x11;

fn axis_code(usage: u16) -> Option<u16> {
    match usage {
        0x30 => Some(ABS_X),
        0x31 => Some(ABS_Y),
        // SDL treats ABS_Z/ABS_RZ as triggers: the right stick must be RX/RY.
        0x32 => Some(ABS_RX),
        0x35 => Some(ABS_RY),
        _ => None,
    }
}

/// Convert a logical value in [-32768, 32767].
fn scale(value: i64, logical_min: i64, logical_max: i64) -> i32 {
    if logical_max <= logical_min {
        return 0;
    }
    let ratio = (value - logical_min) as f64 / (logical_max - logical_min) as f64;
    // Center of the range maps exactly to 0.
    ((ratio - 0.5) * 65535.0)
        .round()
        .clamp(-32768.0, 32767.0) as i32
}

/// Decode one raw report into mapped events.
pub fn map_report(layout: &ReportLayout, report: &[u8]) -> Vec<MappedEvent> {
    if report.is_empty() {
        return Vec::new();
    }

    // hidraw includes the report id as first byte for numbered reports.
    let (report_id, payload) = if layout.numbered {
        (report[0], &report[1..])
    } else {
        (0u8, report)
    };

    let mut events = Vec::new();
    let mut dpad_present = false;
    let mut hat_x = 0i32;
    let mut hat_y = 0i32;

    for field in layout.fields.iter().filter(|f| f.report_id == report_id) {
        let value = field_value(payload, field);
        match field.kind {
            FieldKind::Button => {
                let idx = field.usage.saturating_sub(1) as usize;
                if let Some(&code) = BUTTON_MAP.get(idx) {
                    if code != 0 {
                        events.push(MappedEvent {
                            code: MappedCode::Key(code),
                            value: if value != 0 { 1 } else { 0 },
                        });
                    }
                }
            }
            FieldKind::Axis => {
                if let Some(code) = axis_code(field.usage) {
                    let scaled = scale(value, field.logical_min, field.logical_max);
                    // The Nimbus reports "up" as positive, evdev wants negative.
                    let scaled = match field.usage {
                        0x31 | 0x35 => (-scaled).clamp(-32768, 32767),
                        _ => scaled,
                    };
                    events.push(MappedEvent {
                        code: MappedCode::Abs(code),
                        value: scaled,
                    });
                }
            }
            FieldKind::Hat => {
                // Hat switch: 8 positions, rotated clockwise from north.
                // Normalize on the declared logical range (0..7, 1..8, ...).
                let index = value - field.logical_min;
                // evdev convention: HAT0Y -1 = up, +1 = down.
                let (x, y) = if (0..=7).contains(&index) {
                    let x = [0, 1, 1, 1, 0, -1, -1, -1][index as usize];
                    let y = [-1, -1, 0, 1, 1, 1, 0, -1][index as usize];
                    (x, y)
                } else {
                    (0, 0)
                };
                events.push(MappedEvent {
                    code: MappedCode::Abs(ABS_HAT0X),
                    value: x,
                });
                events.push(MappedEvent {
                    code: MappedCode::Abs(ABS_HAT0Y),
                    value: y,
                });
            }
            FieldKind::Dpad => {
                // Up/Down/Left/Right reported as separate fields: combine them.
                dpad_present = true;
                if value != 0 {
                    match field.usage {
                        0x90 => hat_y -= 1, // Up
                        0x91 => hat_y += 1, // Down
                        0x92 => hat_x += 1, // Right
                        0x93 => hat_x -= 1, // Left
                        _ => {}
                    }
                }
            }
            FieldKind::Home => {
                events.push(MappedEvent {
                    code: MappedCode::Key(BTN_START),
                    value: if value != 0 { 1 } else { 0 },
                });
            }
        }
    }

    if dpad_present {
        events.push(MappedEvent {
            code: MappedCode::Abs(ABS_HAT0X),
            value: hat_x.clamp(-1, 1),
        });
        events.push(MappedEvent {
            code: MappedCode::Abs(ABS_HAT0Y),
            value: hat_y.clamp(-1, 1),
        });
    }

    events
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::descriptor::InputField;

    #[test]
    fn maps_button_axis_and_hat() {
        let layout = ReportLayout {
            numbered: false,
            raw_fields: Vec::new(),
            fields: vec![
                InputField {
                    report_id: 0,
                    bit_offset: 0,
                    bit_size: 1,
                    usage: 1, // button 1
                    logical_min: 0,
                    logical_max: 1,
                    kind: FieldKind::Button,
                },
                InputField {
                    report_id: 0,
                    bit_offset: 8,
                    bit_size: 8,
                    usage: 0x30, // X
                    logical_min: -127,
                    logical_max: 127,
                    kind: FieldKind::Axis,
                },
                InputField {
                    report_id: 0,
                    bit_offset: 16,
                    bit_size: 8,
                    usage: 0x39, // hat
                    logical_min: 1,
                    logical_max: 8,
                    kind: FieldKind::Hat,
                },
            ],
        };

        // button 1 pressed, X = 0x7F (max), hat = 2 (east)
        let report = [0x01, 0x7F, 0x02];
        let events = map_report(&layout, &report);

        let key = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Key(BTN_SOUTH)))
            .unwrap();
        assert_eq!(key.value, 1);

        let x = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Abs(ABS_X)))
            .unwrap();
        assert_eq!(x.value, 32767);

        let hat_x = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Abs(ABS_HAT0X)))
            .unwrap();
        let hat_y = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Abs(ABS_HAT0Y)))
            .unwrap();
        // hat logical range is 1..=8: value 2 is the second position (NE).
        assert_eq!((hat_x.value, hat_y.value), (1, -1));
    }

    #[test]
    fn combines_dpad_directions() {
        let dpad = |usage: u16| InputField {
            report_id: 0,
            bit_offset: match usage {
                0x90 => 0,
                0x92 => 8,
                0x91 => 16,
                0x93 => 24,
                _ => unreachable!(),
            },
            bit_size: 8,
            usage,
            logical_min: 0,
            logical_max: 255,
            kind: FieldKind::Dpad,
        };
        let layout = ReportLayout {
            numbered: false,
            raw_fields: Vec::new(),
            fields: vec![dpad(0x90), dpad(0x92), dpad(0x91), dpad(0x93)],
        };

        // Up + Right pressed, Down + Left released.
        let report = [255, 255, 0, 0];
        let events = map_report(&layout, &report);
        let hat = |code: u16| {
            events
                .iter()
                .find(|e| matches!(e.code, MappedCode::Abs(c) if c == code))
                .unwrap()
                .value
        };
        assert_eq!((hat(ABS_HAT0X), hat(ABS_HAT0Y)), (1, -1));

        // Everything released -> neutral.
        let events = map_report(&layout, &[0, 0, 0, 0]);
        let hat = |code: u16| {
            events
                .iter()
                .find(|e| matches!(e.code, MappedCode::Abs(c) if c == code))
                .unwrap()
                .value
        };
        assert_eq!((hat(ABS_HAT0X), hat(ABS_HAT0Y)), (0, 0));

        // The real Nimbus sends 17-byte reports (7 bits of trailing padding):
        // it must be ignored, fields still decoded from the first bytes.
        let events = map_report(&layout, &[255, 255, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let hat = |code: u16| {
            events
                .iter()
                .find(|e| matches!(e.code, MappedCode::Abs(c) if c == code))
                .unwrap()
                .value
        };
        assert_eq!((hat(ABS_HAT0X), hat(ABS_HAT0Y)), (1, -1));
    }

    #[test]
    fn maps_home_button_and_inverts_y_axis() {
        let layout = ReportLayout {
            numbered: false,
            raw_fields: Vec::new(),
            fields: vec![
                InputField {
                    report_id: 0,
                    bit_offset: 0,
                    bit_size: 8,
                    usage: 0x31, // Y
                    logical_min: -127,
                    logical_max: 127,
                    kind: FieldKind::Axis,
                },
                InputField {
                    report_id: 0,
                    bit_offset: 8,
                    bit_size: 1,
                    usage: 0x223, // AC Home
                    logical_min: 0,
                    logical_max: 1,
                    kind: FieldKind::Home,
                },
            ],
        };

        // Y = +127 (stick pushed up), home pressed.
        let events = map_report(&layout, &[0x7F, 0x01]);

        let y = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Abs(ABS_Y)))
            .unwrap();
        // Up must become negative in evdev convention.
        assert_eq!(y.value, -32767);

        let home = events
            .iter()
            .find(|e| matches!(e.code, MappedCode::Key(BTN_START)))
            .unwrap();
        assert_eq!(home.value, 1);
    }

    #[test]
    fn right_stick_axes_are_rx_ry() {
        let layout = ReportLayout {
            numbered: false,
            raw_fields: Vec::new(),
            fields: vec![
                InputField {
                    report_id: 0,
                    bit_offset: 0,
                    bit_size: 8,
                    usage: 0x32, // Z -> right stick X
                    logical_min: -127,
                    logical_max: 127,
                    kind: FieldKind::Axis,
                },
                InputField {
                    report_id: 0,
                    bit_offset: 8,
                    bit_size: 8,
                    usage: 0x35, // Rz -> right stick Y
                    logical_min: -127,
                    logical_max: 127,
                    kind: FieldKind::Axis,
                },
            ],
        };

        let events = map_report(&layout, &[0x40, 0x40]);
        assert!(events
            .iter()
            .any(|e| matches!(e.code, MappedCode::Abs(ABS_RX))));
        assert!(events
            .iter()
            .any(|e| matches!(e.code, MappedCode::Abs(ABS_RY))));
        assert!(!events
            .iter()
            .any(|e| matches!(e.code, MappedCode::Abs(ABS_X))));
    }
}
