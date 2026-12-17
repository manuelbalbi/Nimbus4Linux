//! Virtual uinput gamepad named "Nimbus4Linux".
//!
//! Every mapped event coming from the physical controller is written to a
//! virtual input device: SDL, Steam and any other application then see a
//! normal gamepad called "Nimbus4Linux" instead of the hidden Nimbus.

use anyhow::{Context, Result};
use evdev::{
    uinput::{VirtualDevice, VirtualDeviceBuilder}, AbsInfo, AbsoluteAxisType, AttributeSet,
    EventType, InputEvent, Key, Synchronization, UinputAbsSetup,
};
use std::collections::HashMap;

use crate::controller::{MappedCode, MappedEvent};

fn abs_setup(code: AbsoluteAxisType, min: i32, max: i32) -> UinputAbsSetup {
    UinputAbsSetup::new(code, AbsInfo::new(0, min, max, 0, 0, 0))
}

pub struct VirtualController {
    device: VirtualDevice,
    /// Last emitted value for (event type, code) to avoid event floods.
    last: HashMap<(u16, u16), i32>,
}

impl VirtualController {
    pub fn create(name: &str) -> Result<Self> {
        let keys = AttributeSet::<Key>::from_iter([
            Key::BTN_SOUTH,
            Key::BTN_EAST,
            Key::BTN_NORTH,
            Key::BTN_WEST,
            Key::BTN_TL,
            Key::BTN_TR,
            Key::BTN_TL2,
            Key::BTN_TR2,
            Key::BTN_SELECT,
            Key::BTN_START,
            Key::BTN_MODE,
            Key::BTN_THUMBL,
            Key::BTN_THUMBR,
        ]);

        let axes = [
            abs_setup(AbsoluteAxisType::ABS_X, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_Y, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_Z, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_RX, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_RY, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_RZ, -32768, 32767),
            abs_setup(AbsoluteAxisType::ABS_HAT0X, -1, 1),
            abs_setup(AbsoluteAxisType::ABS_HAT0Y, -1, 1),
        ];

        let mut builder = VirtualDeviceBuilder::new()?.name(name);
        builder = builder.with_keys(&keys)?;
        for axis in &axes {
            builder = builder.with_absolute_axis(axis)?;
        }

        let device = builder
            .build()
            .context("creazione del device uinput fallita (controlla /dev/uinput e il gruppo input)")?;

        Ok(Self {
            device,
            last: HashMap::new(),
        })
    }

    /// Emit the changed events followed by a SYN_REPORT.
    pub fn apply(&mut self, events: &[MappedEvent]) -> Result<()> {
        let mut out: Vec<InputEvent> = Vec::with_capacity(events.len() + 1);

        for event in events {
            let (event_type, code, value) = match event.code {
                MappedCode::Key(code) => (EventType::KEY, code, event.value),
                MappedCode::Abs(code) => (EventType::ABSOLUTE, code, event.value),
            };

            let key = (event_type.0, code);
            if self.last.get(&key) == Some(&value) {
                continue;
            }
            self.last.insert(key, value);
            out.push(InputEvent::new(event_type, code, value));
        }

        if !out.is_empty() {
            out.push(InputEvent::new(
                EventType::SYNCHRONIZATION,
                Synchronization::SYN_REPORT.0,
                0,
            ));
            self.device.emit(&out).context("scrittura eventi su uinput fallita")?;
        }

        Ok(())
    }
}
