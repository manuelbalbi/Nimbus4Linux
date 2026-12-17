//! System tray icon (StatusNotifierItem) for Nimbus4Linux.

use ksni::menu::StandardItem;
use ksni::{Category, Icon, MenuItem, Tray};

/// State shown in the tray menu, updated from the HID thread.
#[derive(Debug, Clone, Default)]
pub struct TrayState {
    pub status: String,
    pub device: String,
    pub grabbed: bool,
}

pub struct NimbusTray {
    pub state: TrayState,
}

/// Draw a small white cloud ("Nimbus" = cloud) as ARGB32 pixmap.
fn cloud_icon() -> Icon {
    const W: i32 = 22;
    const H: i32 = 22;
    let mut data = vec![0u8; (W * H * 4) as usize];

    // Union of circles forming a cloud.
    let circles: [(f32, f32, f32); 4] = [
        (7.0, 13.0, 4.5),
        (11.0, 10.0, 5.5),
        (15.0, 12.5, 4.0),
        (11.0, 14.5, 5.0),
    ];

    for y in 0..H {
        for x in 0..W {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;
            let inside = circles.iter().any(|&(cx, cy, r)| {
                let dx = px - cx;
                let dy = py - cy;
                dx * dx + dy * dy <= r * r
            });
            if inside {
                let idx = ((y * W + x) * 4) as usize;
                // ARGB32 network byte order: A, R, G, B.
                data[idx] = 0xFF;
                data[idx + 1] = 0xFF;
                data[idx + 2] = 0xFF;
                data[idx + 3] = 0xFF;
            }
        }
    }

    Icon {
        width: W,
        height: H,
        data,
    }
}

impl Tray for NimbusTray {
    fn id(&self) -> String {
        "nimbus4linux".into()
    }

    fn title(&self) -> String {
        "Nimbus4Linux".into()
    }

    fn category(&self) -> Category {
        Category::Hardware
    }

    fn icon_name(&self) -> String {
        "input-gaming".into()
    }

    fn icon_pixmap(&self) -> Vec<Icon> {
        vec![cloud_icon()]
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip {
            title: "Nimbus4Linux".into(),
            description: format!(
                "{}\nController: {}\nNascosto: {}",
                self.state.status,
                self.state.device,
                if self.state.grabbed { "sì" } else { "no" }
            ),
            ..Default::default()
        }
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        vec![
            StandardItem {
                label: format!("Controller: {}", self.state.device),
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: format!("Stato: {}", self.state.status),
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: format!(
                    "Controller fisico nascosto: {}",
                    if self.state.grabbed { "sì" } else { "no" }
                ),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Riavvia servizio".into(),
                activate: Box::new(|_| {
                    let _ = std::process::Command::new("systemctl")
                        .args(["--user", "restart", "nimbus4linux.service"])
                        .spawn();
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Esci".into(),
                activate: Box::new(|_| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}
