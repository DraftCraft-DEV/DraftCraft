//! SerenityOS: `getentropy(2)` from LibC.
//!
//! SerenityOS has no `getrandom(2)`; it ships `getentropy` (`Userland/Libraries/LibC/sys/random.cpp`)
//! with the POSIX limit of 256 bytes per call, so longer requests are chunked. Declared here with
//! `extern "C"` rather than through `libc::getentropy`: the port resolves `libc` to the 0.2-API
//! serenity fork (ports/serenity/RUST-STD.md), and not every release of it declares this symbol.
use crate::Error;
use core::ffi::c_void;
use core::mem::MaybeUninit;

pub use crate::util::{inner_u32, inner_u64};

const GETENTROPY_MAX: usize = 256;

unsafe extern "C" {
    fn getentropy(buf: *mut c_void, len: usize) -> i32;
}

#[inline]
pub fn fill_inner(dest: &mut [MaybeUninit<u8>]) -> Result<(), Error> {
    for chunk in dest.chunks_mut(GETENTROPY_MAX) {
        // SAFETY: `chunk` is valid for writes of `chunk.len()` bytes and `getentropy` writes
        // exactly that many on success.
        let ret = unsafe { getentropy(chunk.as_mut_ptr().cast::<c_void>(), chunk.len()) };
        if ret != 0 {
            return Err(Error::UNEXPECTED);
        }
    }
    Ok(())
}
