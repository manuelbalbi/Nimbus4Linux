//! Nimbus4Linux daemon.
//!
//! 1. Finds the Nimbus controller.
//! 2. Reads its raw reports from /dev/hidrawX.
//! 3. Hides the physical device from SDL/Steam (EVIOCGRAB).
//! 4. Exposes a virtual controller named "Nimbus4Linux" via uinput.
//! 5. Runs in background (--daemon or systemd) with a tray icon.

mod controller;
mod descriptor;
mod grab;
mod tray;
mod virtual_device;

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use std::thread;
use std::time::Duration;
use tokio::sync::mpsc;
use ksni::TrayMethods;

#[derive(Parser, Debug)]
#[command(
    name = "nimbus4linux",
    version,
    about = "Legge il controller Nimbus da /dev/hidrawX e lo espone come controller virtuale 'Nimbus4Linux' via uinput"
)]
struct Args {
    /// Stampa i report HID grezzi (hex) ricevuti dal controller
    #[arg(long)]
    dump: bool,
    /// Non catturare (nascondere) il controller fisico
    #[arg(long)]
    no_grab: bool,
    /// Non mostrare l'icona nella tray
    #[arg(long)]
    no_tray: bool,
    /// Elenca i dispositivi HID e termina
    #[arg(long)]
    list: bool,
    /// Stampa il layout HID decodificato e termina
    #[arg(long)]
    layout: bool,
    /// Esegui in background (daemon)
    #[arg(long)]
    daemon: bool,
    /// Nome del controller virtuale
    #[arg(long, default_value = "Nimbus4Linux")]
    name: String,
}

fn main() -> Result<()> {
    let args = Args::parse();

    if args.list {
        for dev in controller::list_devices()? {
            println!(
                "{:<24} {:<32} manufacturer={:?} serial={:?}",
                dev.path.display().to_string(),
                dev.product,
                dev.manufacturer,
                dev.serial
            );
        }
        return Ok(());
    }

    // Daemonize must happen before the tokio runtime (and any thread) is created.
    if args.layout {
        let info = controller::find_nimbus()?
            .ok_or_else(|| anyhow!("controller Nimbus non trovato: verifica il pairing Bluetooth"))?;
        println!("Trovato: {} ({})", info.product, info.path.display());
        let raw = controller::RawHid::open(&info.path)?;
        println!("report numerati: {}", raw.layout.numbered);
        for field in &raw.layout.fields {
            println!(
                "{:<6} usage=0x{:02x} offset={:<3} size={} logical={}..{}",
                format!("{:?}", field.kind),
                field.usage,
                field.bit_offset,
                field.bit_size,
                field.logical_min,
                field.logical_max
            );
        }
        return Ok(());
    }

    if args.daemon {
        daemonize()?;
    }

    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(run(args))
}

fn daemonize() -> Result<()> {
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR").unwrap_or_else(|_| "/tmp".to_string());
    let pid_file = format!("{runtime_dir}/nimbus4linux.pid");

    daemonize::Daemonize::new()
        .pid_file(pid_file)
        .working_directory("/")
        .start()
        .context("daemonize fallito")?;

    Ok(())
}

async fn run(args: Args) -> Result<()> {
    // 1) Find the controller.
    let info = controller::find_nimbus()?
        .ok_or_else(|| anyhow!("controller Nimbus non trovato: verifica il pairing Bluetooth"))?;
    println!("Trovato: {} ({})", info.product, info.path.display());

    // 2) Open hidraw and read the report descriptor.
    let raw = controller::RawHid::open(&info.path)?;
    println!(
        "Layout HID: {} campi (report numerati: {})",
        raw.layout.fields.len(),
        raw.layout.numbered
    );

    // 3) Hide the physical controller from SDL/Steam/etc.
    let _grab = if args.no_grab {
        None
    } else {
        let g = grab::grab_all(&info.path)?;
        println!(
            "Controller fisico nascosto ({} nodi evdev catturati)",
            g.device_count()
        );
        Some(g)
    };

    // 4) Create the virtual controller.
    let virt = virtual_device::VirtualController::create(&args.name)?;
    println!("Controller virtuale '{}' creato", args.name);

    let (tx, mut rx) = mpsc::unbounded_channel::<tray::TrayState>();

    let initial_state = tray::TrayState {
        status: "In esecuzione".to_string(),
        device: info.product.clone(),
        grabbed: !args.no_grab,
    };
    let _ = tx.send(initial_state.clone());

    // 5) HID reader thread: reads hidraw and writes to uinput.
    let dump = args.dump;
    let device_name = info.product.clone();
    thread::Builder::new()
        .name("nimbus-hid".into())
        .spawn(move || hid_loop(raw, virt, tx, dump, device_name))
        .context("impossibile avviare il thread HID")?;

    // 6) Tray icon.
    let tray_handle = if args.no_tray {
        None
    } else {
        let tray = tray::NimbusTray {
            state: initial_state,
        };
        match tray.spawn().await {
            Ok(handle) => Some(handle),
            Err(e) => {
                eprintln!("tray non disponibile: {e}");
                None
            }
        }
    };

    // 7) Wait for tray updates or termination signals.
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            message = rx.recv() => {
                if let Some(state) = message {
                    if let Some(handle) = &tray_handle {
                        handle.update(move |tray| {
                            tray.state = state;
                        }).await;
                    }
                }
            }
            _ = tokio::signal::ctrl_c() => break,
            _ = sigterm.recv() => break,
        }
    }

    println!("Nimbus4Linux terminato");
    Ok(())
}

/// Blocking loop: hidraw -> decode -> uinput.
fn hid_loop(
    mut raw: controller::RawHid,
    mut virt: virtual_device::VirtualController,
    tx: mpsc::UnboundedSender<tray::TrayState>,
    dump: bool,
    device_name: String,
) {
    let mut buf = [0u8; 1024];
    let mut reports: u64 = 0;

    loop {
        match raw.read_report(&mut buf) {
            Ok(n) if n > 0 => {
                reports += 1;
                let report = &buf[..n];
                let events = controller::map_report(&raw.layout, report);
                if dump {
                    println!("report {:4} byte: {:02x?}", n, report);
                    for event in &events {
                        println!("   -> {:?} = {}", event.code, event.value);
                    }
                }
                if let Err(e) = virt.apply(&events) {
                    eprintln!("errore uinput: {e:#}");
                }
                if reports % 500 == 0 {
                    let _ = tx.send(tray::TrayState {
                        status: format!("{reports} report ricevuti"),
                        device: device_name.clone(),
                        grabbed: true,
                    });
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                eprintln!("errore lettura hidraw: {e}");
                thread::sleep(Duration::from_millis(500));
            }
        }
    }
}
