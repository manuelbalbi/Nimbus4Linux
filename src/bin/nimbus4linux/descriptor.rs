//! Minimal HID report descriptor parser.
//!
//! Reads the HID report descriptor exposed by the kernel and builds a
//! layout of the input fields (buttons, axes, hat switches) with their bit
//! offsets inside each input report. This makes the daemon independent from
//! the specific report layout of the Nimbus controller.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldKind {
    Button,
    Axis,
    Hat,
    /// Generic Desktop Up/Down/Left/Right (0x90..=0x93), often used for d-pads.
    Dpad,
    /// Consumer page AC Home (0x223): the MFi "menu" button.
    Home,
}

#[derive(Debug, Clone)]
pub struct InputField {
    pub report_id: u8,
    pub bit_offset: u32,
    pub bit_size: u32,
    pub usage: u16,
    pub logical_min: i64,
    pub logical_max: i64,
    pub kind: FieldKind,
}

#[derive(Debug, Default)]
pub struct ReportLayout {
    pub fields: Vec<InputField>,
    /// True when the device uses numbered reports (report id is the first
    /// byte of every report read from hidraw).
    pub numbered: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct GlobalState {
    usage_page: u32,
    logical_min: i32,
    logical_max: i32,
    report_size: u32,
    report_count: u32,
    report_id: u8,
}

/// Parse a HID report descriptor and extract the input fields.
pub fn parse_descriptor(data: &[u8]) -> ReportLayout {
    let mut layout = ReportLayout::default();
    let mut g = GlobalState::default();
    let mut stack: Vec<GlobalState> = Vec::new();
    let mut usages: Vec<u32> = Vec::new();
    let mut usage_min: Option<u32> = None;
    let mut usage_max: Option<u32> = None;
    // Bit offset counter, kept separately for each report id.
    let mut bit_offsets = std::collections::HashMap::<u8, u32>::new();

    let mut i = 0usize;
    while i < data.len() {
        let prefix = data[i];
        i += 1;

        // Long item (rare, only used by vendor specific data).
        if prefix == 0xFE {
            if i + 1 >= data.len() {
                break;
            }
            let size = data[i] as usize;
            i += 2 + size;
            continue;
        }

        let size = match prefix & 0x03 {
            0 => 0,
            1 => 1,
            2 => 2,
            _ => 4,
        };
        let typ = (prefix >> 2) & 0x03;
        let tag = (prefix >> 4) & 0x0F;

        if i + size > data.len() {
            break;
        }
        let raw = &data[i..i + size];
        i += size;

        let value_u32 = match size {
            0 => 0,
            1 => raw[0] as u32,
            2 => u16::from_le_bytes([raw[0], raw[1]]) as u32,
            4 => u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
            _ => 0,
        };
        let value_i32 = match size {
            0 => 0,
            1 => raw[0] as i8 as i32,
            2 => i16::from_le_bytes([raw[0], raw[1]]) as i32,
            4 => i32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]),
            _ => 0,
        };

        match typ {
            // Main items
            0 => match tag {
                0x8 => {
                    // Input
                    let constant = value_u32 & 0x01 != 0;
                    let offset = bit_offsets.entry(g.report_id).or_insert(0);
                    for n in 0..g.report_count {
                        let usage = if !usages.is_empty() {
                            let idx = (n as usize).min(usages.len() - 1);
                            usages[idx]
                        } else if let (Some(min), Some(max)) = (usage_min, usage_max) {
                            (min + n).min(max)
                        } else {
                            0
                        };

                        if !constant && g.report_size > 0 {
                            let usage_page = (usage >> 16) as u16;
                            let usage_id = (usage & 0xFFFF) as u16;
                            let kind = match usage_page {
                                0x09 => Some(FieldKind::Button),
                                0x01 => match usage_id {
                                    0x30..=0x38 => Some(FieldKind::Axis),
                                    0x39 => Some(FieldKind::Hat),
                                    0x90..=0x93 => Some(FieldKind::Dpad),
                                    _ => None,
                                },
                                0x0C => match usage_id {
                                    0x223 => Some(FieldKind::Home),
                                    _ => None,
                                },
                                _ => None,
                            };
                            if let Some(kind) = kind {
                                layout.fields.push(InputField {
                                    report_id: g.report_id,
                                    bit_offset: *offset,
                                    bit_size: g.report_size,
                                    usage: usage_id,
                                    logical_min: g.logical_min as i64,
                                    logical_max: g.logical_max as i64,
                                    kind,
                                });
                                if g.report_id != 0 {
                                    layout.numbered = true;
                                }
                            }
                        }
                        *offset += g.report_size;
                    }
                    usages.clear();
                    usage_min = None;
                    usage_max = None;
                }
                0x9 | 0xB => {
                    // Output / Feature
                    usages.clear();
                    usage_min = None;
                    usage_max = None;
                }
                0xA => {
                    // Collection
                    usages.clear();
                    usage_min = None;
                    usage_max = None;
                }
                0xC => {
                    // End Collection
                }
                _ => {}
            },
            // Global items
            1 => match tag {
                0x0 => g.usage_page = value_u32,
                0x1 => g.logical_min = value_i32,
                0x2 => g.logical_max = value_i32,
                0x7 => g.report_size = value_u32,
                0x8 => g.report_id = value_u32 as u8,
                0x9 => g.report_count = value_u32,
                0xA => stack.push(g),
                0xB => {
                    if let Some(s) = stack.pop() {
                        g = s;
                    }
                }
                _ => {}
            },
            // Local items
            2 => match tag {
                0x0 => {
                    if size == 4 {
                        // Extended usage: page is embedded in the value.
                        usages.push(value_u32);
                    } else {
                        usages.push((g.usage_page << 16) | (value_u32 & 0xFFFF));
                    }
                }
                0x1 => usage_min = Some((g.usage_page << 16) | (value_u32 & 0xFFFF)),
                0x2 => usage_max = Some((g.usage_page << 16) | (value_u32 & 0xFFFF)),
                _ => {}
            },
            _ => {}
        }
    }

    layout
}

/// Extract the (sign extended when needed) value of a field from a report
/// payload (report id already stripped).
pub fn field_value(payload: &[u8], field: &InputField) -> i64 {
    let mut raw: u64 = 0;
    for bit in 0..field.bit_size {
        let absolute = field.bit_offset + bit;
        let byte = (absolute / 8) as usize;
        let offset = absolute % 8;
        if let Some(&b) = payload.get(byte) {
            if (b >> offset) & 1 == 1 {
                raw |= 1u64 << bit;
            }
        }
    }

    if field.logical_min < 0 {
        let shift = 64 - field.bit_size;
        ((raw << shift) as i64) >> shift
    } else {
        raw as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Standard USB HID gamepad descriptor: 16 buttons, X/Y/Z/Rz axes, hat.
    const GAMEPAD_DESCRIPTOR: &[u8] = &[
        0x05, 0x01, // Usage Page (Generic Desktop)
        0x09, 0x05, // Usage (Game Pad)
        0xA1, 0x01, // Collection (Application)
        0x05, 0x09, //   Usage Page (Button)
        0x19, 0x01, //   Usage Minimum (1)
        0x29, 0x10, //   Usage Maximum (16)
        0x15, 0x00, //   Logical Minimum (0)
        0x25, 0x01, //   Logical Maximum (1)
        0x95, 0x10, //   Report Count (16)
        0x75, 0x01, //   Report Size (1)
        0x81, 0x02, //   Input (Data, Var, Abs)
        0x05, 0x01, //   Usage Page (Generic Desktop)
        0x09, 0x30, //   Usage (X)
        0x09, 0x31, //   Usage (Y)
        0x09, 0x32, //   Usage (Z)
        0x09, 0x35, //   Usage (Rz)
        0x15, 0x81, //   Logical Minimum (-127)
        0x25, 0x7F, //   Logical Maximum (127)
        0x75, 0x08, //   Report Size (8)
        0x95, 0x04, //   Report Count (4)
        0x81, 0x02, //   Input (Data, Var, Abs)
        0x05, 0x01, //   Usage Page (Generic Desktop)
        0x09, 0x39, //   Usage (Hat switch)
        0x15, 0x01, //   Logical Minimum (1)
        0x25, 0x08, //   Logical Maximum (8)
        0x75, 0x08, //   Report Size (8)
        0x95, 0x01, //   Report Count (1)
        0x81, 0x42, //   Input (Data, Var, Abs, Null State)
        0xC0, // End Collection
    ];

    fn buttons(layout: &ReportLayout) -> Vec<InputField> {
        layout
            .fields
            .iter()
            .filter(|f| f.kind == FieldKind::Button)
            .cloned()
            .collect()
    }

    #[test]
    fn parses_standard_gamepad() {
        let layout = parse_descriptor(GAMEPAD_DESCRIPTOR);
        assert!(!layout.numbered);
        assert_eq!(buttons(&layout).len(), 16);
        assert_eq!(
            layout.fields.iter().filter(|f| f.kind == FieldKind::Axis).count(),
            4
        );
        assert_eq!(
            layout.fields.iter().filter(|f| f.kind == FieldKind::Hat).count(),
            1
        );

        // Buttons start at bit 0, axes right after the 16 button bits.
        assert_eq!(buttons(&layout)[0].bit_offset, 0);
        let x = layout
            .fields
            .iter()
            .find(|f| f.kind == FieldKind::Axis && f.usage == 0x30)
            .unwrap();
        assert_eq!(x.bit_offset, 16);
    }

    #[test]
    fn extracts_signed_and_unsigned_values() {
        let layout = parse_descriptor(GAMEPAD_DESCRIPTOR);
        // 16 buttons (2 bytes) + X=0x80 + Y=0x40 + Z=0x00 + Rz=0xFF + hat=0x01
        let report = [0x01, 0x00, 0x80, 0x40, 0x00, 0xFF, 0x01];

        let axis = |usage: u16| {
            layout
                .fields
                .iter()
                .find(|f| f.kind == FieldKind::Axis && f.usage == usage)
                .unwrap()
        };

        assert_eq!(field_value(&report, axis(0x30)), -128); // 0x80 as i8
        assert_eq!(field_value(&report, axis(0x31)), 64);
        assert_eq!(field_value(&report, axis(0x35)), -1); // 0xFF as i8

        let hat = layout
            .fields
            .iter()
            .find(|f| f.kind == FieldKind::Hat)
            .unwrap();
        assert_eq!(field_value(&report, hat), 1);

        let first_button = &buttons(&layout)[0];
        assert_eq!(field_value(&report, first_button), 1);
        let second_button = &buttons(&layout)[1];
        assert_eq!(field_value(&report, second_button), 0);
    }
}
