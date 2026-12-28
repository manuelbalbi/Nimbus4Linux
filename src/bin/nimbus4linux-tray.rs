//! System tray icon for Nimbus4Linux.
//!
//! Shows whether the Nimbus is connected over Bluetooth and whether it is
//! charging over USB. The USB HID interface is hidden by the kernel driver,
//! so the tray is where the charging state stays visible.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ksni::menu::{MenuItem, StandardItem};
use ksni::{Category, Icon, ToolTip, Tray, TrayMethods};

const USB_VENDOR: &str = "1038";
const USB_PRODUCT: &str = "1420";
const BT_HID_PREFIX: &str = "0005:0111:1420.";
const ICON: &str = "nimbus4linux";
const ICON_PNG: &[u8] = include_bytes!("../../assets/nimbus4linux-32.png");

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Status {
    usb: bool,
    bluetooth: bool,
}

impl Status {
    fn detect() -> Self {
        Self {
            usb: usb_connected(),
            bluetooth: bluetooth_connected(),
        }
    }

    fn description(self) -> String {
        match (self.usb, self.bluetooth) {
            (true, true) => "In carica via USB - Bluetooth connesso",
            (true, false) => "In carica via USB",
            (false, true) => "Bluetooth connesso",
            (false, false) => "Controller non connesso",
        }
        .to_string()
    }
}

/// Il Nimbus via USB usa il VID SteelSeries 1038 e il PID 1420.
fn usb_connected() -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/bus/usb/devices") else {
        return false;
    };
    entries.flatten().any(|entry| {
        let dir = entry.path();
        let vendor = std::fs::read_to_string(dir.join("idVendor")).unwrap_or_default();
        let product = std::fs::read_to_string(dir.join("idProduct")).unwrap_or_default();
        vendor.trim().eq_ignore_ascii_case(USB_VENDOR) && product.trim() == USB_PRODUCT
    })
}

/// Il driver DKMS registra il Nimbus Bluetooth come 0005:0111:1420.*.
fn bluetooth_connected() -> bool {
    let Ok(entries) = std::fs::read_dir("/sys/bus/hid/devices") else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .file_name()
            .to_string_lossy()
            .starts_with(BT_HID_PREFIX)
    })
}

struct NimbusTray {
    status: Arc<Mutex<Status>>,
}

impl NimbusTray {
    fn status(&self) -> Status {
        *self.status.lock().unwrap()
    }

    fn info_item(&self, label: String) -> MenuItem<Self> {
        StandardItem {
            label,
            enabled: false,
            ..Default::default()
        }
        .into()
    }
}

impl Tray for NimbusTray {
    fn id(&self) -> String {
        "nimbus4linux".into()
    }

    fn title(&self) -> String {
        "Nimbus4Linux".into()
    }

    fn icon_name(&self) -> String {
        if self.status().usb {
            // Lascia che il host usi la pixmap con il badge di carica.
            String::new()
        } else {
            ICON.into()
        }
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        if self.status().usb {
            vec![charging_tray_icon()]
        } else {
            Vec::new()
        }
    }

    fn category(&self) -> Category {
        Category::Hardware
    }

    fn tool_tip(&self) -> ToolTip {
        ToolTip {
            icon_name: ICON.into(),
            title: "Nimbus4Linux".into(),
            description: self.status().description(),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let status = self.status();
        let mut items = Vec::new();

        if status.usb {
            items.push(self.info_item("charging (USB)".into()));
        }
        items.push(self.info_item(format!(
            "Bluetooth: {}",
            if status.bluetooth {
                "connesso"
            } else {
                "non connesso"
            }
        )));
        items.push(MenuItem::Separator);
        items.push(
            StandardItem {
                label: "Esci".into(),
                icon_name: "application-exit".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        );

        items
    }
}

/// Fulmine verde (ARGB32) disegnato sopra l'icona quando il Nimbus è in carica.
fn charging_icon(size: usize) -> Icon {
    // Poligono del fulmine in coordinate 16x16, scalato alla dimensione voluta.
    const BOLT: [(f32, f32); 7] = [
        (9.0, 0.0),
        (3.0, 9.0),
        (7.0, 9.0),
        (5.0, 16.0),
        (13.0, 7.0),
        (9.0, 7.0),
        (11.0, 0.0),
    ];
    let scale = size as f32 / 16.0;
    let points: Vec<(f32, f32)> = BOLT.iter().map(|&(x, y)| (x * scale, y * scale)).collect();

    let mut mask = vec![vec![false; size]; size];
    for (y, row) in mask.iter_mut().enumerate() {
        for (x, pixel) in row.iter_mut().enumerate() {
            *pixel = point_in_polygon(x as f32 + 0.5, y as f32 + 0.5, &points);
        }
    }

    let mut data = Vec::with_capacity(size * size * 4);
    for y in 0..size {
        for x in 0..size {
            // ARGB32: verde pieno, bordo scuro, altrimenti trasparente.
            let pixel = if mask[y][x] {
                [255, 0, 220, 40]
            } else if has_filled_neighbor(x, y, &mask) {
                [255, 0, 60, 0]
            } else {
                [0, 0, 0, 0]
            };
            data.extend_from_slice(&pixel);
        }
    }

    Icon {
        width: size as i32,
        height: size as i32,
        data,
    }
}

fn point_in_polygon(x: f32, y: f32, points: &[(f32, f32)]) -> bool {
    let mut inside = false;
    let mut j = points.len() - 1;
    for i in 0..points.len() {
        let (xi, yi) = points[i];
        let (xj, yj) = points[j];
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            inside = !inside;
        }
        j = i;
    }
    inside
}

fn has_filled_neighbor(x: usize, y: usize, mask: &[Vec<bool>]) -> bool {
    let size = mask.len();
    [
        (x.wrapping_sub(1), y),
        (x + 1, y),
        (x, y.wrapping_sub(1)),
        (x, y + 1),
    ]
    .iter()
    .any(|&(nx, ny)| nx < size && ny < size && mask[ny][nx])
}

/// Decodifica il PNG dell'icona e lo converte in ARGB32.
fn decode_icon(png_data: &[u8]) -> Icon {
    let decoder = png::Decoder::new(std::io::Cursor::new(png_data));
    let mut reader = decoder.read_info().expect("icona PNG valida");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader
        .next_frame(&mut buf)
        .expect("icona PNG decodificabile");
    assert_eq!(
        info.color_type,
        png::ColorType::Rgba,
        "l'icona deve essere RGBA"
    );

    let mut data = Vec::with_capacity(info.width as usize * info.height as usize * 4);
    for i in (0..info.buffer_size()).step_by(4) {
        let pixel = &buf[i..i + 4];
        // RGBA -> ARGB32 (network byte order).
        data.extend_from_slice(&[pixel[3], pixel[0], pixel[1], pixel[2]]);
    }

    Icon {
        width: info.width as i32,
        height: info.height as i32,
        data,
    }
}

/// Icona del tray con il fulmine di carica nell'angolo in basso a destra.
fn charging_tray_icon() -> Icon {
    const BADGE_SIZE: usize = 14;

    let mut icon = decode_icon(ICON_PNG);
    let badge = charging_icon(BADGE_SIZE);
    let x0 = (icon.width as usize).saturating_sub(BADGE_SIZE);
    let y0 = (icon.height as usize).saturating_sub(BADGE_SIZE);

    for y in 0..BADGE_SIZE {
        for x in 0..BADGE_SIZE {
            let src = &badge.data[(y * BADGE_SIZE + x) * 4..][..4];
            if src[0] == 0 {
                continue;
            }
            let dst = ((y0 + y) * icon.width as usize + x0 + x) * 4;
            icon.data[dst..dst + 4].copy_from_slice(src);
        }
    }

    icon
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let initial = Status::detect();
    let status = Arc::new(Mutex::new(initial));
    let mut handle: Option<ksni::Handle<NimbusTray>> = None;
    let mut last = initial;
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    // Warning per il fallimento dello spawn del tray: stampato una sola volta
    // per connessione, altrimenti senza host StatusNotifier si ripete ogni 2 s.
    let mut tray_warned = false;

    loop {
        tick.tick().await;
        let current = Status::detect();
        let connected = current.usb || current.bluetooth;
        *status.lock().unwrap() = current;

        if connected && handle.is_none() {
            match (NimbusTray {
                status: status.clone(),
            })
            .spawn()
            .await
            {
                Ok(new_handle) => {
                    handle = Some(new_handle);
                    tray_warned = false;
                }
                Err(e) => {
                    // Una sola stampa per connessione: senza host StatusNotifier
                    // il loop riprova ogni 2 s e il log si riempirebbe.
                    if !tray_warned {
                        eprintln!("tray non disponibile (nessun host StatusNotifier?): {e}");
                        tray_warned = true;
                    }
                }
            }
        } else if !connected {
            if let Some(old) = handle.take() {
                old.shutdown().await;
            }
            tray_warned = false;
        } else if current != last {
            if let Some(handle) = &handle {
                let _ = handle.update(|_| {}).await;
            }
        }

        last = current;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_pixel(icon: &Icon, expected: [u8; 4]) -> bool {
        (0..icon.data.len())
            .step_by(4)
            .any(|i| icon.data[i..i + 4] == expected)
    }

    #[test]
    fn charging_icon_is_argb() {
        let icon = charging_icon(16);
        assert_eq!(icon.width, 16);
        assert_eq!(icon.height, 16);
        assert_eq!(icon.data.len(), 16 * 16 * 4);
        assert!(has_pixel(&icon, [255, 0, 220, 40]));
        assert!(has_pixel(&icon, [0, 0, 0, 0]));
    }

    #[test]
    fn tray_icon_gets_charging_badge() {
        let base = decode_icon(ICON_PNG);
        let charging = charging_tray_icon();

        assert_eq!(charging.width, base.width);
        assert_eq!(charging.height, base.height);
        assert_eq!(charging.data.len(), base.data.len());
        assert_ne!(charging.data, base.data);
        assert!(has_pixel(&charging, [255, 0, 220, 40]));
        assert!(!has_pixel(&base, [255, 0, 220, 40]));
    }
}
