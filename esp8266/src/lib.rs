//! the Arduino esp8266 core from Rust. the radio and the SDK stay in C
//! (`esp8266-sys`); this crate is the safe side of it. an app is a
//! type with `setup` and `tick`, handed to [`app!`].
//!
//! everything runs on the one Arduino loop: nothing here is called from
//! an interrupt, and nothing may be.

#![no_std]

use core::cell::RefCell;

use esp8266_sys as sys;

pub mod flash;
pub mod i2c;
pub mod pin;
pub mod rtc;
pub mod serial;
pub mod time;
pub mod udp;
pub mod update;
pub mod wifi;

/// a firmware: made once at boot, then run round after round.
pub trait App {
    fn setup() -> Self;
    fn tick(&mut self);
}

/// holds the app between rounds. public for [`app!`] only.
#[doc(hidden)]
pub struct Slot<A>(RefCell<Option<A>>);

// SAFETY: a slot is only made by `Slot::new`, whose caller promises it is
// only ever reached from one thread with no interrupt touching it: the
// Arduino core's setup and loop.
unsafe impl<A> Sync for Slot<A> {}

impl<A: App> Slot<A> {
    /// # Safety
    ///
    /// the slot must only be reached from one thread, and never from an
    /// interrupt: as [`app!`] does, from the Arduino core's `setup` and
    /// `loop`.
    #[must_use]
    pub const unsafe fn new() -> Self {
        Self(RefCell::new(None))
    }

    pub fn setup(&self) {
        *self.0.borrow_mut() = Some(A::setup());
    }

    pub fn tick(&self) {
        if let Some(app) = self.0.borrow_mut().as_mut() {
            app.tick();
        }
    }
}

/// makes `$app` the firmware: the Arduino core's `setup` and `loop`.
#[macro_export]
macro_rules! app {
    ($app:ty) => {
        // SAFETY: the Arduino core runs setup and loop on one thread, and
        // nothing reaches the slot from an interrupt.
        static APP: $crate::Slot<$app> = unsafe { $crate::Slot::new() };

        #[unsafe(no_mangle)]
        pub extern "C" fn setup() {
            APP.setup();
        }

        #[unsafe(no_mangle)]
        pub extern "C" fn r#loop() {
            APP.tick();
        }
    };
}

// only on the chip, so host tests keep std's
#[cfg(target_arch = "xtensa")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    use core::fmt::Write;
    let _ = writeln!(serial::Serial, "panic: {info}");
    time::delay(100);
    time::restart()
}
