//! one udp socket. the runtime has one; binding again moves it to another
//! port. what it sends is marked as voice, the wifi class that goes first.

use core::net::{Ipv4Addr, SocketAddrV4};

use core::sync::atomic::{AtomicBool, Ordering};

use crate::sys;

/// the one socket has an owner. a load and a store, not a swap: the chip
/// has no atomic swap, and all of this runs on the one loop.
static TAKEN: AtomicBool = AtomicBool::new(false);

/// the runtime's one socket, owned: one at a time.
pub struct Udp(());

impl Udp {
    /// listens on `port`. `None` when the stack refuses, or while another
    /// `Udp` holds the socket.
    #[must_use]
    pub fn bind(port: u16) -> Option<Self> {
        if TAKEN.load(Ordering::Relaxed) {
            return None;
        }
        // SAFETY: no pointers.
        let bound = unsafe { sys::esp8266_udp_begin(port) };
        bound.then(|| {
            TAKEN.store(true, Ordering::Relaxed);
            Self(())
        })
    }

    /// sends one datagram. gives false when it could not go out.
    pub fn send(&mut self, to: SocketAddrV4, data: &[u8]) -> bool {
        let ip = to.ip().octets();
        // SAFETY: both pointers and the length come from live arrays.
        unsafe { sys::esp8266_udp_send(ip.as_ptr(), to.port(), data.as_ptr(), data.len()) }
    }

    /// the next datagram into `buf`, with its length and sender.
    pub fn receive(&mut self, buf: &mut [u8]) -> Option<(usize, SocketAddrV4)> {
        let (mut ip, mut port) = ([0; 4], 0);
        // SAFETY: all pointers come from live locals and `buf`.
        let n = unsafe {
            sys::esp8266_udp_receive(buf.as_mut_ptr(), buf.len(), ip.as_mut_ptr(), &raw mut port)
        };
        let n = usize::try_from(n).ok()?;
        Some((
            n.min(buf.len()),
            SocketAddrV4::new(Ipv4Addr::from(ip), port),
        ))
    }
}

impl Drop for Udp {
    fn drop(&mut self) {
        TAKEN.store(false, Ordering::Relaxed);
    }
}
