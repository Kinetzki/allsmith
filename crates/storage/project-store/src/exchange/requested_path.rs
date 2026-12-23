//! Reads a requested path as text, before anything touches the disk.

use std::path::{Component, Path, PathBuf, Prefix};

use super::file_name;

/// Where `path` points when it starts at `root`, or `None` when it climbs out of `root`, is a special form,
/// or has a name that is not a plain file name.
///
/// An absolute path only passes a first check here: whether it lies in the project depends on the disk.
pub fn resolve_confined(root: &Path, path: &Path) -> Option<PathBuf> {
    let mut resolved = if path.is_absolute() {
        if !is_on_known_volume(root, path) {
            return None;
        }
        path.ancestors().last()?.to_owned()
    } else {
        root.to_owned()
    };
    let mut names = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(name) => {
                file_name::check(&name.to_string_lossy()).ok()?;
                names.push(name);
            }
            Component::CurDir => {}
            Component::ParentDir => {
                names.pop()?;
            }
            // Without the other one, these depend on the current folder of a drive.
            Component::Prefix(_) | Component::RootDir if !path.is_absolute() => return None,
            Component::Prefix(_) | Component::RootDir => {}
        }
    }
    resolved.extend(names);
    Some(resolved)
}

/// Checks a path that may point anywhere.
pub fn check_unconfined(path: &Path) -> Result<(), &'static str> {
    for component in path.components() {
        match component {
            Component::Normal(name) => file_name::check(&name.to_string_lossy())?,
            Component::Prefix(prefix) if matches!(prefix.kind(), Prefix::Verbatim(_) | Prefix::DeviceNS(_)) => {
                return Err("it names a device");
            }
            Component::Prefix(_) if !path.is_absolute() => return Err("it depends on the current folder of a drive"),
            _ => {}
        }
    }
    if path.file_name().is_none() { Err("it names no file") } else { Ok(()) }
}

/// Only looking at `\\server\share` already sends the user's credentials to that server.
fn is_on_known_volume(root: &Path, path: &Path) -> bool {
    match prefix_of(path) {
        None | Some(Prefix::Disk(_)) => true,
        Some(Prefix::UNC(server, share)) => match prefix_of(root) {
            Some(Prefix::UNC(own_server, own_share) | Prefix::VerbatimUNC(own_server, own_share)) => {
                server.eq_ignore_ascii_case(own_server) && share.eq_ignore_ascii_case(own_share)
            }
            _ => false,
        },
        Some(_) => false,
    }
}

/// The same for the target of a link, which may name a local drive in forms that nobody may ask for.
pub fn leads_to_known_volume(root: &Path, target: &Path) -> bool {
    match prefix_of(target) {
        Some(Prefix::VerbatimDisk(_)) => true,
        // A drive that is mounted in a folder.
        Some(Prefix::Verbatim(name)) => name.to_string_lossy().starts_with("Volume{"),
        _ => is_on_known_volume(root, target),
    }
}

fn prefix_of(path: &Path) -> Option<Prefix<'_>> {
    match path.components().next() {
        Some(Component::Prefix(prefix)) => Some(prefix.kind()),
        _ => None,
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    const ROOT: &str = r"\\?\C:\work\bracket";

    fn confined(path: &str) -> Option<PathBuf> {
        resolve_confined(Path::new(ROOT), Path::new(path))
    }

    #[test]
    fn paths_that_stay_inside_are_resolved() {
        let cases = [
            ("out.step", r"\\?\C:\work\bracket\out.step"),
            ("./a/./out.step", r"\\?\C:\work\bracket\a\out.step"),
            (r"a\..\b/out.step", r"\\?\C:\work\bracket\b\out.step"),
            (r"C:\work\bracket\out.step", r"C:\work\bracket\out.step"),
            (r"C:\work\other\..\bracket\out.step", r"C:\work\bracket\out.step"),
        ];
        for (path, expected) in cases {
            assert_eq!(confined(path).as_deref(), Some(Path::new(expected)), "{path}");
        }
    }

    #[test]
    fn t_store_06_escapes_and_special_forms_are_refused_as_text() {
        let paths = [
            "..",
            "../out.step",
            r"a\..\..\out.step",
            r"..\bracket\out.step",
            r"C:\..\out.step",
            r"\out.step",
            "/out.step",
            "C:out.step",
            r"\\server\share\out.step",
            r"\\localhost\C$\work\bracket\out.step",
            r"\\?\C:\work\bracket\out.step",
            r"\\?\UNC\server\share\out.step",
            r"\\?\GLOBALROOT\Device\HarddiskVolume1\out.step",
            r"\\.\C:\work\bracket\out.step",
            r"\\.\pipe\allsmith",
            r"\\.\NUL",
            "a./out.step",
            "NUL",
            r"a\com1.step",
            "out.step:x",
        ];
        for path in paths {
            assert_eq!(confined(path), None, "{path}");
        }
    }

    #[test]
    fn a_project_on_a_share_may_name_only_that_share() {
        let root = Path::new(r"\\?\UNC\server\share\bracket");
        let same = r"\\SERVER\Share\bracket\out.step";
        assert_eq!(resolve_confined(root, Path::new(same)), Some(PathBuf::from(same)));
        for other in [r"\\server\other\bracket\out.step", r"\\evil\share\bracket\out.step"] {
            assert_eq!(resolve_confined(root, Path::new(other)), None, "{other}");
        }
    }

    #[test]
    fn t_store_06_a_link_to_another_computer_is_not_followed() {
        let share = r"\\?\UNC\server\share\bracket";
        let local = [
            r"C:\out",
            r"D:\",
            r"..\out",
            r"\out",
            r"\\?\C:\out.",
            r"\\?\Volume{b75e2c83-0000-0000-0000-602f00000000}\",
        ];
        for target in local {
            assert!(leads_to_known_volume(Path::new(ROOT), Path::new(target)), "{target}");
            assert!(leads_to_known_volume(Path::new(share), Path::new(target)), "{target}");
        }
        let remote = [
            r"\\evil\share\out",
            "//evil/share/out",
            r"\\localhost\C$\out",
            r"\\?\UNC\evil\share\out",
            r"\\?\GLOBALROOT\Device\Mup\evil\share\out",
            r"\\.\pipe\evil",
        ];
        for target in remote {
            assert!(!leads_to_known_volume(Path::new(ROOT), Path::new(target)), "{target}");
            assert!(!leads_to_known_volume(Path::new(share), Path::new(target)), "{target}");
        }
        assert!(leads_to_known_volume(Path::new(share), Path::new(r"\\SERVER\share\out")));
        assert!(!leads_to_known_volume(Path::new(ROOT), Path::new(r"\\server\share\out")));
    }

    #[test]
    fn unconfined_paths_need_plain_names_only() {
        for path in [r"D:\exports\a.step", r"..\a.step", r"\\server\share\a.step", r"\\?\C:\exports\a.step", "a.step"] {
            assert_eq!(check_unconfined(Path::new(path)), Ok(()), "{path}");
        }
        for path in ["", r"C:\", "..", r"C:\a\NUL.step", r"C:\a.step:x", r"\\.\pipe\x", r"C:a.step", r"C:\a.step."] {
            assert!(check_unconfined(Path::new(path)).is_err(), "{path}");
        }
    }
}
