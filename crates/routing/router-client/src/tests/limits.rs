//! A143: low priority, at most half of the cores.

#![allow(unsafe_code)]

use std::{
    os::windows::io::AsRawHandle,
    process::{Command, Stdio},
};

use allsmith_helper_process::{Limits, Process};
use windows_sys::Win32::System::Threading::{BELOW_NORMAL_PRIORITY_CLASS, GetPriorityClass, GetProcessAffinityMask};

use crate::cores;

#[test]
fn a143_the_router_gets_the_upper_half_of_the_cores() {
    for (cores, expected) in [
        (0b1111_1111, 0b1111_0000),
        (0b1111, 0b1100),
        (0b111, 0b100),
        (0b11, 0b10),
        (0b1, 0b1),
        (0b1010_1010, 0b1010_0000),
        (usize::MAX, usize::MAX << (usize::BITS / 2)),
    ] {
        assert_eq!(cores::upper_half(cores), expected, "{cores:b}");
    }
}

#[test]
fn a143_the_router_runs_at_low_priority_on_its_cores_alone() {
    let cores = cores::for_router().unwrap().unwrap();
    let ping = format!("{}\\System32\\ping.exe", std::env::var("SystemRoot").unwrap());
    let mut command = Command::new(ping);
    let limits = Limits { cores: Some(cores), ..Default::default() };
    let process = Process::start(command.args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()), limits).unwrap();
    let handle = process.child().as_raw_handle();
    let (mut own, mut all) = (0, 0);
    // SAFETY: the process and its handle last until the end of this test, and both pointers lead to numbers here.
    let (priority, has_mask) =
        unsafe { (GetPriorityClass(handle), GetProcessAffinityMask(handle, &raw mut own, &raw mut all)) };
    assert_ne!(has_mask, 0);
    assert_eq!((priority, own), (BELOW_NORMAL_PRIORITY_CLASS, cores));
    assert!(own.count_ones() <= (all.count_ones() / 2).max(1));
}
