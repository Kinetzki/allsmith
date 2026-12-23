//! What to expect of the drive that a project is on.

use std::fs::File;

/// None of them keeps a record of changes that are half done, which is what makes a save survive a power loss.
const FRAGILE: [&str; 3] = ["FAT", "FAT32", "exFAT"];

/// Whether a power loss can damage files on the drive that `file` is on. A drive that does not tell is not reported.
pub fn is_fragile(file: &File) -> bool {
    match system::file_system(file) {
        Ok(name) => is_fragile_file_system(&name),
        Err(error) => {
            tracing::warn!(%error, "could not tell which file system the project is on");
            false
        }
    }
}

fn is_fragile_file_system(name: &str) -> bool {
    FRAGILE.iter().any(|fragile| fragile.eq_ignore_ascii_case(name))
}

#[cfg(windows)]
mod system {
    #![allow(unsafe_code)]

    use std::{fs::File, io, os::windows::io::AsRawHandle, ptr};

    use windows_sys::Win32::{Foundation::MAX_PATH, Storage::FileSystem::GetVolumeInformationByHandleW};

    /// The name that Windows shows for it, such as `NTFS`.
    pub fn file_system(file: &File) -> io::Result<String> {
        let mut name = [0; MAX_PATH as usize + 1];
        // SAFETY: the handle is open as long as `file` is borrowed, `name` is as long as stated, and Windows allows
        // null for everything that is not asked for.
        let succeeded = unsafe {
            GetVolumeInformationByHandleW(
                file.as_raw_handle(),
                ptr::null_mut(),
                0,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
                name.as_mut_ptr(),
                name.len() as u32,
            )
        };
        if succeeded == 0 {
            return Err(io::Error::last_os_error());
        }
        let length = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
        Ok(String::from_utf16_lossy(&name[..length]))
    }
}

#[cfg(not(windows))]
mod system {
    use std::{fs::File, io};

    pub fn file_system(_file: &File) -> io::Result<String> {
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_store_10_only_drives_without_a_record_of_changes_are_fragile() {
        for name in ["FAT", "FAT32", "exFAT", "EXFAT"] {
            assert!(is_fragile_file_system(name), "{name}");
        }
        for name in ["NTFS", "ReFS", "CSVFS", "", "FAT64"] {
            assert!(!is_fragile_file_system(name), "{name}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn t_store_10_a_file_system_goes_by_the_name_that_windows_shows() {
        let file = tempfile::tempfile().expect("creates");
        let folder = std::env::temp_dir();
        let drive = folder.components().next().expect("has a drive").as_os_str().to_string_lossy();
        let question = format!("[IO.DriveInfo]::new('{drive}').DriveFormat");
        let powershell = std::process::Command::new("powershell").args(["-NoProfile", "-Command", &question]).output();
        let shown = String::from_utf8(powershell.expect("runs").stdout).expect("text");
        assert_eq!(system::file_system(&file).expect("tells"), shown.trim());
    }

    /// Windows cannot say anything about this device.
    #[cfg(windows)]
    #[test]
    fn t_store_10_a_drive_that_does_not_tell_is_not_reported() {
        let device = File::open("NUL").expect("opens");
        system::file_system(&device).expect_err("no drive");
        assert!(!is_fragile(&device));
    }
}
