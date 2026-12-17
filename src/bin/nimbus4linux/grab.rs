//! Hide the physical controller from other applications.
//!
//! SDL, Steam and every other evdev consumer read /dev/input/eventX. Taking an
//! exclusive grab (EVIOCGRAB) on those nodes means only this process receives
//! their events, so the physical Nimbus becomes invisible to them while the
//! virtual "Nimbus4Linux" device keeps working.

use anyhow::{Context, Result};
use std::fs::{File, OpenOptions};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};

nix::ioctl_write_ptr!(eviocgrab, b'E', 0x90, libc::c_int);

/// Keeps the grab alive: the grab is released when the files are closed.
pub struct Grab {
    _files: Vec<File>,
}

impl Grab {
    pub fn device_count(&self) -> usize {
        self._files.len()
    }
}

/// Find every /dev/input/eventX belonging to the given hidraw node through sysfs.
pub fn find_event_devices(hidraw: &Path) -> Vec<PathBuf> {
    let Some(name) = hidraw.file_name() else {
        return Vec::new();
    };

    let input_dir = Path::new("/sys/class/hidraw")
        .join(name)
        .join("device/input");

    let mut events = Vec::new();
    let Ok(entries) = std::fs::read_dir(&input_dir) else {
        return events;
    };
    for entry in entries.flatten() {
        let input_path = entry.path();
        if !input_path
            .file_name()
            .and_then(|n| n.to_str())
            .map(|n| n.starts_with("input"))
            .unwrap_or(false)
        {
            continue;
        }
        if let Ok(children) = std::fs::read_dir(&input_path) {
            for child in children.flatten() {
                let child_path = child.path();
                if let Some(node) = child_path.file_name().and_then(|n| n.to_str()) {
                    if node.starts_with("event") {
                        events.push(PathBuf::from("/dev/input").join(node));
                    }
                }
            }
        }
    }
    events
}

/// Grab exclusively all the event nodes of the controller.
pub fn grab_all(hidraw: &Path) -> Result<Grab> {
    let events = find_event_devices(hidraw);
    let mut files = Vec::new();

    for event in &events {
        let file = OpenOptions::new()
            .read(true)
            .open(event)
            .with_context(|| format!("impossibile aprire {}", event.display()))?;
        let grab: libc::c_int = 1;
        unsafe {
            eviocgrab(file.as_raw_fd(), &grab)
                .with_context(|| format!("EVIOCGRAB fallita su {}", event.display()))?;
        }
        files.push(file);
    }

    Ok(Grab { _files: files })
}
