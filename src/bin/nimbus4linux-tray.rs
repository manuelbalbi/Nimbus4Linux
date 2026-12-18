//! System tray icon for Nimbus4Linux.
//!
//! Shows whether the Nimbus is connected over Bluetooth and whether it is
//! charging over USB. The USB HID interface is hidden by the kernel driver,
//! so the tray is where the charging state stays visible.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ksni::menu::{MenuItem, StandardItem};
use ksni::{Category, ToolTip, Tray, TrayMethods};

const USB_VENDOR: &str = "1038";
const USB_PRODUCT: &str = "1420";
const BT_HID_PREFIX: &str = "0005:0111:1420.";
const ICON: &str = "nimbus4linux";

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
        ICON.into()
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

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let initial = Status::detect();
    let status = Arc::new(Mutex::new(initial));
    let handle = NimbusTray {
        status: status.clone(),
    }
    .spawn()
    .await?;

    let mut last = initial;
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    loop {
        tick.tick().await;
        let current = Status::detect();
        if current != last {
            *status.lock().unwrap() = current;
            last = current;
            let _ = handle.update(|_| {}).await;
        }
    }
}
