use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn same_destination(
    first: &Path,
    second: &Path,
    staging_outputs: Option<&[PathBuf]>,
) -> bool {
    if first == second {
        return true;
    }
    let (Some(a), Some(b)) = (first.file_name(), second.file_name()) else {
        return false;
    };
    let Some((folder, other_folder)) = first.parent().zip(second.parent()) else {
        return false;
    };
    if !same_directory(folder, other_folder) {
        return false;
    }
    a == b
        || staging_outputs
            .filter(|_| safe_component(a) && safe_component(b))
            .and_then(|outputs| probe_names(folder, a, b, outputs))
            .unwrap_or_else(|| {
                safe_lookup_component(a)
                    && safe_lookup_component(b)
                    && read_only_alias(folder, a, b)
            })
}

#[cfg(unix)]
fn same_directory(first: &Path, second: &Path) -> bool {
    use std::os::unix::fs::MetadataExt;
    first == second
        || first
            .metadata()
            .ok()
            .zip(second.metadata().ok())
            .is_some_and(|(first, second)| {
                first.is_dir()
                    && second.is_dir()
                    && (first.dev(), first.ino()) == (second.dev(), second.ino())
            })
}

#[cfg(not(unix))]
fn same_directory(first: &Path, second: &Path) -> bool {
    first == second || identity(first).is_some_and(|id| identity(second) == Some(id))
}

fn probe_names(folder: &Path, a: &OsStr, b: &OsStr, outputs: &[PathBuf]) -> Option<bool> {
    identity(folder)?;
    let stage = create_stage(folder, outputs).ok()?;
    if !stage.is_private() || !stage.has_same_case_setting(folder) {
        return None;
    }
    stage.compare(a, b)
}

fn safe_component(name: &OsStr) -> bool {
    safe_lookup_component(name)
        && (!cfg!(windows) || !matches!(name.as_encoded_bytes().last(), Some(b' ' | b'.')))
}

fn safe_lookup_component(name: &OsStr) -> bool {
    Path::new(name).components().eq([Component::Normal(name)])
        && !name.as_encoded_bytes().contains(&0)
        && safe_platform_name(name)
}

#[cfg(windows)]
fn safe_platform_name(name: &OsStr) -> bool {
    let name = name.to_string_lossy();
    if name.contains([':', '/', '\\', '<', '>', '"', '|', '?', '*'])
        || name.chars().any(|c| c < ' ')
    {
        return false;
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end_matches(' ')
        .to_ascii_uppercase();
    !matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$"
    ) && !stem
        .strip_prefix("COM")
        .or_else(|| stem.strip_prefix("LPT"))
        .is_some_and(|suffix| {
            matches!(
                suffix,
                "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
}

#[cfg(not(windows))]
fn safe_platform_name(_name: &OsStr) -> bool {
    true
}

fn create_stage(folder: &Path, outputs: &[PathBuf]) -> io::Result<EmptyDirectory> {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    loop {
        // An 8.3 name made of digits avoids a second spelling through a short-name alias.
        let number = u64::from(std::process::id())
            .wrapping_add(NEXT.fetch_add(1, Ordering::Relaxed) as u64)
            % 100_000_000_000;
        let name = format!("{:08}.{:03}", number / 1_000, number % 1_000);
        if reserved_stage_name(&name, outputs) {
            continue;
        }
        let path = folder.join(name);
        match EmptyDirectory::create(path, create_private_dir) {
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            result => return result,
        }
    }
}

fn reserved_stage_name(name: &str, outputs: &[PathBuf]) -> bool {
    // Comparing the digits also covers spellings with ignored characters between them.
    let digits: Vec<_> = name.bytes().filter(u8::is_ascii_digit).collect();
    outputs.iter().any(|path| {
        path.components().any(|part| {
            let part_digits: Vec<_> = part
                .as_os_str()
                .as_encoded_bytes()
                .iter()
                .copied()
                .filter(u8::is_ascii_digit)
                .collect();
            part_digits.windows(digits.len()).any(|part| part == digits)
        })
    })
}

struct EmptyDirectory {
    path: PathBuf,
    id: Identity,
}

impl EmptyDirectory {
    fn create(path: PathBuf, create: impl FnOnce(&Path) -> io::Result<()>) -> io::Result<Self> {
        create(&path)?;
        let id = identity(&path)
            .ok_or_else(|| io::Error::other("could not identify XSAVE staging directory"))?;
        Ok(Self { path, id })
    }

    fn is_owned(&self) -> bool {
        identity(&self.path) == Some(self.id)
    }

    fn compare(&self, a: &OsStr, b: &OsStr) -> Option<bool> {
        if !safe_component(a) || !safe_component(b) || !self.is_owned() {
            return None;
        }
        self.compare_entries(a, b)
    }

    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn compare_entries(&self, a: &OsStr, b: &OsStr) -> Option<bool> {
        use std::os::unix::fs::MetadataExt;
        let directory = fs::File::open(&self.path).ok()?;
        let meta = directory.metadata().ok()?;
        if !meta.is_dir() || (meta.dev(), meta.ino()) != self.id {
            return None;
        }
        unix::compare(&directory, a, b)
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn compare_entries(&self, a: &OsStr, b: &OsStr) -> Option<bool> {
        #[cfg(windows)]
        let _prevent_rename = windows::lock_directory(&self.path, self.id)?;
        let first = Self::create(self.path.join(a), |path| fs::create_dir(path)).ok()?;
        if !self.is_owned() {
            return None;
        }
        match Self::create(self.path.join(b), |path| fs::create_dir(path)) {
            Ok(_second) => Some(false),
            // The first entry is the only one created in this private directory.
            Err(error) if error.kind() == ErrorKind::AlreadyExists && first.is_owned() => {
                Some(true)
            }
            Err(_) => None,
        }
    }

    fn is_private(&self) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::symlink_metadata(&self.path)
                .is_ok_and(|meta| meta.permissions().mode() & 0o077 == 0)
        }
        #[cfg(not(unix))]
        true
    }

    #[cfg(windows)]
    fn has_same_case_setting(&self, parent: &Path) -> bool {
        let (Ok(parent), Ok(child)) = (
            windows::open_directory(parent),
            windows::open_directory(&self.path),
        ) else {
            return false;
        };
        windows::directory_case(&parent) == windows::directory_case(&child)
    }

    #[cfg(not(windows))]
    fn has_same_case_setting(&self, _parent: &Path) -> bool {
        true
    }
}

impl Drop for EmptyDirectory {
    fn drop(&mut self) {
        if self.is_owned() {
            let _ = fs::remove_dir(&self.path);
        }
    }
}

#[cfg(unix)]
type Identity = (u64, u64);
#[cfg(unix)]
fn identity(path: &Path) -> Option<Identity> {
    use std::os::unix::fs::MetadataExt;
    let meta = fs::symlink_metadata(path).ok()?;
    meta.is_dir().then(|| (meta.dev(), meta.ino()))
}

#[cfg(windows)]
use windows::{Identity, create_private_dir, identity};

#[cfg(unix)]
fn create_private_dir(path: &Path) -> io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    fs::DirBuilder::new().mode(0o700).create(path)
}

#[cfg(not(any(unix, windows)))]
type Identity = ();
#[cfg(not(any(unix, windows)))]
fn identity(_path: &Path) -> Option<Identity> {
    None
}
#[cfg(not(any(unix, windows)))]
fn create_private_dir(_path: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

#[cfg(unix)]
fn read_only_alias(folder: &Path, a: &OsStr, b: &OsStr) -> bool {
    use std::os::unix::fs::{DirEntryExt, MetadataExt};
    let file_id = |path: &Path| {
        fs::symlink_metadata(path)
            .ok()
            .map(|meta| (meta.dev(), meta.ino()))
    };
    let (Some(first), Some(second)) = (file_id(&folder.join(a)), file_id(&folder.join(b))) else {
        return false;
    };
    if first != second {
        return false;
    }
    // A second directory entry for this inode could be a hard link with its own name.
    let Ok(entries) = fs::read_dir(folder) else {
        return false;
    };
    let mut found = false;
    for entry in entries {
        let Ok(entry) = entry else { return false };
        if entry.ino() == first.1 && file_id(&entry.path()) == Some(first) {
            if found {
                return false;
            }
            found = true;
        }
    }
    found
}

#[cfg(not(unix))]
fn read_only_alias(folder: &Path, a: &OsStr, b: &OsStr) -> bool {
    let first = fs::canonicalize(folder.join(a));
    let second = fs::canonicalize(folder.join(b));
    match (first, second) {
        (Ok(first), Ok(second)) => first == second,
        #[cfg(windows)]
        _ => windows::case_alias(folder, a, b),
        #[cfg(not(windows))]
        _ => false,
    }
}

#[cfg(any(windows, test))]
fn case_alias_from_settings(
    directory_sensitive: Option<bool>,
    volume_supports_sensitive_search: impl FnOnce() -> Option<bool>,
    ordinal_equal: impl FnOnce() -> bool,
) -> bool {
    // A volume that supports case-sensitive search leaves the directory's setting unknown.
    directory_sensitive.or_else(volume_supports_sensitive_search) == Some(false) && ordinal_equal()
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
mod unix {
    use std::ffi::{CString, OsStr, c_char, c_int};
    use std::fs::File;
    use std::io::{self, ErrorKind};
    use std::os::fd::{AsFd, AsRawFd, BorrowedFd};

    #[cfg(target_os = "linux")]
    type Mode = u32;
    #[cfg(target_os = "macos")]
    type Mode = u16;
    #[cfg(target_os = "linux")]
    const REMOVE_DIR: c_int = 0x200;
    #[cfg(target_os = "macos")]
    const REMOVE_DIR: c_int = 0x80;

    unsafe extern "C" {
        fn mkdirat(directory: c_int, name: *const c_char, mode: Mode) -> c_int;
        fn unlinkat(directory: c_int, name: *const c_char, flags: c_int) -> c_int;
    }

    struct Entry<'a> {
        directory: BorrowedFd<'a>,
        name: CString,
    }

    impl<'a> Entry<'a> {
        fn create(directory: BorrowedFd<'a>, name: &OsStr) -> io::Result<Self> {
            let name = CString::new(name.as_encoded_bytes())?;
            // SAFETY: the directory is held open and name is one NUL-terminated component.
            if unsafe { mkdirat(directory.as_raw_fd(), name.as_ptr(), 0o700) } == 0 {
                Ok(Self { directory, name })
            } else {
                Err(io::Error::last_os_error())
            }
        }
    }

    impl Drop for Entry<'_> {
        fn drop(&mut self) {
            // SAFETY: the descriptor is live and unlinkat removes only an empty directory.
            unsafe { unlinkat(self.directory.as_raw_fd(), self.name.as_ptr(), REMOVE_DIR) };
        }
    }

    pub(super) fn compare(directory: &File, a: &OsStr, b: &OsStr) -> Option<bool> {
        // Keep both entries relative to the owned directory even if its path moves.
        let _first = Entry::create(directory.as_fd(), a).ok()?;
        match Entry::create(directory.as_fd(), b) {
            Ok(_second) => Some(false),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => Some(true),
            Err(_) => None,
        }
    }
}

#[cfg(windows)]
mod windows {
    use std::ffi::{OsStr, c_char, c_void};
    use std::fs::{File, OpenOptions};
    use std::io::{self, ErrorKind};
    use std::os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::{AsRawHandle, RawHandle},
    };
    use std::path::Path;
    use std::ptr::null_mut;

    #[repr(C)]
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub(super) struct Identity {
        volume: u64,
        file: [u8; 16],
    }

    #[repr(C)]
    struct SecurityAttributes {
        length: u32,
        descriptor: *mut c_void,
        inherit_handle: i32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CompareStringOrdinal(
            first: *const u16,
            first_len: i32,
            second: *const u16,
            second_len: i32,
            ignore_case: i32,
        ) -> i32;
        fn CreateDirectoryW(path: *const u16, attributes: *const SecurityAttributes) -> i32;
        fn GetFileInformationByHandleEx(
            handle: RawHandle,
            class: i32,
            out: *mut c_void,
            size: u32,
        ) -> i32;
        fn GetVolumeInformationByHandleW(
            handle: RawHandle,
            name: *mut u16,
            name_len: u32,
            serial: *mut u32,
            component_len: *mut u32,
            flags: *mut u32,
            fs_name: *mut u16,
            fs_name_len: u32,
        ) -> i32;
        fn LocalFree(pointer: *mut c_void) -> *mut c_void;
    }

    #[link(name = "advapi32")]
    unsafe extern "system" {
        fn ConvertStringSecurityDescriptorToSecurityDescriptorA(
            text: *const c_char,
            revision: u32,
            descriptor: *mut *mut c_void,
            length: *mut u32,
        ) -> i32;
    }

    pub(super) fn open_directory(path: &Path) -> io::Result<File> {
        directory_options().open(path)
    }

    fn directory_options() -> OpenOptions {
        const READ_ATTRIBUTES: u32 = 0x80;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let mut options = OpenOptions::new();
        options
            .access_mode(READ_ATTRIBUTES)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT);
        options
    }

    pub(super) fn lock_directory(path: &Path, expected: Identity) -> Option<File> {
        const SHARE_READ_WRITE: u32 = 3;
        let directory = directory_options()
            .share_mode(SHARE_READ_WRITE)
            .open(path)
            .ok()?;
        (handle_identity(&directory) == Some(expected)).then_some(directory)
    }

    pub(super) fn identity(path: &Path) -> Option<Identity> {
        handle_identity(&open_directory(path).ok()?)
    }

    fn handle_identity(handle: &File) -> Option<Identity> {
        const FILE_ID_INFO: i32 = 18;
        const REPARSE_POINT: u32 = 0x400;
        let meta = handle.metadata().ok()?;
        if !meta.is_dir() || meta.file_attributes() & REPARSE_POINT != 0 {
            return None;
        }
        let mut id = Identity {
            volume: 0,
            file: [0; 16],
        };
        // SAFETY: the live directory handle and output buffer match FILE_ID_INFO.
        let result = unsafe {
            GetFileInformationByHandleEx(
                handle.as_raw_handle(),
                FILE_ID_INFO,
                (&mut id as *mut Identity).cast(),
                size_of::<Identity>() as u32,
            )
        };
        (result != 0).then_some(id)
    }

    pub(super) fn directory_case(handle: &File) -> Option<bool> {
        const FILE_CASE_SENSITIVE_INFO: i32 = 23;
        let mut flags = 0u32;
        // SAFETY: the live directory handle and output buffer match FILE_CASE_SENSITIVE_INFO.
        let result = unsafe {
            GetFileInformationByHandleEx(
                handle.as_raw_handle(),
                FILE_CASE_SENSITIVE_INFO,
                (&mut flags as *mut u32).cast(),
                size_of::<u32>() as u32,
            )
        };
        (result != 0).then_some(flags & 1 != 0)
    }

    fn volume_flags(directory: &File) -> Option<u32> {
        let mut flags = 0;
        // SAFETY: the handle is live and the volume flags are the only requested output.
        let result = unsafe {
            GetVolumeInformationByHandleW(
                directory.as_raw_handle(),
                null_mut(),
                0,
                null_mut(),
                null_mut(),
                &mut flags,
                null_mut(),
                0,
            )
        };
        (result != 0).then_some(flags)
    }

    pub(super) fn case_alias(folder: &Path, a: &OsStr, b: &OsStr) -> bool {
        const CASE_SENSITIVE_SEARCH: u32 = 1;
        let Ok(directory) = open_directory(folder) else {
            return false;
        };
        super::case_alias_from_settings(
            directory_case(&directory),
            || volume_flags(&directory).map(|flags| flags & CASE_SENSITIVE_SEARCH != 0),
            || equal_ignoring_case(a, b),
        )
    }

    fn equal_ignoring_case(first: &OsStr, second: &OsStr) -> bool {
        let first: Vec<_> = first.encode_wide().collect();
        let second: Vec<_> = second.encode_wide().collect();
        let (Ok(first_len), Ok(second_len)) =
            (i32::try_from(first.len()), i32::try_from(second.len()))
        else {
            return false;
        };
        const EQUAL: i32 = 2;
        // SAFETY: both UTF-16 buffers stay live and their lengths are passed in code units.
        unsafe {
            CompareStringOrdinal(first.as_ptr(), first_len, second.as_ptr(), second_len, 1) == EQUAL
        }
    }

    #[cfg(test)]
    #[test]
    fn ordinal_comparison_ignores_case() {
        assert!(equal_ignoring_case(
            OsStr::new("Report.sav"),
            OsStr::new("report.sav")
        ));
        assert!(equal_ignoring_case(
            OsStr::new("Åker.sav"),
            OsStr::new("åker.sav")
        ));
        assert!(!equal_ignoring_case(
            OsStr::new("Aker.sav"),
            OsStr::new("åker.sav")
        ));
    }

    pub(super) fn create_private_dir(path: &Path) -> io::Result<()> {
        const PERSISTENT_ACLS: u32 = 8;
        let parent = open_directory(path.parent().ok_or(ErrorKind::InvalidInput)?)?;
        if volume_flags(&parent).is_none_or(|flags| flags & PERSISTENT_ACLS == 0) {
            return Err(ErrorKind::Unsupported.into());
        }
        let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
        let mut descriptor = null_mut();
        // SAFETY: the descriptor is written through a valid pointer. The string is NUL terminated.
        let result = unsafe {
            ConvertStringSecurityDescriptorToSecurityDescriptorA(
                c"D:P(A;OICI;FA;;;OW)".as_ptr(),
                1,
                &mut descriptor,
                null_mut(),
            )
        };
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        let attributes = SecurityAttributes {
            length: size_of::<SecurityAttributes>() as u32,
            descriptor,
            inherit_handle: 0,
        };
        // SAFETY: the path is NUL terminated and the attributes and descriptor remain live.
        let result = unsafe { CreateDirectoryW(path.as_ptr(), &attributes) };
        let outcome = if result != 0 {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        };
        // SAFETY: the descriptor was allocated by the conversion function and has one owner.
        unsafe { LocalFree(descriptor) };
        outcome
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_read_only_alias_uses_directory_then_volume_case_settings() {
        let equal = || "Report.sav".eq_ignore_ascii_case("report.sav");
        assert!(case_alias_from_settings(None, || Some(false), equal));
        assert!(!case_alias_from_settings(None, || Some(true), equal));
        assert!(!case_alias_from_settings(None, || None, equal));
        assert!(!case_alias_from_settings(Some(true), || Some(false), equal));
        assert!(case_alias_from_settings(Some(false), || Some(true), equal));
        assert!(!case_alias_from_settings(Some(false), || None, || false));
    }

    #[test]
    fn exact_names_match_across_directory_spellings() {
        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let child = temp.path.join("child");
        let _child = EmptyDirectory::create(child.clone(), |path| fs::create_dir(path)).unwrap();
        let first = temp.path.join("Report.sav");
        let second = child.join("../Report.sav");
        assert_ne!(first, second);
        assert!(same_destination(&first, &second, None));
        assert_eq!(fs::read_dir(&temp.path).unwrap().count(), 1);
    }

    #[test]
    fn staging_cleans_up_after_success_and_error() {
        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let stage = create_stage(&temp.path, &[]).unwrap();
        assert_eq!(
            stage.compare(OsStr::new("one.sav"), OsStr::new("two.sav")),
            Some(false)
        );
        assert_eq!(fs::read_dir(&stage.path).unwrap().count(), 0);
        // A component this long fails at mkdir after the first entry is created.
        assert_eq!(
            stage.compare(OsStr::new("one.sav"), OsStr::new(&"x".repeat(32_768))),
            None
        );
        assert_eq!(fs::read_dir(&stage.path).unwrap().count(), 0);
        drop(stage);
        assert_eq!(fs::read_dir(&temp.path).unwrap().count(), 0);
    }

    #[test]
    fn staging_leaves_unowned_entries_alone() {
        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let stage = create_stage(&temp.path, &[]).unwrap();
        let dir = stage.path.clone();
        let other = dir.join("other");
        fs::write(&other, b"keep").unwrap();
        assert!(matches!(
            EmptyDirectory::create(dir.clone(), create_private_dir),
            Err(error) if error.kind() == ErrorKind::AlreadyExists
        ));
        drop(stage);
        assert_eq!(fs::read(&other).unwrap(), b"keep");
        fs::remove_file(other).unwrap();
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn staging_avoids_destination_names_even_with_ignored_characters() {
        let path = PathBuf::from("0001\u{ad}2200.037");
        assert!(reserved_stage_name("00012200.037", &[path]));
        assert!(!safe_component(OsStr::new("../report.sav")));
        assert!(!safe_component(OsStr::new("/report.sav")));
    }

    #[cfg(windows)]
    #[test]
    fn literal_windows_suffixes_are_compared_without_staging() {
        let folder = std::env::temp_dir().canonicalize().unwrap();
        let stem = format!("statscraft-xsave-{}", std::process::id());
        let plain = folder.join(format!("{stem}-report.sav"));
        for suffix in [".", " "] {
            let first = folder.join(format!("{stem}-Report.sav{suffix}"));
            let second = folder.join(format!("{stem}-report.sav{suffix}"));
            assert!(!first.exists());
            assert!(!second.exists());
            assert!(!plain.exists());
            let insensitive = windows::case_alias(
                &folder,
                first.file_name().unwrap(),
                second.file_name().unwrap(),
            );
            assert_eq!(same_destination(&first, &second, None), insensitive);
            assert_eq!(same_destination(&first, &second, Some(&[])), insensitive);
            assert!(!same_destination(&first, &plain, None));
            assert!(!same_destination(&first, &plain, Some(&[])));
        }
    }

    #[cfg(windows)]
    #[test]
    fn staging_excludes_device_names_and_drive_prefixes() {
        for name in [
            "C:report.sav",
            "CON.txt",
            "nul .sav",
            "LPT¹.sav",
            "a:stream",
        ] {
            assert!(!safe_component(OsStr::new(name)), "{name:?}");
            assert!(!safe_lookup_component(OsStr::new(name)), "{name:?}");
        }
        for name in ["log.sav.", "log.sav "] {
            assert!(!safe_component(OsStr::new(name)), "{name:?}");
            assert!(safe_lookup_component(OsStr::new(name)), "{name:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn existing_entry_check_keeps_hard_links_distinct() {
        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let first = temp.path.join("first.sav");
        let second = temp.path.join("second.sav");
        fs::write(&first, b"keep").unwrap();
        fs::hard_link(&first, &second).unwrap();
        assert!(!read_only_alias(
            &temp.path,
            OsStr::new("first.sav"),
            OsStr::new("second.sav")
        ));
        fs::remove_file(first).unwrap();
        fs::remove_file(second).unwrap();
    }
}
