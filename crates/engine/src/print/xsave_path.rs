use std::collections::HashSet;
use std::ffi::OsStr;
use std::fs;
use std::path::Path;

pub(super) fn same_destination(first: &Path, second: &Path) -> bool {
    same_destination_with(first, second, case_insensitive)
}

fn same_destination_with(
    first: &Path,
    second: &Path,
    case_insensitive: impl FnOnce(&Path) -> bool,
) -> bool {
    if first == second {
        return true;
    }
    let (Some(a), Some(b)) = (
        first.file_name().and_then(OsStr::to_str),
        second.file_name().and_then(OsStr::to_str),
    ) else {
        return false;
    };
    a.eq_ignore_ascii_case(b)
        && first
            .parent()
            .zip(second.parent())
            .is_some_and(|(a, b)| same_directory(a, b) && case_insensitive(a))
}

fn same_directory(first: &Path, second: &Path) -> bool {
    if first == second {
        return true;
    }
    // On Unix a canonical path may retain the casing used to reach a directory.
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(a), Ok(b)) = (first.metadata(), second.metadata()) {
            return (a.dev(), a.ino()) == (b.dev(), b.ino());
        }
    }
    false
}

fn case_insensitive(folder: &Path) -> bool {
    if let Some(insensitive) = native_case_insensitive(folder) {
        return insensitive;
    }
    // Some filesystems expose no case setting. An existing name can demonstrate case
    // folding if the other spelling resolves and is absent from the directory listing.
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    let Ok(names) = entries
        .map(|entry| entry.map(|entry| entry.file_name()))
        .collect::<std::io::Result<HashSet<_>>>()
    else {
        return false;
    };
    names.iter().any(|name| {
        let lower = name.to_ascii_lowercase();
        let alternate = if lower == *name {
            name.to_ascii_uppercase()
        } else {
            lower
        };
        !names.contains(&alternate) && folder.join(alternate).symlink_metadata().is_ok()
    })
}

#[cfg(target_os = "linux")]
fn native_case_insensitive(folder: &Path) -> Option<bool> {
    use std::ffi::{c_int, c_long};
    use std::os::fd::AsRawFd;

    #[cfg(target_env = "musl")]
    type Request = c_int;
    #[cfg(not(target_env = "musl"))]
    type Request = std::ffi::c_ulong;
    unsafe extern "C" {
        fn ioctl(fd: c_int, request: Request, ...) -> c_int;
    }

    // FS_IOC_GETFLAGS is _IOR('f', 1, long) in the Linux UAPI.
    const READ_SHIFT: u32 = if cfg!(any(
        target_arch = "mips",
        target_arch = "mips64",
        target_arch = "powerpc",
        target_arch = "powerpc64",
        target_arch = "sparc",
        target_arch = "sparc64",
    )) {
        29
    } else {
        30
    };
    const GET_FLAGS: Request =
        ((2u32 << READ_SHIFT) | ((size_of::<c_long>() as u32) << 16) | (b'f' as u32) << 8 | 1)
            as Request;
    const CASEFOLD: c_int = 0x4000_0000;

    let directory = fs::File::open(folder).ok()?;
    let mut flags: c_int = 0;
    // SAFETY: GET_FLAGS reads inode flags into an int and the fd is open throughout.
    let result = unsafe { ioctl(directory.as_raw_fd(), GET_FLAGS, &mut flags as *mut c_int) };
    (result == 0 && flags & CASEFOLD != 0).then_some(true)
}

#[cfg(target_os = "macos")]
fn native_case_insensitive(folder: &Path) -> Option<bool> {
    use std::ffi::{c_int, c_long};
    use std::os::fd::AsRawFd;

    unsafe extern "C" {
        fn fpathconf(fd: c_int, name: c_int) -> c_long;
    }
    const PC_CASE_SENSITIVE: c_int = 11;
    let directory = fs::File::open(folder).ok()?;
    // SAFETY: fpathconf looks up a setting by number on a live directory fd.
    match unsafe { fpathconf(directory.as_raw_fd(), PC_CASE_SENSITIVE) } {
        0 => Some(true),
        1 => Some(false),
        _ => None,
    }
}

#[cfg(windows)]
fn native_case_insensitive(folder: &Path) -> Option<bool> {
    use std::os::windows::{
        fs::OpenOptionsExt,
        io::{AsRawHandle, RawHandle},
    };
    use std::ptr::null_mut;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            file: RawHandle,
            class: i32,
            info: *mut u32,
            size: u32,
        ) -> i32;
        fn GetVolumeInformationByHandleW(
            file: RawHandle,
            volume_name: *mut u16,
            volume_name_len: u32,
            serial: *mut u32,
            max_component_len: *mut u32,
            flags: *mut u32,
            fs_name: *mut u16,
            fs_name_len: u32,
        ) -> i32;
    }
    const READ_ATTRIBUTES: u32 = 0x0080;
    const BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const CASE_SENSITIVE_INFO: i32 = 23;
    const CASE_SENSITIVE_DIR: u32 = 1;
    const CASE_SENSITIVE_SEARCH: u32 = 1;

    let directory = fs::OpenOptions::new()
        .access_mode(READ_ATTRIBUTES)
        .custom_flags(BACKUP_SEMANTICS)
        .open(folder)
        .ok()?;
    let handle = directory.as_raw_handle();
    let mut flags = 0;
    // SAFETY: the live directory handle is opened for metadata and the info is a DWORD.
    let result = unsafe {
        GetFileInformationByHandleEx(
            handle,
            CASE_SENSITIVE_INFO,
            &mut flags,
            size_of::<u32>() as u32,
        )
    };
    if result != 0 {
        return Some(flags & CASE_SENSITIVE_DIR == 0);
    }
    // SAFETY: the handle is still live. The volume call accepts nulls for unused outputs.
    let result = unsafe {
        GetVolumeInformationByHandleW(
            handle,
            null_mut(),
            0,
            null_mut(),
            null_mut(),
            &mut flags,
            null_mut(),
            0,
        )
    };
    (result != 0 && flags & CASE_SENSITIVE_SEARCH == 0).then_some(true)
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
fn native_case_insensitive(_folder: &Path) -> Option<bool> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_variants_share_a_destination_only_in_insensitive_directories() {
        let folder = Path::new("xsave-test-directory");
        let first = folder.join("Report.sav");
        let second = folder.join("report.sav");
        assert!(same_destination_with(&first, &second, |p| p == folder));
        assert!(!same_destination_with(&first, &second, |_| false));
        assert!(same_destination_with(&first, &first, |_| false));
        assert!(!same_destination_with(
            &first,
            &folder.join("summary.sav"),
            |_| true
        ));
    }
}
