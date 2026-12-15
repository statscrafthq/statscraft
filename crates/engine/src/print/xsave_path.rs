use crate::Error;
use std::collections::HashSet;
use std::ffi::OsStr;
#[cfg(any(not(windows), test))]
use std::fs;
#[cfg(not(windows))]
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};
#[cfg(not(windows))]
use std::sync::atomic::{AtomicUsize, Ordering};

pub(super) fn absent_destinations<'a>(
    paths: impl IntoIterator<Item = &'a Path>,
) -> Result<HashSet<PathBuf>, Error> {
    let mut absent = HashSet::new();
    for path in paths {
        if !destination_exists(path)? {
            absent.insert(path.to_path_buf());
        }
    }
    Ok(absent)
}

pub(super) fn check_before_write(
    path: &Path,
    initially_absent: &HashSet<PathBuf>,
) -> Result<(), Error> {
    if initially_absent.contains(path) && destination_exists(path)? {
        return Err(Error(format!(
            "XSAVE destination {} appeared during this data pass and was left in place",
            path.display()
        )));
    }
    Ok(())
}

fn destination_exists(path: &Path) -> Result<bool, Error> {
    path.try_exists().map_err(|error| {
        Error(format!(
            "cannot check whether XSAVE destination {} exists ({error})",
            path.display()
        ))
    })
}

/// Returns `None` when the two names could not be compared.
pub(super) fn same_destination(
    first: &Path,
    second: &Path,
    staging_outputs: Option<&[PathBuf]>,
) -> Option<bool> {
    if first == second {
        return Some(true);
    }
    let (Some(a), Some(b)) = (first.file_name(), second.file_name()) else {
        return Some(false);
    };
    let Some((folder, other_folder)) = first.parent().zip(second.parent()) else {
        return Some(false);
    };
    if !same_directory(folder, other_folder)? {
        return Some(false);
    }
    if a == b {
        return Some(true);
    }
    if !safe_lookup_component(a) || !safe_lookup_component(b) {
        return None;
    }
    // An empty staging directory can allocate short names differently.
    let alias = read_only_alias(folder, a, b);
    #[cfg(not(windows))]
    let alias =
        alias.or_else(|| staging_outputs.and_then(|outputs| probe_names(folder, a, b, outputs)));
    #[cfg(windows)]
    let _ = staging_outputs;
    alias
}

#[cfg(unix)]
fn same_directory(first: &Path, second: &Path) -> Option<bool> {
    use std::os::unix::fs::MetadataExt;
    if first == second {
        return Some(true);
    }
    let first = first.metadata().ok()?;
    let second = second.metadata().ok()?;
    (first.is_dir() && second.is_dir())
        .then_some((first.dev(), first.ino()) == (second.dev(), second.ino()))
}

#[cfg(not(unix))]
fn same_directory(first: &Path, second: &Path) -> Option<bool> {
    if first == second {
        return Some(true);
    }
    Some(identity(first)? == identity(second)?)
}

#[cfg(not(windows))]
fn probe_names(folder: &Path, a: &OsStr, b: &OsStr, outputs: &[PathBuf]) -> Option<bool> {
    identity(folder)?;
    let stage = create_stage(folder, outputs).ok()?;
    if !stage.is_private() {
        return None;
    }
    stage.compare(a, b)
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

#[cfg(not(windows))]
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

#[cfg(not(windows))]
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

#[cfg(not(windows))]
struct EmptyDirectory {
    path: PathBuf,
    id: Identity,
}

#[cfg(not(windows))]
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
        if !safe_lookup_component(a) || !safe_lookup_component(b) || !self.is_owned() {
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
}

#[cfg(not(windows))]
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
use windows::identity;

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
fn read_only_alias(folder: &Path, a: &OsStr, b: &OsStr) -> Option<bool> {
    use std::os::unix::fs::{DirEntryExt, MetadataExt};
    let file_id = |path: &Path| fs::symlink_metadata(path).map(|meta| (meta.dev(), meta.ino()));
    let id = match (file_id(&folder.join(a)), file_id(&folder.join(b))) {
        (Ok(first), Ok(second)) if first == second => first,
        (Ok(_), Ok(_)) => return Some(false),
        (Ok(_), Err(error)) | (Err(error), Ok(_)) if error.kind() == ErrorKind::NotFound => {
            return Some(false);
        }
        _ => return None,
    };
    // Two literal directory entries can be distinct hard links to the same inode.
    let mut entries = 0;
    let mut exact = 0;
    for entry in fs::read_dir(folder).ok()? {
        let entry = entry.ok()?;
        if entry.ino() == id.1 && file_id(&entry.path()).ok()? == id {
            entries += 1;
            let name = entry.file_name();
            exact += usize::from(name == a || name == b);
        }
    }
    match (entries, exact) {
        (_, 2) => Some(false),
        (1, _) => Some(true),
        _ => None,
    }
}

#[cfg(windows)]
fn read_only_alias(folder: &Path, a: &OsStr, b: &OsStr) -> Option<bool> {
    let first = folder.join(a);
    let second = folder.join(b);
    // Short names depend on the entries already in this directory.
    match (first.try_exists().ok()?, second.try_exists().ok()?) {
        (true, true) => Some(first.canonicalize().ok()? == second.canonicalize().ok()?),
        (false, false) => windows::case_alias(folder, a, b),
        _ => Some(false),
    }
}

#[cfg(not(any(unix, windows)))]
fn read_only_alias(folder: &Path, a: &OsStr, b: &OsStr) -> Option<bool> {
    let first = fs::canonicalize(folder.join(a));
    let second = fs::canonicalize(folder.join(b));
    match (first, second) {
        (Ok(first), Ok(second)) => Some(first == second),
        (Ok(_), Err(error)) | (Err(error), Ok(_)) if error.kind() == ErrorKind::NotFound => {
            Some(false)
        }
        _ => None,
    }
}

#[cfg(any(windows, test))]
fn case_alias_from_settings(
    directory_sensitive: Option<bool>,
    volume_supports_sensitive_search: impl FnOnce() -> Option<bool>,
    ordinal_equal: impl FnOnce() -> Option<bool>,
) -> Option<bool> {
    // A volume that supports case-sensitive search leaves the directory's setting unknown.
    let sensitive = directory_sensitive
        .or_else(|| volume_supports_sensitive_search().filter(|supports| !supports))?;
    if sensitive {
        Some(false)
    } else {
        ordinal_equal()
    }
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
    use std::ffi::{OsStr, c_void};
    use std::fs::{File, OpenOptions};
    use std::io;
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

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CompareStringOrdinal(
            first: *const u16,
            first_len: i32,
            second: *const u16,
            second_len: i32,
            ignore_case: i32,
        ) -> i32;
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
    }

    fn open_directory(path: &Path) -> io::Result<File> {
        const READ_ATTRIBUTES: u32 = 0x80;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let mut options = OpenOptions::new();
        options
            .access_mode(READ_ATTRIBUTES)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
            .open(path)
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

    fn directory_case(handle: &File) -> Option<bool> {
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

    fn volume_supports_sensitive_search(directory: &File) -> Option<bool> {
        const CASE_SENSITIVE_SEARCH: u32 = 1;
        volume_flags(directory).map(|flags| flags & CASE_SENSITIVE_SEARCH != 0)
    }

    pub(super) fn case_alias(folder: &Path, a: &OsStr, b: &OsStr) -> Option<bool> {
        let directory = open_directory(folder).ok()?;
        super::case_alias_from_settings(
            directory_case(&directory),
            || volume_supports_sensitive_search(&directory),
            || equal_ignoring_case(a, b),
        )
    }

    fn equal_ignoring_case(first: &OsStr, second: &OsStr) -> Option<bool> {
        let first: Vec<_> = first.encode_wide().collect();
        let second: Vec<_> = second.encode_wide().collect();
        let first_len = i32::try_from(first.len()).ok()?;
        let second_len = i32::try_from(second.len()).ok()?;
        // SAFETY: both UTF-16 buffers stay live and their lengths are passed in code units.
        match unsafe {
            CompareStringOrdinal(first.as_ptr(), first_len, second.as_ptr(), second_len, 1)
        } {
            1 | 3 => Some(false),
            2 => Some(true),
            _ => None,
        }
    }

    #[cfg(test)]
    #[test]
    fn ordinal_comparison_ignores_case() {
        for (first, second, equal) in [
            ("Report.sav", "report.sav", true),
            ("Åker.sav", "åker.sav", true),
            ("Aker.sav", "åker.sav", false),
            ("Report.sav.", "report.sav.", true),
            ("Report.sav.", "report.sav", false),
            ("Report.sav ", "report.sav ", true),
            ("Report.sav ", "report.sav", false),
        ] {
            assert_eq!(
                equal_ignoring_case(OsStr::new(first), OsStr::new(second)),
                Some(equal),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xsave_leaves_a_newly_appeared_destination_in_place() {
        let root = std::env::temp_dir().join(format!(
            "statscraft-xsave-{}-appearing-destination",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let earlier = root.join("results.sav");
        let later = root.join("second-name.sav");
        let existing = root.join("existing.sav");
        fs::write(&existing, b"old content").unwrap();

        let absent =
            absent_destinations([earlier.as_path(), later.as_path(), existing.as_path()]).unwrap();
        check_before_write(&existing, &absent).unwrap();
        fs::write(&existing, b"intentional replacement").unwrap();
        check_before_write(&earlier, &absent).unwrap();
        fs::write(&earlier, b"earlier output").unwrap();
        fs::hard_link(&earlier, &later).unwrap();
        let result = check_before_write(&later, &absent);
        if result.is_ok() {
            fs::write(&later, b"later output").unwrap();
        }
        let earlier_content = fs::read(&earlier).unwrap();
        let later_content = fs::read(&later).unwrap();
        let existing_content = fs::read(&existing).unwrap();
        fs::remove_dir_all(&root).unwrap();

        let error = result.unwrap_err();
        assert!(error.0.contains("second-name.sav") && error.0.contains("appeared"));
        assert_eq!(earlier_content, b"earlier output");
        assert_eq!(later_content, b"earlier output");
        assert_eq!(existing_content, b"intentional replacement");
    }

    #[test]
    fn xsave_reports_unknown_destination_existence() {
        let invalid = Path::new("xsave\0invalid.sav");
        let error = absent_destinations([invalid]).unwrap_err();
        assert!(error.0.contains("cannot check whether XSAVE destination"));
        let error =
            check_before_write(invalid, &HashSet::from([invalid.to_path_buf()])).unwrap_err();
        assert!(error.0.contains("cannot check whether XSAVE destination"));
    }

    #[test]
    fn windows_read_only_alias_uses_directory_then_volume_case_settings() {
        for (directory, volume, ordinal, expected) in [
            (None, Some(false), Some(true), Some(true)),
            (None, Some(true), Some(true), None),
            (None, None, Some(true), None),
            (Some(true), Some(false), Some(true), Some(false)),
            (Some(false), Some(true), Some(true), Some(true)),
            (Some(false), None, Some(false), Some(false)),
            (Some(false), None, None, None),
        ] {
            assert_eq!(
                case_alias_from_settings(directory, || volume, || ordinal),
                expected,
                "directory={directory:?}, volume={volume:?}, ordinal={ordinal:?}"
            );
        }
    }

    #[test]
    fn exact_names_match_across_directory_spellings() {
        let root =
            std::env::temp_dir().join(format!("statscraft-xsave-{}-spellings", std::process::id()));
        let child = root.join("child");
        fs::create_dir_all(&child).unwrap();
        let first = root.join("Report.sav");
        let second = child.join("../Report.sav");
        assert_ne!(first, second);
        assert_eq!(same_destination(&first, &second, None), Some(true));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unidentified_parents_do_not_prove_destinations_are_distinct() {
        let root = std::env::temp_dir().join(format!(
            "statscraft-xsave-{}-unidentified-parents",
            std::process::id()
        ));
        fs::create_dir(&root).unwrap();
        let routes_dir = root.join("Routes");
        let routes = routes_dir.join("export.sav");
        let alternate = root.join("routes").join("export.sav");
        assert_eq!(same_destination(&routes, &alternate, None), None);
        assert_eq!(same_destination(&routes, &alternate, Some(&[])), None);
        assert_eq!(same_destination(&routes, &routes, None), Some(true));
        assert_eq!(fs::read_dir(&root).unwrap().count(), 0);

        let preview = root.join("preview");
        fs::create_dir(&preview).unwrap();
        let other = preview.join("export.sav");
        assert_eq!(same_destination(&routes, &other, Some(&[])), None);

        fs::create_dir(routes_dir).unwrap();
        assert_eq!(same_destination(&routes, &other, Some(&[])), Some(false));
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(not(windows))]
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

    #[cfg(not(windows))]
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

    #[cfg(not(windows))]
    #[test]
    fn staging_avoids_destination_names_even_with_ignored_characters() {
        let path = PathBuf::from("0001\u{ad}2200.037");
        assert!(reserved_stage_name("00012200.037", &[path]));
        assert!(!safe_lookup_component(OsStr::new("../report.sav")));
        assert!(!safe_lookup_component(OsStr::new("/report.sav")));
    }

    #[cfg(windows)]
    #[test]
    fn windows_uses_existing_destination_evidence_without_probing() {
        use std::fs::{FileTimes, OpenOptions};
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::{Duration, UNIX_EPOCH};

        let root =
            std::env::temp_dir().join(format!("statscraft-xsave-names-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let existing = root.join("WatershedEstimates.sav");
        let absent = root.join("OTHER~1.SAV");
        fs::write(&existing, b"existing output").unwrap();
        assert!(!absent.try_exists().unwrap());

        const READ_WRITE_ATTRIBUTES: u32 = 0x180;
        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        let directory = OpenOptions::new()
            .access_mode(READ_WRITE_ATTRIBUTES)
            .custom_flags(BACKUP_SEMANTICS)
            .open(&root)
            .unwrap();
        directory
            .set_times(
                FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            )
            .unwrap();
        let before = directory.metadata().unwrap().modified().unwrap();
        assert_eq!(same_destination(&existing, &absent, Some(&[])), Some(false));
        assert_eq!(same_destination(&existing, &absent, None), Some(false));
        assert_eq!(directory.metadata().unwrap().modified().unwrap(), before);
        assert_eq!(fs::read(&existing).unwrap(), b"existing output");
        drop(directory);
        fs::remove_dir_all(&root).unwrap();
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
            let comparison = windows::case_alias(
                &folder,
                first.file_name().unwrap(),
                second.file_name().unwrap(),
            );
            assert_eq!(same_destination(&first, &second, None), comparison);
            assert_eq!(same_destination(&first, &second, Some(&[])), comparison);
            assert_eq!(
                same_destination(&first, &plain, None),
                comparison.map(|_| false)
            );
            assert_eq!(
                same_destination(&first, &plain, Some(&[])),
                comparison.map(|_| false)
            );
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_lookup_excludes_device_names_and_drive_prefixes() {
        for name in [
            "C:report.sav",
            "CON.txt",
            "nul .sav",
            "LPT¹.sav",
            "a:stream",
        ] {
            assert!(!safe_lookup_component(OsStr::new(name)), "{name:?}");
        }
        for name in ["log.sav.", "log.sav "] {
            assert!(safe_lookup_component(OsStr::new(name)), "{name:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn existing_destination_evidence_skips_staging() {
        use std::fs::FileTimes;
        use std::time::{Duration, UNIX_EPOCH};

        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let existing = temp.path.join("WatershedEstimates.sav");
        let absent = temp.path.join("OTHER~1.SAV");
        fs::write(&existing, b"existing output").unwrap();
        let directory = fs::File::open(&temp.path).unwrap();
        directory
            .set_times(
                FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
            )
            .unwrap();
        let before = directory.metadata().unwrap().modified().unwrap();
        let result = same_destination(&existing, &absent, Some(&[]));
        let after = directory.metadata().unwrap().modified().unwrap();
        fs::remove_file(existing).unwrap();

        assert_eq!(result, Some(false));
        assert_eq!(after, before);
    }

    #[cfg(unix)]
    #[test]
    fn existing_entry_check_distinguishes_files_and_hard_links() {
        let temp = create_stage(&std::env::temp_dir(), &[]).unwrap();
        let first = temp.path.join("first.sav");
        let second = temp.path.join("second.sav");
        let third = temp.path.join("third.sav");
        assert_eq!(same_destination(&first, &second, None), None);
        fs::write(&first, b"keep").unwrap();
        assert_eq!(same_destination(&first, &second, None), Some(false));
        fs::write(&third, b"another file").unwrap();
        assert_eq!(same_destination(&first, &third, None), Some(false));
        fs::hard_link(&first, &second).unwrap();
        assert_eq!(same_destination(&first, &second, None), Some(false));
        assert_eq!(same_destination(&first, &second, Some(&[])), Some(false));
        fs::remove_file(first).unwrap();
        fs::remove_file(second).unwrap();
        fs::remove_file(third).unwrap();
    }
}
