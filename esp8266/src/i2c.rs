//! the i2c bus, as master.

use core::sync::atomic::{AtomicBool, Ordering};

use crate::sys;

/// the one bus has an owner. a load and a store, not a swap: the chip has
/// no atomic swap, and all of this runs on the one loop.
static TAKEN: AtomicBool = AtomicBool::new(false);

/// the part did not answer, or answered short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Nack;

/// the bus, owned: one at a time.
pub struct I2c(());

impl I2c {
    /// the bus on `sda` and `scl` at `hz`. `None` while another `I2c`
    /// holds it.
    #[must_use]
    pub fn new(sda: u8, scl: u8, hz: u32) -> Option<Self> {
        if TAKEN.load(Ordering::Relaxed) {
            return None;
        }
        // SAFETY: no pointers.
        unsafe { sys::esp8266_i2c_begin(sda, scl, hz) };
        TAKEN.store(true, Ordering::Relaxed);
        Some(Self(()))
    }

    /// # Errors
    ///
    /// when the part does not answer.
    pub fn write(&mut self, address: u8, data: &[u8]) -> Result<(), Nack> {
        // SAFETY: the pointer and length come from one live slice.
        unsafe { sys::esp8266_i2c_write(address, data.as_ptr(), data.len()) }
            .then_some(())
            .ok_or(Nack)
    }

    /// writes `write`, then fills `read` after a repeated start.
    ///
    /// # Errors
    ///
    /// when the part does not answer or sends less.
    pub fn write_read(&mut self, address: u8, write: &[u8], read: &mut [u8]) -> Result<(), Nack> {
        // SAFETY: both pointers and lengths come from live slices.
        unsafe {
            sys::esp8266_i2c_write_read(
                address,
                write.as_ptr(),
                write.len(),
                read.as_mut_ptr(),
                read.len(),
            )
        }
        .then_some(())
        .ok_or(Nack)
    }

    /// frees a bus a part still holds after a transfer failed, and begins
    /// it again.
    pub fn recover(&mut self) {
        // SAFETY: no pointers.
        unsafe { sys::esp8266_i2c_recover() };
    }
}

impl Drop for I2c {
    fn drop(&mut self) {
        TAKEN.store(false, Ordering::Relaxed);
    }
}
