use std::{
    fs::{self, File},
    io::{self, Write},
    path::Path,
};

use crate::disk::{Disk, RealDisk};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Existing {
    Keep,
    Replace,
}

/// The target appears complete or not at all. Fails with `AlreadyExists` when it must keep an existing entry,
/// even one that appears while this runs.
///
/// The folder of `target` has to be free of links. `scratch` is a folder on the same volume.
pub fn write_whole(target: &Path, scratch: &Path, bytes: &[u8], existing: Existing) -> io::Result<()> {
    if existing == Existing::Keep && fs::symlink_metadata(target).is_ok() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    let mut file =
        tempfile::Builder::new().prefix(".allsmith-").suffix(".tmp").make_in(scratch, |path| File::create_new(path))?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    let finished = file.into_temp_path();
    refuse_new_links(target)?;
    match existing {
        Existing::Keep => finished.persist_noclobber(target).map_err(|failure| failure.error),
        // `persist` cannot replace a file that another program is reading.
        Existing::Replace => RealDisk.rename(&finished, target),
    }
}

/// Writing a large file takes a while, in which someone may put a link in the place of its folder.
pub(super) fn refuse_new_links(target: &Path) -> io::Result<()> {
    let folder = target.parent().ok_or(io::ErrorKind::InvalidFilename)?;
    if fs::canonicalize(folder)?.as_os_str().eq_ignore_ascii_case(folder) {
        Ok(())
    } else {
        Err(io::Error::other("a link took the place of its folder"))
    }
}

#[cfg(all(test, windows))]
mod tests {
    use std::process::Command;

    use super::*;
    use crate::folder::without_verbatim;

    #[test]
    fn t_store_06_a_link_that_took_the_place_of_the_folder_is_not_followed() {
        let outer = tempfile::tempdir().expect("temp folder");
        let root = fs::canonicalize(outer.path()).expect("exists");
        let [folder, elsewhere, scratch] = ["exports", "elsewhere", "scratch"].map(|name| root.join(name));
        fs::create_dir(&elsewhere).expect("creates");
        fs::create_dir(&scratch).expect("creates");
        let link = Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([&folder, &elsewhere].map(|path| without_verbatim(path)))
            .output()
            .expect("cmd runs");
        assert!(link.status.success(), "{link:?}");

        for existing in [Existing::Keep, Existing::Replace] {
            write_whole(&folder.join("a.step"), &scratch, b"x", existing).expect_err("leads elsewhere");
        }
        for empty in [&elsewhere, &scratch] {
            assert_eq!(fs::read_dir(empty).expect("lists").count(), 0, "{empty:?}");
        }
        for existing in [Existing::Keep, Existing::Replace] {
            write_whole(&elsewhere.join("a.step"), &scratch, b"x", existing).expect("a plain folder");
        }
    }
}
