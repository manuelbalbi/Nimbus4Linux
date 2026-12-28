//! Nimbus4Linux daemon.
//!
//! 1. Finds the Nimbus controller.
//! 2. Reads its raw reports from /dev/hidrawX.
//! 3. Hides the physical device from SDL/Steam (EVIOCGRAB).
//! 4. Exposes a virtual controller named "Nimbus4Linux" via uinput.
//! 5. Runs in background (--daemon or systemd).

mod controller;
mod descriptor;
mod grab;
mod virtual_device;

use anyhow::{anyhow, Context, Result};
use clap::Parser;
use std::thread;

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
    /// Elenca i dispositivi HID e termina
    #[arg(long)]
    list: bool,
    /// Stampa il layout HID decodificato e termina
    #[arg(long)]
    layout: bool,
    /// Legge i feature report HID (es. batteria) e termina
    #[arg(long)]
    battery: bool,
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
        println!("report input numerati: {}", raw.layout.numbered);
        for field in &raw.layout.raw_fields {
            let report_type = match field.report_type {
                descriptor::ReportType::Input => "input",
                descriptor::ReportType::Output => "output",
                descriptor::ReportType::Feature => "feature",
            };
            let kind = field
                .kind
                .map(|k| format!(" kind={k:?}"))
                .unwrap_or_default();
            let mut tags = Vec::new();
            if field.is_battery() {
                tags.push("batteria");
            }
            if field.is_vendor() {
                tags.push("vendor");
            }
            let tags = if tags.is_empty() {
                String::new()
            } else {
                format!(" [{}]", tags.join(", "))
            };
            println!(
                "{report_type:<7} id={:<3} offset={:<4} size={:<3} usage={:04x}:{:04x} logical={}..{}{kind}{tags}",
                field.report_id,
                field.bit_offset,
                field.bit_size,
                field.usage_page,
                field.usage,
                field.logical_min,
                field.logical_max
            );
        }
        return Ok(());
    }

    if args.battery {
        let info = controller::find_nimbus()?
            .ok_or_else(|| anyhow!("controller Nimbus non trovato: verifica il pairing Bluetooth"))?;
        println!("Trovato: {} ({})", info.product, info.path.display());
        let raw = controller::RawHid::open(&info.path)?;
        println!("report input numerati: {}", raw.layout.numbered);
        raw.dump_feature_reports()?;
        return Ok(());
    }

    if args.daemon {
        daemonize()?;
    }

    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(run(args))
}

fn daemonize() -> Result<()> {
    // Il pid file va in una directory dell'utente (XDG_RUNTIME_DIR o
    // ~/.cache): /tmp è condiviso e il percorso sarebbe prevedibile.
    let runtime_dir = std::env::var("XDG_RUNTIME_DIR")
        .or_else(|_| std::env::var("HOME").map(|home| format!("{home}/.cache")))
        .context("né XDG_RUNTIME_DIR né HOME impostati: impossibile creare il pid file")?;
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

    // 5) HID reader thread: reads hidraw and writes to uinput.
    let dump = args.dump;
    let handle = thread::Builder::new()
        .name("nimbus-hid".into())
        .spawn(move || hid_loop(raw, virt, dump))
        .context("impossibile avviare il thread HID")?;

    // 6) Wait for termination signals, or for the HID thread to end on its
    //    own: on a fatal error (e.g. the controller got disconnected) the
    //    thread exits with an error, so the process exits non-zero and a
    //    supervisor (systemd) can restart it and rediscover the device.
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let hid_thread = tokio::task::spawn_blocking(move || -> Result<(), String> {
        match handle.join() {
            Ok(Ok(())) => Ok(()),
            Ok(Err(e)) => Err(format!("il thread HID è terminato con errore: {e:#}")),
            Err(payload) => {
                // Il thread è morto per panic: il payload è il valore panickato.
                let detail = payload
                    .downcast_ref::<String>()
                    .map(String::as_str)
                    .or_else(|| payload.downcast_ref::<&str>().copied())
                    .unwrap_or("nessun dettaglio");
                Err(format!("il thread HID è terminato con panic: {detail}"))
            }
        }
    });
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {},
        _ = sigterm.recv() => {},
        res = hid_thread => {
            match res {
                Ok(Ok(())) => {}
                Ok(Err(msg)) => return Err(anyhow!("il thread HID è terminato con errore: {msg}")),
                Err(e) => return Err(anyhow!("impossibile attendere il thread HID: {e}")),
            }
        }
    }

    println!("Nimbus4Linux terminato");
    Ok(())
}

/// Blocking loop: hidraw -> decode -> uinput.
///
/// Returns `Err` on an unrecoverable read error (e.g. the controller got
/// disconnected): the process must then exit non-zero so that a supervisor
/// (systemd, `Restart=on-failure`) can restart it and rediscover the device.
fn hid_loop(
    mut raw: controller::RawHid,
    mut virt: virtual_device::VirtualController,
    dump: bool,
) -> Result<()> {
    let mut buf = [0u8; 1024];

    loop {
        match raw.read_report(&mut buf) {
            Ok(n) if n > 0 => {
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
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => {
                return Err(e).context(
                    "lettura hidraw fallita in modo irrecoverabile (controller disconnesso?)",
                );
            }
        }
    }
}
