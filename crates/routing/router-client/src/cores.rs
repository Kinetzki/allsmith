//! Which cores the router gets (A143).

#![allow(unsafe_code)]

use std::io;

use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetProcessAffinityMask};

/// Half of those that this program may use, each as a bit. None when they are more than a mask has room for.
pub fn for_router() -> io::Result<Option<usize>> {
    let (mut own, mut all) = (0, 0);
    // SAFETY: both pointers lead to numbers on the stack, and the handle always stands for this process.
    if unsafe { GetProcessAffinityMask(GetCurrentProcess(), &raw mut own, &raw mut all) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((own != 0).then(|| upper_half(own)))
}

/// Where cores differ, the faster ones usually come first. Those stay free for everything else.
pub fn upper_half(cores: usize) -> usize {
    let mut half = cores;
    while half.count_ones() > (cores.count_ones() / 2).max(1) {
        half &= half - 1;
    }
    half
}
