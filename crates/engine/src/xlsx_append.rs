//! Merge only the workbook records that refer to the incoming sheets. XML offsets let
//! untouched records keep their namespace declarations, extensions and formatting.
use crate::html::escape;
use roxmltree::{Document, Node};
use same_file::Handle;
use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{BufRead, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const CT: &str = "http://schemas.openxmlformats.org/package/2006/content-types";
const BOOK: &str = "xl/workbook.xml";
const RELS: &str = "xl/_rels/workbook.xml.rels";
const TYPES: &str = "[Content_Types].xml";
const STYLES: &str = "xl/styles.xml";
const WORKSHEET: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml";
const BAD: &str = "not a workbook with unambiguous worksheet and style records";
const CHAIN: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.calcChain+xml";
const SIGNED: &str = "APPEND would invalidate the workbook signature";
const CHANGED: &str = "the workbook changed during APPEND";

type Result<T> = std::result::Result<T, String>;
fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) struct Destination {
    path: PathBuf,
    target: PathBuf,
    old: Option<(File, fs::Metadata, File, Package)>,
    pub date1904: bool,
    names: HashSet<String>,
}

impl Destination {
    pub fn open(path: &Path) -> Result<Self> {
        let mut dest = Self {
            path: path.into(),
            target: statscraft_data::real_path(path)?,
            old: None,
            date1904: false,
            names: HashSet::new(),
        };
        if !path.try_exists().map_err(err)? {
            return Ok(dest);
        }
        dest.target = path.canonicalize().map_err(err)?;
        let meta = fs::metadata(&dest.target).map_err(err)?;
        if !meta.is_file() || meta.permissions().readonly() {
            return Err("APPEND needs a writable regular file".into());
        }
        let mut file = File::options()
            .read(true)
            .write(true)
            .open(&dest.target)
            .map_err(err)?;
        file.try_lock().map_err(err)?;
        let meta = file.metadata().map_err(err)?;
        let mut original = tempfile::tempfile_in(dest.target.parent().ok_or(BAD)?).map_err(err)?;
        if std::io::copy(&mut file, &mut original).map_err(err)? != meta.len() {
            return Err(CHANGED.into());
        }
        original.rewind().map_err(err)?;
        let package = Package::existing(original.try_clone().map_err(err)?)?;
        let doc = package.xml(BOOK, MAIN, "workbook")?;
        let root = doc.root_element();
        dest.date1904 = match optional(root, "workbookPr")?.and_then(|n| n.attribute("date1904")) {
            Some("true" | "1") => true,
            Some("false" | "0") | None => false,
            _ => return Err(BAD.into()),
        };
        dest.names = package
            .sheets()?
            .into_iter()
            .map(|s| sheet_key(&s.name))
            .collect();
        drop(doc);
        dest.old = Some((file, meta, original, package));
        Ok(dest)
    }

    pub fn save(mut self, new: Vec<u8>, base: &str) -> Result<()> {
        let dir = self.target.parent().ok_or(BAD)?;
        let mut stage = tempfile::NamedTempFile::new_in(dir).map_err(err)?;
        if let Some((_, meta, _, package)) = &mut self.old {
            package.merge(Package::read(&new)?, base, dir)?;
            package.write(stage.as_file_mut())?;
            stage
                .as_file()
                .set_permissions(meta.permissions())
                .map_err(err)?;
        } else {
            stage.write_all(&new).map_err(err)?;
        }
        stage.as_file().sync_all().map_err(err)?;
        if let Some((mut file, before, mut original, _)) = self.old {
            original.rewind().map_err(err)?;
            file.rewind().map_err(err)?;
            let mut buffer = [0; 32768];
            let mut current = [0; 32768];
            loop {
                let n = original.read(&mut buffer).map_err(err)?;
                if n == 0 {
                    break;
                }
                file.read_exact(&mut current[..n]).map_err(err)?;
                if current[..n] != buffer[..n] {
                    return Err(CHANGED.into());
                }
            }
            if self.path.canonicalize().map_err(err)? != self.target {
                return Err(CHANGED.into());
            }
            let now = fs::symlink_metadata(&self.target).map_err(err)?;

            if !now.is_file()
                || now.permissions() != before.permissions()
                || now.len() != before.len()
                || now.modified().map_err(err)? != before.modified().map_err(err)?
                || Handle::from_file(file.try_clone().map_err(err)?).map_err(err)?
                    != Handle::from_path(&self.target).map_err(err)?
            {
                return Err(CHANGED.into());
            }
            #[cfg(windows)]
            {
                // Clear the temporary attribute first. The standard rename can
                // replace a file still open for our lock on Windows.
                let (staged, path) = stage.keep().map_err(err)?;
                if let Err(e) = fs::rename(&path, &self.target) {
                    drop(staged);
                    if let Err(cleanup) = fs::remove_file(&path)
                        && cleanup.kind() != std::io::ErrorKind::NotFound
                    {
                        return Err(format!(
                            "{e}. Could not remove the staged workbook {}. {cleanup}",
                            path.display()
                        ));
                    }
                    return Err(err(e));
                }
            }
            #[cfg(not(windows))]
            stage.persist(&self.target).map_err(err)?;
        } else {
            if statscraft_data::real_path(&self.path)? != self.target {
                return Err(CHANGED.into());
            }
            stage.persist_noclobber(&self.target).map_err(err)?;
        }
        Ok(())
    }
}

// Use one representative per simple case class. Expanding one letter into
// several could replace a different sheet, for example "SS" in place of "ß".
fn sheet_key(name: &str) -> String {
    use regex_syntax::hir::{ClassUnicode, ClassUnicodeRange};
    name.chars()
        .map(|c| {
            if c.is_ascii() {
                return c.to_ascii_uppercase();
            }
            let mut class = ClassUnicode::new([ClassUnicodeRange::new(c, c)]);
            class.case_fold_simple();
            class.ranges()[0].start()
        })
        .collect()
}

pub(crate) struct Names<'a> {
    base: &'a str,
    used: HashSet<String>,
    number: usize,
}

impl<'a> Names<'a> {
    pub fn new(base: &'a str, dest: Option<&Destination>) -> Self {
        Self {
            base,
            used: dest.map(|d| d.names.clone()).unwrap_or_default(),
            number: 0,
        }
    }
    pub fn next(&mut self, mut warn: impl FnMut(&str)) -> String {
        if self.number == 0 {
            self.number = 1;
            self.used.insert(sheet_key(self.base));
            return self.base.to_string();
        }
        loop {
            self.number += 1;
            let suffix = format!(" ({})", self.number);
            let name = format!(
                "{}{suffix}",
                self.base
                    .chars()
                    .take(31 - suffix.len())
                    .collect::<String>()
            );
            if self.used.insert(sheet_key(&name)) {
                return name;
            }
            warn(&name);
        }
    }
}

fn optional<'a>(parent: Node<'a, 'a>, name: &str) -> Result<Option<Node<'a, 'a>>> {
    let mut found = parent.children().filter(|n| n.has_tag_name((MAIN, name)));
    let first = found.next();
    if found.next().is_some() {
        return Err(BAD.into());
    }
    Ok(first)
}

fn attr<'a>(node: Node<'a, 'a>, name: &str) -> Result<&'a str> {
    node.attribute(name)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| BAD.into())
}

fn sheet_kind<'a>(link: Node<'a, 'a>) -> Option<&'a str> {
    let kind = link
        .attribute("Type")?
        .strip_prefix(REL)?
        .strip_prefix('/')?;
    matches!(kind, "worksheet" | "chartsheet" | "dialogsheet").then_some(kind)
}

// A compatibility branch can contribute records at the wrapper's position.
// Counting only literal children would give different indexes across readers.
fn require_direct(parent: Node, ns: &str, records: &[&str]) -> Result<()> {
    for child in parent.children().filter(Node::is_element) {
        if ns == MAIN && child.has_tag_name((MAIN, "extLst")) {
            continue;
        }
        if child
            .descendants()
            .skip(1)
            .any(|n| n.tag_name().namespace() == Some(ns) && records.contains(&n.tag_name().name()))
        {
            return Err(BAD.into());
        }
    }
    Ok(())
}

fn escaped(s: &str) -> String {
    escape(s)
        .replace('\'', "&apos;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;")
}

fn target(folder: &str, raw: &str) -> Result<String> {
    let mut parts = vec![];
    if !raw.starts_with('/') && !folder.is_empty() {
        parts.push(folder);
    }
    for part in raw.strip_prefix('/').unwrap_or(raw).split('/') {
        match part {
            "." => (),
            ".." => {
                parts.pop().ok_or(BAD)?;
            }
            "" => return Err(BAD.into()),
            _ if part.contains(['\\', ':', '#', '?', '%']) => return Err(BAD.into()),
            _ => parts.push(part),
        }
    }
    Ok(parts.join("/"))
}

fn relationships(path: &str) -> Result<String> {
    let (dir, name) = path.rsplit_once('/').ok_or(BAD)?;
    Ok(format!("{dir}/_rels/{name}.rels"))
}

struct Sheet {
    name: String,
    id: u32,
    path: String,
    kind: String,
    name_range: std::ops::Range<usize>,
}
struct Package {
    parts: Vec<(String, Vec<u8>)>,
    source: Option<zip::ZipArchive<File>>,
    pending: HashMap<String, usize>,
    properties: HashMap<String, SheetProperties>,
    remap: HashMap<usize, usize>,
    rewrite: HashSet<String>,
    strings: Option<StagedStrings>,
}

#[derive(Default)]
struct SheetProperties {
    code: Option<String>,
    views: Vec<(u32, bool)>,
    shared: bool,
    strings: usize,
}

#[derive(Default)]
struct StringIndex {
    items: Vec<Range<u64>>,
    counts: Vec<(Range<u64>, bool)>,
}

struct StagedStrings {
    path: String,
    file: File,
    index: StringIndex,
    count: u64,
    unique: usize,
    moved: HashMap<usize, usize>,
}

impl StagedStrings {
    fn write(self, mut output: impl Write) -> Result<()> {
        let mut input = BufReader::new(self.file);
        let mut at = 0;
        for (range, unique) in self.index.counts {
            copy_range(&mut input, at..range.start, &mut output)?;
            if unique {
                write!(output, "{}", self.unique).map_err(err)?;
            } else {
                write!(output, "{}", self.count).map_err(err)?;
            }
            at = range.end;
        }
        for (i, range) in self.index.items.iter().enumerate() {
            if i < self.unique && !self.moved.contains_key(&i) {
                continue;
            }
            copy_range(&mut input, at..range.start, &mut output)?;
            if let Some(&source) = self.moved.get(&i) {
                copy_range(&mut input, self.index.items[source].clone(), &mut output)?;
            }
            at = range.end;
        }
        let end = input.get_ref().metadata().map_err(err)?.len();
        copy_range(&mut input, at..end, &mut output)?;
        Ok(())
    }
}

fn copy_range(input: &mut BufReader<File>, range: Range<u64>, out: &mut impl Write) -> Result<()> {
    let len = range.end.checked_sub(range.start).ok_or(BAD)?;
    if len != 0 {
        input.seek(SeekFrom::Start(range.start)).map_err(err)?;
        if std::io::copy(&mut input.take(len), out).map_err(err)? != len {
            return Err(BAD.into());
        }
    }
    Ok(())
}

// The streaming reader resolves prefixes but leaves references in the namespace URI.
fn main_namespace(ns: quick_xml::name::ResolveResult<'_>) -> Result<bool> {
    use quick_xml::name::{Namespace, ResolveResult};
    match ns {
        ResolveResult::Bound(Namespace(uri)) => {
            Ok(uri == MAIN || quick_xml::escape::unescape(uri).map_err(err)? == MAIN)
        }
        ResolveResult::Unbound => Ok(false),
        ResolveResult::Unknown(_) => Err(BAD.into()),
    }
}

fn scan_xml(
    input: impl Read,
    kind: &str,
    mut index: Option<&mut StringIndex>,
) -> Result<SheetProperties> {
    use quick_xml::{NsReader, events::Event, name::ResolveResult};
    let mut input = BufReader::new(input);
    let offset = if input.fill_buf().map_err(err)?.starts_with(b"\xef\xbb\xbf") {
        input.consume(3);
        3
    } else {
        0
    };
    let mut reader = NsReader::from_reader(input);
    let mut buf = Vec::new();
    let mut root = false;
    let mut properties = false;
    let mut info = SheetProperties::default();
    let mut views = false;
    let mut depth = 0usize;
    loop {
        buf.clear();
        let start = offset + reader.buffer_position();
        let (ns, event) = reader.read_resolved_event_into(&mut buf).map_err(err)?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                let main = main_namespace(ns)?;
                for attr in tag.attributes() {
                    let attr = attr.map_err(err)?;
                    quick_xml::escape::unescape(&attr.value).map_err(err)?;
                    let key = attr.key;
                    if matches!(
                        reader.resolver().resolve_attribute(key).0,
                        ResolveResult::Unknown(_)
                    ) {
                        return Err(BAD.into());
                    }
                }
                if kind == "sst" && main && tag.local_name().as_ref() == "si" {
                    if depth != 1 {
                        return Err(BAD.into());
                    }
                    info.strings = info.strings.checked_add(1).ok_or(BAD)?;
                    if let Some(ix) = index.as_deref_mut() {
                        ix.items.try_reserve(1).map_err(err)?;
                        ix.items.push(start..(offset + reader.buffer_position()));
                    }
                }
                if depth == 1 {
                    views = main && tag.local_name().as_ref() == "sheetViews";
                }
                if main
                    && matches!(tag.local_name().as_ref(), "sheetPr" | "sheetViews")
                    && depth != 1
                {
                    return Err(BAD.into());
                }
                if main && tag.local_name().as_ref() == "sheetView" {
                    if depth != 2 || !views {
                        return Err(BAD.into());
                    }
                    let id = tag
                        .try_get_attribute("workbookViewId")
                        .map_err(err)?
                        .ok_or(BAD)?;
                    let id = quick_xml::escape::unescape(&id.value)
                        .map_err(err)?
                        .parse()
                        .map_err(err)?;
                    let selected = match tag.try_get_attribute("tabSelected").map_err(err)? {
                        Some(a) => matches!(
                            quick_xml::escape::unescape(&a.value).map_err(err)?.as_ref(),
                            "1" | "true"
                        ),
                        None => false,
                    };
                    info.views.push((id, selected));
                }
                if main
                    && tag.local_name().as_ref() == "c"
                    && let Some(t) = tag.try_get_attribute("t").map_err(err)?
                    && quick_xml::escape::unescape(&t.value).map_err(err)? == "s"
                {
                    info.shared = true;
                }
                if depth == 0 {
                    if root || !main || tag.local_name().as_ref() != kind {
                        return Err(BAD.into());
                    }
                    if let Some(ix) = index.as_deref_mut() {
                        let opening = format!("<{}/>", tag.as_ref());
                        let doc = Document::parse(&opening).map_err(err)?;
                        for attr in doc.root_element().attributes().filter(|a| {
                            a.namespace().is_none() && matches!(a.name(), "count" | "uniqueCount")
                        }) {
                            let r = attr.range_value();
                            ix.counts.push((
                                start + r.start as u64..start + r.end as u64,
                                attr.name() == "uniqueCount",
                            ));
                        }
                    }
                    root = true;
                } else if depth == 1 && main && tag.local_name().as_ref() == "sheetPr" {
                    if properties {
                        return Err(BAD.into());
                    }
                    properties = true;
                    if let Some(a) = tag.try_get_attribute("codeName").map_err(err)? {
                        info.code = Some(
                            quick_xml::escape::unescape(&a.value)
                                .map_err(err)?
                                .into_owned(),
                        );
                    }
                }
                depth += usize::from(matches!(event, Event::Start(_)));
            }
            Event::End(tag) => {
                if depth == 2
                    && tag.local_name().as_ref() == "si"
                    && main_namespace(ns)?
                    && let Some(ix) = index.as_deref_mut()
                {
                    ix.items.last_mut().ok_or(BAD)?.end = offset + reader.buffer_position();
                }
                depth = depth.checked_sub(1).ok_or(BAD)?;
            }
            Event::GeneralRef(r) => {
                if depth == 0 {
                    return Err(BAD.into());
                }
                quick_xml::escape::unescape(&format!("&{};", r.as_ref())).map_err(err)?;
            }
            Event::Text(t) if depth == 0 && !t.as_ref().trim().is_empty() => return Err(BAD.into()),
            Event::CData(_) if depth == 0 => return Err(BAD.into()),
            Event::DocType(_) => return Err(BAD.into()),
            Event::Eof if root && depth == 0 => return Ok(info),
            Event::Eof => return Err(BAD.into()),
            _ => (),
        }
    }
}

fn shared_cells(
    input: impl Read,
    output: impl Write,
    mut visit: impl FnMut(usize) -> Result<Option<usize>>,
) -> Result<()> {
    use quick_xml::{
        NsReader, Writer,
        events::{BytesText, Event},
    };
    let mut reader = NsReader::from_reader(BufReader::new(input));
    let mut writer = Writer::new(output);
    let mut buf = Vec::new();
    let mut depth = 0usize;
    let mut cell = None;
    let mut shared = false;
    let mut seen_index = false;
    let mut value = None;
    loop {
        buf.clear();
        let (ns, event) = reader.read_resolved_event_into(&mut buf).map_err(err)?;
        match &event {
            Event::Start(tag) | Event::Empty(tag) => {
                let empty = matches!(event, Event::Empty(_));
                if value.is_some() {
                    return Err(BAD.into());
                }
                if main_namespace(ns)? {
                    match tag.local_name().as_ref() {
                        "c" => {
                            let is_shared = match tag.try_get_attribute("t").map_err(err)? {
                                Some(t) => {
                                    quick_xml::escape::unescape(&t.value).map_err(err)? == "s"
                                }
                                None => false,
                            };
                            if shared || (is_shared && (empty || cell.is_some())) {
                                return Err(BAD.into());
                            }
                            if !empty && cell.is_none() {
                                cell = Some(depth + 1);
                                shared = is_shared;
                                seen_index = false;
                            }
                        }
                        "v" if shared => {
                            if empty || seen_index || cell != Some(depth) {
                                return Err(BAD.into());
                            }
                            value = Some(String::new());
                        }
                        _ => (),
                    }
                }
                if !empty {
                    depth += 1;
                }
            }
            Event::End(_) => {
                if let Some(raw) = value.take() {
                    let decoded = quick_xml::escape::unescape(&raw).map_err(err)?;
                    let index = decoded.trim().parse::<usize>().map_err(err)?;
                    let mapped = visit(index)?;
                    seen_index = true;
                    let text = mapped.map(|i| i.to_string()).unwrap_or(raw);
                    writer
                        .write_event(Event::Text(BytesText::from_escaped(&text)))
                        .map_err(err)?;
                }
                if cell == Some(depth) {
                    if shared && !seen_index {
                        return Err(BAD.into());
                    }
                    cell = None;
                    shared = false;
                }
                depth = depth.checked_sub(1).ok_or(BAD)?;
            }
            Event::Eof => return Ok(()),
            _ if value.is_some() => {
                let raw = value.as_mut().ok_or(BAD)?;
                match &event {
                    Event::Text(t) => raw.push_str(t.as_ref()),
                    Event::CData(t) => raw.push_str(&escape(t.as_ref())),
                    Event::GeneralRef(r) => {
                        raw.push('&');
                        raw.push_str(r.as_ref());
                        raw.push(';');
                    }
                    Event::Comment(_) | Event::PI(_) => (),
                    _ => return Err(BAD.into()),
                }
                continue;
            }
            _ => (),
        }
        writer.write_event(event).map_err(err)?;
    }
}

fn read_part(mut f: impl Read, size: u64) -> Result<Vec<u8>> {
    let mut data = Vec::new();
    let mut buf = [0; 32768];
    loop {
        let n = f.read(&mut buf).map_err(err)?;
        if n == 0 {
            break;
        }
        if data.len().checked_add(n).ok_or(BAD)? as u64 > size {
            return Err(BAD.into());
        }
        data.try_reserve(n).map_err(err)?;
        data.extend_from_slice(&buf[..n]);
    }
    if data.len() as u64 != size {
        return Err(BAD.into());
    }
    Ok(data)
}

impl Package {
    fn read(bytes: &[u8]) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|_| BAD)?;
        Self::index(&mut archive, false)
    }

    fn existing(file: File) -> Result<Self> {
        let mut archive = zip::ZipArchive::new(file).map_err(|_| BAD)?;
        let mut package = Self::index(&mut archive, true)?;
        package.source = Some(archive);
        for sheet in package.sheets()? {
            let properties = package.check_part(&sheet.path, &sheet.kind)?;
            package.properties.insert(sheet.path, properties);
        }
        Ok(package)
    }

    fn check_part(&mut self, path: &str, kind: &str) -> Result<SheetProperties> {
        let index = *self.pending.get(path).ok_or(BAD)?;
        let entry = self
            .source
            .as_mut()
            .ok_or(BAD)?
            .by_index(index)
            .map_err(err)?;
        let size = entry.size();
        let mut input = entry.take(size.checked_add(1).ok_or(BAD)?);
        let info = scan_xml(&mut input, kind, None)?;
        if input.limit() != 1 {
            return Err(BAD.into());
        }
        Ok(info)
    }

    fn index<R: Read + Seek>(archive: &mut zip::ZipArchive<R>, existing: bool) -> Result<Self> {
        let mut pending = HashMap::new();
        let mut parts = vec![];
        let mut seen = HashSet::new();
        for i in 0..archive.len() {
            let f = archive.by_index(i).map_err(err)?;
            let name = std::str::from_utf8(f.name_raw()).map_err(err)?.to_string();
            if f.is_dir() {
                continue;
            }
            let lower = name.to_ascii_lowercase();
            if lower.starts_with("_xmlsignatures/") {
                return Err(SIGNED.into());
            }
            seen.try_reserve(1).map_err(err)?;
            if !seen.insert(lower)
                || name.starts_with('/')
                || name.contains('\\')
                || name.split('/').any(|p| matches!(p, "" | "." | ".."))
            {
                return Err(BAD.into());
            }
            if existing && !matches!(name.as_str(), BOOK | RELS | TYPES | STYLES | "_rels/.rels") {
                pending.try_reserve(1).map_err(err)?;
                pending.insert(name, i);
                continue;
            }
            let size = f.size();
            let data = read_part(f, size)?;
            parts.try_reserve(1).map_err(err)?;
            parts.push((name, data));
        }
        Ok(Self {
            parts,
            pending,
            source: None,
            properties: HashMap::new(),
            remap: HashMap::new(),
            rewrite: HashSet::new(),
            strings: None,
        })
    }

    fn load_xml(&mut self, path: &str) -> Result<String> {
        let index = *self.pending.get(path).ok_or(BAD)?;
        let entry = self
            .source
            .as_mut()
            .ok_or(BAD)?
            .by_index(index)
            .map_err(err)?;
        let size = entry.size();
        String::from_utf8(read_part(entry, size)?).map_err(err)
    }

    fn remove_relationships(&mut self, path: &str, types: &mut String) -> Result<()> {
        let key = relationships(path)?;
        let Some(key) = self
            .pending
            .keys()
            .find(|k| k.eq_ignore_ascii_case(&key))
            .cloned()
        else {
            return Ok(());
        };
        let text = self.load_xml(&key)?;
        let doc = Document::parse(&text).map_err(err)?;
        let root = doc.root_element();
        if !root.has_tag_name((PKG, "Relationships")) {
            return Err(BAD.into());
        }
        let mut ids = HashSet::new();
        for n in root.children().filter(Node::is_element) {
            if !n.has_tag_name((PKG, "Relationship"))
                || !ids.insert(attr(n, "Id")?)
                || !matches!(
                    n.attribute("TargetMode"),
                    None | Some("Internal" | "External")
                )
            {
                return Err(BAD.into());
            }
            attr(n, "Type")?;
            attr(n, "Target")?;
        }
        let ct = Document::parse(types).map_err(err)?;
        let part = format!("/{key}");
        if let Some(entry) = ct.root_element().children().find(|n| {
            n.has_tag_name((CT, "Override"))
                && n.attribute("PartName")
                    .is_some_and(|p| p.eq_ignore_ascii_case(&part))
        }) {
            types.replace_range(entry.range(), "");
        }
        self.remove(&key);
        Ok(())
    }

    fn remove(&mut self, key: &str) {
        self.pending.remove(key);
        self.parts.retain(|(k, _)| k != key);
    }

    fn write(&mut self, stage: &mut File) -> Result<()> {
        let mut out = zip::ZipWriter::new(stage);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        for (name, data) in &self.parts {
            out.start_file(
                name.as_str(),
                options.large_file(data.len() as u64 >= u32::MAX as u64),
            )
            .map_err(err)?;
            out.write_all(data).map_err(err)?;
        }
        if let Some(strings) = self.strings.take() {
            self.pending.remove(&strings.path);
            let size = strings.file.metadata().map_err(err)?.len();
            out.start_file(
                strings.path.as_str(),
                options.large_file(size >= u32::MAX as u64),
            )
            .map_err(err)?;
            strings.write(&mut out)?;
        }
        let source = self.source.as_mut().ok_or(BAD)?;
        for (name, &index) in &self.pending {
            let entry = source.by_index(index).map_err(err)?;
            let size = entry.size();
            out.start_file(name.as_str(), options.large_file(size >= u32::MAX as u64))
                .map_err(err)?;
            let mut input = entry.take(size.checked_add(1).ok_or(BAD)?);
            if self.rewrite.contains(name) {
                shared_cells(&mut input, &mut out, |i| Ok(self.remap.get(&i).copied()))?;
            } else {
                std::io::copy(&mut input, &mut out).map_err(err)?;
            }
            if input.limit() != 1 {
                return Err(BAD.into());
            }
        }
        out.finish().map_err(err)?;
        Ok(())
    }

    fn text(&self, key: &str) -> Result<&str> {
        let (_, data) = self.parts.iter().find(|(k, _)| k == key).ok_or(BAD)?;
        std::str::from_utf8(data).map_err(err)
    }
    fn xml(&self, key: &str, ns: &str, name: &str) -> Result<Document<'_>> {
        let doc = Document::parse(self.text(key)?).map_err(err)?;
        if !doc.root_element().has_tag_name((ns, name)) {
            return Err(BAD.into());
        }
        Ok(doc)
    }
    fn set(&mut self, key: &str, data: String) {
        self.pending.remove(key);
        if let Some((_, v)) = self.parts.iter_mut().find(|(k, _)| k == key) {
            *v = data.into_bytes();
        } else {
            self.parts.push((key.into(), data.into_bytes()));
        }
    }

    fn sheets(&self) -> Result<Vec<Sheet>> {
        let root = self.xml("_rels/.rels", PKG, "Relationships")?;
        require_direct(root.root_element(), PKG, &["Relationship"])?;
        let mut root_ids = HashSet::new();
        for n in root
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((PKG, "Relationship")))
        {
            if attr(n, "Type")?.contains("/digital-signature/") {
                return Err(SIGNED.into());
            }
            if !root_ids.insert(attr(n, "Id")?) {
                return Err(BAD.into());
            }
        }
        let mut books = root.root_element().children().filter(|n| {
            n.has_tag_name((PKG, "Relationship"))
                && n.attribute("Type") == Some(&format!("{REL}/officeDocument"))
        });
        let book = books.next().ok_or(BAD)?;
        if books.next().is_some() || !internal(book) || target("", attr(book, "Target")?)? != BOOK {
            return Err(BAD.into());
        }
        let doc = self.xml(BOOK, MAIN, "workbook")?;
        let rels = self.xml(RELS, PKG, "Relationships")?;
        let types = self.xml(TYPES, CT, "Types")?;
        require_direct(
            doc.root_element(),
            MAIN,
            &["workbookPr", "sheets", "calcPr"],
        )?;
        require_direct(rels.root_element(), PKG, &["Relationship"])?;
        require_direct(types.root_element(), CT, &["Default", "Override"])?;
        if types.root_element().children().any(|n| {
            n.attribute("ContentType")
                .is_some_and(|t| t.contains("digital-signature"))
        }) {
            return Err(SIGNED.into());
        }
        let mut defaults = HashSet::new();
        for n in types
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((CT, "Default")))
        {
            attr(n, "ContentType")?;
            if !defaults.insert(attr(n, "Extension")?.to_ascii_lowercase()) {
                return Err(BAD.into());
            }
        }
        let mut overrides = HashMap::new();
        for n in types
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((CT, "Override")))
        {
            let path = attr(n, "PartName")?.strip_prefix('/').ok_or(BAD)?;
            if overrides
                .insert(path.to_ascii_lowercase(), attr(n, "ContentType")?)
                .is_some()
            {
                return Err(BAD.into());
            }
        }
        let mut links = HashMap::new();
        let mut paths = HashMap::new();
        let mut styles = false;
        for n in rels
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((PKG, "Relationship")))
        {
            let kind = attr(n, "Type")?;
            if links.insert(attr(n, "Id")?, n).is_some() {
                return Err(BAD.into());
            }
            if kind == format!("{REL}/styles") {
                if styles || !internal(n) || target("xl", attr(n, "Target")?)? != STYLES {
                    return Err(BAD.into());
                }
                styles = true;
            }
            if internal(n) {
                let path = target("xl", attr(n, "Target")?)?;
                *paths.entry(path.to_ascii_lowercase()).or_insert(0) += 1;
            }
        }
        for link in links.values().filter(|n| {
            n.attribute("Type") == Some(&format!("{REL}/calcChain"))
                || n.attribute("Type") == Some(&format!("{REL}/sharedStrings"))
        }) {
            let path = target("xl", attr(*link, "Target")?)?;
            if !internal(*link) || paths.get(&path.to_ascii_lowercase()) != Some(&1) {
                return Err(BAD.into());
            }
        }
        if !styles || paths.get(STYLES) != Some(&1) {
            return Err(BAD.into());
        }
        let mut names = HashSet::new();
        let mut ids = HashSet::new();
        let mut sheets = vec![];
        let list = optional(doc.root_element(), "sheets")?.ok_or(BAD)?;
        for n in doc
            .descendants()
            .filter(|n| n.has_tag_name((MAIN, "sheet")))
        {
            if n.parent() != Some(list) {
                return Err(BAD.into());
            }
            let name = attr(n, "name")?;
            let id = attr(n, "sheetId")?.parse::<u32>().map_err(err)?;
            let link = links
                .remove(n.attribute((REL, "id")).ok_or(BAD)?)
                .ok_or(BAD)?;
            if !internal(link) || id == 0 || !ids.insert(id) || !names.insert(sheet_key(name)) {
                return Err(BAD.into());
            }
            let path = target("xl", attr(link, "Target")?)?;
            let kind = sheet_kind(link).ok_or(BAD)?;
            if paths.get(&path.to_ascii_lowercase()) != Some(&1) {
                return Err(BAD.into());
            }
            if kind == "worksheet"
                && overrides.get(&path.to_ascii_lowercase()).copied() != Some(WORKSHEET)
            {
                return Err(BAD.into());
            }
            if !self.pending.contains_key(&path) {
                self.xml(&path, MAIN, kind)?;
            }
            sheets.push(Sheet {
                name: name.into(),
                id,
                path,
                kind: kind.into(),
                name_range: n.attribute_node("name").ok_or(BAD)?.range_value(),
            });
        }
        if sheets.is_empty() || links.values().any(|&n| sheet_kind(n).is_some()) {
            return Err(BAD.into());
        }
        Ok(sheets)
    }

    fn reconcile_strings(
        &mut self,
        sheets: &[Sheet],
        replaced: Option<&str>,
        dir: &Path,
    ) -> Result<()> {
        let links = self.xml(RELS, PKG, "Relationships")?;
        let mut tables = links.root_element().children().filter(|n| {
            n.has_tag_name((PKG, "Relationship"))
                && n.attribute("Type") == Some(&format!("{REL}/sharedStrings"))
        });
        let Some(link) = tables.next() else {
            if self.pending.contains_key("xl/sharedStrings.xml")
                || self.properties.values().any(|p| p.shared)
            {
                return Err(BAD.into());
            }
            return Ok(());
        };
        if !internal(link) || tables.next().is_some() {
            return Err(BAD.into());
        }
        let path = target("xl", attr(link, "Target")?)?;
        let mut index = StringIndex::default();
        let mut stage = None;
        let size = if replaced.is_some() {
            let i = *self.pending.get(&path).ok_or(BAD)?;
            let entry = self.source.as_mut().ok_or(BAD)?.by_index(i).map_err(err)?;
            let expected = entry.size();
            let mut file = tempfile::tempfile_in(dir).map_err(err)?;
            if std::io::copy(
                &mut entry.take(expected.checked_add(1).ok_or(BAD)?),
                &mut file,
            )
            .map_err(err)?
                != expected
            {
                return Err(BAD.into());
            }
            file.rewind().map_err(err)?;
            scan_xml(&mut file, "sst", Some(&mut index))?;
            stage = Some(file);
            index.items.len()
        } else {
            self.check_part(&path, "sst")?.strings
        };
        let mut used = Vec::new();
        if stage.is_some() {
            used.try_reserve(size).map_err(err)?;
            used.resize(size, false);
        }
        let mut count = 0u64;
        let mut highest = Vec::new();
        for sheet in sheets.iter().filter(|s| self.properties[&s.path].shared) {
            let i = *self.pending.get(&sheet.path).ok_or(BAD)?;
            let entry = self.source.as_mut().ok_or(BAD)?.by_index(i).map_err(err)?;
            let mut max = None;
            shared_cells(entry, std::io::sink(), |index| {
                if index >= size {
                    return Err(BAD.into());
                }
                if replaced.is_none() || Some(sheet.path.as_str()) == replaced {
                    return Ok(None);
                }
                used[index] = true;
                count = count.checked_add(1).ok_or(BAD)?;
                max = max.max(Some(index));
                Ok(None)
            })?;
            highest.push((&sheet.path, max));
        }
        let Some(file) = stage else {
            return Ok(());
        };
        let unique = used.iter().filter(|b| **b).count();
        // Keep every live index that still fits. Move only the tail into vacated slots.
        let mut tail = (unique..size).filter(|&i| used[i]);
        let mut moved = HashMap::new();
        for (i, live) in used.iter().take(unique).enumerate() {
            if !live {
                let from = tail.next().ok_or(BAD)?;
                self.remap.try_reserve(1).map_err(err)?;
                self.remap.insert(from, i);
                moved.try_reserve(1).map_err(err)?;
                moved.insert(i, from);
            }
        }
        for (name, max) in highest {
            if max.is_some_and(|i| i >= unique) {
                self.rewrite.insert(name.clone());
            }
        }
        self.strings = Some(StagedStrings {
            path,
            file,
            index,
            count,
            unique,
            moved,
        });
        Ok(())
    }

    fn recalculate(
        &mut self,
        book: &mut String,
        rels: &mut String,
        types: &mut String,
    ) -> Result<()> {
        let doc = Document::parse(rels).map_err(err)?;
        let links = doc
            .root_element()
            .children()
            .filter(|n| n.has_tag_name((PKG, "Relationship")));
        let mut chains = links.filter(|n| n.attribute("Type") == Some(&format!("{REL}/calcChain")));
        let ct = Document::parse(types).map_err(err)?;
        let mut overrides = ct.root_element().children().filter(|n| {
            n.has_tag_name((CT, "Override")) && n.attribute("ContentType") == Some(CHAIN)
        });
        if let Some(link) = chains.next() {
            let path = target("xl", attr(link, "Target")?)?;
            let entry = overrides.next().ok_or(BAD)?;
            if !internal(link)
                || chains.next().is_some()
                || attr(entry, "PartName")? != format!("/{path}")
            {
                return Err(BAD.into());
            }
            self.check_part(&path, "calcChain")?;
            self.remove(&path);
            let range = link.range();
            let part = entry.range();
            if overrides.next().is_some() {
                return Err(BAD.into());
            }
            rels.replace_range(range, "");
            types.replace_range(part, "");
        } else if overrides.next().is_some() {
            return Err(BAD.into());
        }
        let doc = Document::parse(book).map_err(err)?;
        let root = doc.root_element();
        if let Some(calc) = optional(root, "calcPr")? {
            if let Some(full) = calc.attribute_node("fullCalcOnLoad") {
                book.replace_range(full.range_value(), "1");
            } else {
                let start = calc.range().start;
                let offset = book[calc.range()]
                    .find([' ', '\t', '\n', '\r', '/', '>'])
                    .ok_or(BAD)?;
                book.insert_str(start + offset, " fullCalcOnLoad=\"1\"");
            }
        } else {
            let after_calc = [
                "oleSize",
                "customWorkbookViews",
                "pivotCaches",
                "smartTagPr",
                "smartTagTypes",
                "webPublishing",
                "fileRecoveryPr",
                "webPublishObjects",
                "extLst",
            ];
            let follows = |n: &Node| {
                n.tag_name().namespace() == Some(MAIN) && after_calc.contains(&n.tag_name().name())
            };
            // A wrapped successor makes the insertion boundary uncertain.
            let mut at = end(root)?;
            for child in root.children().filter(Node::is_element) {
                if follows(&child) {
                    at = child.range().start;
                    break;
                }
                if child.tag_name().namespace() != Some(MAIN)
                    && child.descendants().any(|n| follows(&n))
                {
                    return Err(BAD.into());
                }
            }
            book.insert_str(
                at,
                &format!("<calcPr xmlns=\"{MAIN}\" fullCalcOnLoad=\"1\"/>"),
            );
        }
        Ok(())
    }

    fn merge(&mut self, new: Self, base: &str, dir: &Path) -> Result<()> {
        let old = self.sheets()?;
        let fresh = new.sheets()?;
        let mut ids: HashSet<_> = old.iter().map(|s| s.id).collect();
        let mut workbook = self.text(BOOK)?.to_owned();
        let mut rels = self.text(RELS)?.to_owned();
        let mut types = self.text(TYPES)?.to_owned();
        let (styles, map) = merge_styles(self, new.text(STYLES)?)?;
        self.set(STYLES, styles);
        let strings = if new.parts.iter().any(|(k, _)| k == "xl/sharedStrings.xml") {
            let doc = new.xml("xl/sharedStrings.xml", MAIN, "sst")?;
            doc.root_element()
                .children()
                .filter(|n| n.has_tag_name((MAIN, "si")))
                .map(|n| {
                    n.children()
                        .map(|c| &doc.input_text()[c.range()])
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        for (index, s) in fresh.iter().enumerate() {
            let key = sheet_key(&s.name);
            let existing = old.iter().find(|o| sheet_key(&o.name) == key);
            if index == 0 {
                self.reconcile_strings(&old, existing.map(|s| s.path.as_str()), dir)?;
            }
            let properties = existing
                .map(|o| self.properties.get(&o.path).ok_or(BAD))
                .transpose()?;
            let mut xml = adapt(
                &new.xml(&s.path, MAIN, "worksheet")?,
                &map,
                &strings,
                properties,
            )?;
            if index == 0 && s.name != base {
                return Err(BAD.into());
            }
            if let Some(existing) = existing {
                if index != 0 || existing.kind != "worksheet" {
                    return Err(BAD.into());
                }
                if let Some(code) = properties.and_then(|p| p.code.as_deref()) {
                    let doc = Document::parse(&xml).map_err(err)?;
                    let root = doc.root_element();
                    let at = root.first_element_child().ok_or(BAD)?.range().start;
                    if optional(root, "sheetPr")?.is_some() {
                        return Err(BAD.into());
                    }
                    xml.insert_str(at, &format!("<sheetPr codeName=\"{}\"/>", escaped(code)));
                }
                self.remove_relationships(&existing.path, &mut types)?;
                self.set(&existing.path, xml);
                workbook.replace_range(existing.name_range.clone(), &escaped(&s.name));
                self.recalculate(&mut workbook, &mut rels, &mut types)?;
                continue;
            }
            let mut occupied: HashSet<_> = self
                .parts
                .iter()
                .map(|(k, _)| k)
                .chain(self.pending.keys())
                .map(|k| k.to_ascii_lowercase())
                .collect();
            let ct = Document::parse(&types).map_err(err)?;
            for n in ct
                .root_element()
                .children()
                .filter(|n| n.has_tag_name((CT, "Override")))
            {
                occupied.insert(
                    attr(n, "PartName")?
                        .trim_start_matches('/')
                        .to_ascii_lowercase(),
                );
            }
            let path = (1..)
                .map(|i| format!("xl/worksheets/sheet{i}.xml"))
                .find(|p| {
                    !occupied.contains(p)
                        && !occupied.contains(&relationships(p).expect("worksheet path"))
                })
                .ok_or(BAD)?;
            let rd = Document::parse(&rels).map_err(err)?;
            let rid = (1..)
                .map(|i| format!("rId{i}"))
                .find(|id| {
                    !rd.root_element()
                        .children()
                        .any(|n| n.attribute("Id") == Some(id))
                })
                .ok_or(BAD)?;
            let id = (1..=u32::MAX).find(|i| ids.insert(*i)).ok_or(BAD)?;
            let wd = Document::parse(&workbook).map_err(err)?;
            let list = optional(wd.root_element(), "sheets")?.ok_or(BAD)?;
            let at = end(list)?;
            let ra = end(rd.root_element())?;
            let ta = end(ct.root_element())?;
            workbook.insert_str(at,&format!("<sheet xmlns=\"{MAIN}\" xmlns:r=\"{REL}\" name=\"{}\" sheetId=\"{id}\" r:id=\"{rid}\"/>",escaped(&s.name)));
            rels.insert_str(ra,&format!("<Relationship xmlns=\"{PKG}\" Id=\"{rid}\" Type=\"{REL}/worksheet\" Target=\"{}\"/>",&path[3..]));
            types.insert_str(
                ta,
                &format!(
                    "<Override xmlns=\"{CT}\" PartName=\"/{path}\" ContentType=\"{WORKSHEET}\"/>"
                ),
            );
            self.set(&path, xml);
        }
        self.set(BOOK, workbook);
        self.set(RELS, rels);
        self.set(TYPES, types);
        self.sheets()?;
        self.xml(STYLES, MAIN, "styleSheet")?;
        Ok(())
    }
}

fn internal(n: Node) -> bool {
    matches!(n.attribute("TargetMode"), None | Some("Internal"))
}

fn end(n: Node) -> Result<usize> {
    n.last_child()
        .map(|c| c.range().end)
        .ok_or_else(|| BAD.into())
}

fn number(n: Node, name: &str) -> Result<u32> {
    attr(n, name)?.parse().map_err(err)
}

fn extend(xml: &mut String, n: Node, added: &str, count: usize) -> Result<()> {
    if added.is_empty() {
        return Ok(());
    }
    if let Some(last) = n.last_child() {
        xml.insert_str(last.range().end, added);
    } else {
        let text = &xml[n.range()];
        if text.ends_with("/>") {
            let name = text[1..]
                .split([' ', '\n', '\r', '\t', '/'])
                .next()
                .ok_or(BAD)?;
            xml.replace_range(
                n.range().end - 2..n.range().end,
                &format!(">{added}</{name}>"),
            );
        } else {
            let at = n.range().start + text.rfind("</").ok_or(BAD)?;
            xml.insert_str(at, added);
        }
    }
    if let Some(a) = n.attribute_node("count") {
        xml.replace_range(a.range_value(), &count.to_string());
    }
    Ok(())
}

fn merge_styles(old: &Package, new: &str) -> Result<(String, Vec<usize>)> {
    let doc = old.xml(STYLES, MAIN, "styleSheet")?;
    let root = doc.root_element();
    let collections = [
        ("numFmts", "numFmt"),
        ("fonts", "font"),
        ("fills", "fill"),
        ("borders", "border"),
        ("cellStyleXfs", "xf"),
        ("cellXfs", "xf"),
        ("cellStyles", "cellStyle"),
        ("dxfs", "dxf"),
    ];
    require_direct(root, MAIN, &collections.map(|(name, _)| name))?;
    for (collection, record) in collections {
        for list in root
            .children()
            .filter(|n| n.has_tag_name((MAIN, collection)))
        {
            require_direct(list, MAIN, &[record])?;
        }
    }
    let fresh = Document::parse(new).map_err(err)?;
    let incoming = fresh.root_element();
    let mut xml = doc.input_text().to_owned();
    let mut used = HashSet::new();
    for n in root.descendants().filter(|n| n.has_attribute("numFmtId")) {
        used.insert(number(n, "numFmtId")?);
    }
    let mut codes = HashMap::new();
    let mut ids = HashSet::new();
    let formats = optional(root, "numFmts")?;
    if let Some(list) = formats {
        for n in list.children().filter(|n| n.has_tag_name((MAIN, "numFmt"))) {
            let id = number(n, "numFmtId")?;
            if !ids.insert(id) {
                return Err(BAD.into());
            }
            codes.insert(attr(n, "formatCode")?, id);
        }
    }
    let mut converted = HashMap::new();
    let mut added = String::new();
    if let Some(list) = optional(incoming, "numFmts")? {
        for n in list.children().filter(|n| n.has_tag_name((MAIN, "numFmt"))) {
            let code = attr(n, "formatCode")?;
            let id = if let Some(id) = codes.get(code) {
                *id
            } else {
                let id = (164..=u32::MAX).find(|i| used.insert(*i)).ok_or(BAD)?;
                ids.insert(id);
                added.push_str(&format!(
                    "<numFmt xmlns=\"{MAIN}\" numFmtId=\"{id}\" formatCode=\"{}\"/>",
                    escaped(code)
                ));
                id
            };
            converted.insert(number(n, "numFmtId")?, id);
        }
    }
    let cells = optional(root, "cellXfs")?.ok_or(BAD)?;
    let mut count = cells
        .children()
        .filter(|n| n.has_tag_name((MAIN, "xf")))
        .count();
    if count == 0 || formats.is_some_and(|f| f.range().end > cells.range().start) {
        return Err(BAD.into());
    }
    let mut map = vec![0];
    let mut xfs = String::new();
    let source = optional(incoming, "cellXfs")?.ok_or(BAD)?;
    for xf in source
        .children()
        .filter(|n| n.has_tag_name((MAIN, "xf")))
        .skip(1)
    {
        let key = number(xf, "numFmtId")?;
        let id = if key < 164 {
            key
        } else {
            *converted.get(&key).ok_or(BAD)?
        };
        if let Some(index) = cells
            .children()
            .filter(|n| n.has_tag_name((MAIN, "xf")))
            .position(|n| {
                n.attribute("numFmtId") == Some(&id.to_string())
                    && n.attribute("applyNumberFormat") == Some("1")
                    && ["fontId", "fillId", "borderId", "xfId"]
                        .iter()
                        .all(|k| n.attribute(*k) == Some("0"))
                    && n.attributes().len() == 6
                    && !n.has_children()
            })
        {
            map.push(index);
        } else {
            xfs.push_str(&format!("<xf xmlns=\"{MAIN}\" numFmtId=\"{id}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>"));
            map.push(count);
            count += 1;
        }
    }
    extend(&mut xml, cells, &xfs, count)?;
    if let Some(list) = formats {
        extend(&mut xml, list, &added, ids.len())?;
    } else if !added.is_empty() {
        let at = root.first_element_child().ok_or(BAD)?.range().start;
        xml.insert_str(
            at,
            &format!(
                "<numFmts xmlns=\"{MAIN}\" count=\"{}\">{added}</numFmts>",
                ids.len()
            ),
        );
    }
    Ok((xml, map))
}

fn adapt(
    doc: &Document,
    map: &[usize],
    strings: &[String],
    properties: Option<&SheetProperties>,
) -> Result<String> {
    let text = doc.input_text();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut replace = |range: std::ops::Range<usize>, value: &str| -> Result<()> {
        out.push_str(text.get(at..range.start).ok_or(BAD)?);
        out.push_str(value);
        at = range.end;
        Ok(())
    };
    for n in doc.descendants() {
        if n.has_tag_name((MAIN, "sheetViews")) {
            let mut views = String::from("<sheetViews>");
            if let Some(p) = properties.filter(|p| !p.views.is_empty()) {
                for (id, selected) in &p.views {
                    views.push_str(&format!(
                        "<sheetView workbookViewId=\"{id}\" tabSelected=\"{}\"/>",
                        u8::from(*selected)
                    ));
                }
                views.push_str("</sheetViews>");
                replace(n.range(), &views)?;
            } else {
                for view in n.children().filter(|v| v.has_tag_name((MAIN, "sheetView"))) {
                    if let Some(a) = view.attribute_node("tabSelected") {
                        replace(a.range_value(), "0")?;
                    }
                }
            }
        }
        if !n.has_tag_name((MAIN, "c")) {
            continue;
        }
        for a in n.attributes() {
            match a.name() {
                "s" => replace(
                    a.range_value(),
                    &map.get(number(n, "s")? as usize).ok_or(BAD)?.to_string(),
                )?,
                "t" if a.value() == "s" => replace(a.range_value(), "inlineStr")?,
                _ => (),
            }
        }
        if n.attribute("t") == Some("s") {
            let v = optional(n, "v")?.ok_or(BAD)?;
            let index = v.text().ok_or(BAD)?.parse::<usize>().map_err(err)?;
            replace(
                v.range(),
                &format!("<is>{}</is>", strings.get(index).ok_or(BAD)?),
            )?;
        }
    }
    out.push_str(&text[at..]);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_xlsxwriter::Workbook;

    fn book(names: &[&str]) -> Vec<u8> {
        let mut book = Workbook::new();
        for name in names {
            let sheet = book.add_worksheet();
            sheet.set_name(*name).unwrap();
            sheet.write_formula(0, 0, "=17+4").unwrap();
        }
        book.save_to_buffer().unwrap()
    }

    #[test]
    fn only_the_requested_sheet_can_be_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("archive.xlsx");
        let bytes = book(&["Tide", "tide (2)", "TIDE (4)"]);
        fs::write(&path, &bytes).unwrap();
        let dest = Destination::open(&path).unwrap();
        let mut names = Names::new("tide", Some(&dest));
        let mut skipped = vec![];
        let chosen: Vec<_> = (0..3)
            .map(|_| names.next(|s| skipped.push(s.to_string())))
            .collect();
        assert_eq!(chosen, ["tide", "tide (3)", "tide (5)"]);
        assert_eq!(skipped, ["tide (2)", "tide (4)"]);
        assert!(dest.save(book(&["tide", "Tide (2)"]), "tide").is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn worksheet_case_matching_keeps_distinct_names_and_skips_taken_suffixes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ports.xlsx");
        fs::write(&path, book(&["ΟΣ", "ος (2)", "SS"])).unwrap();
        let dest = Destination::open(&path).unwrap();
        let mut names = Names::new("οσ", Some(&dest));
        assert_eq!(names.next(|_| panic!()), "οσ");
        let mut skipped = vec![];
        assert_eq!(names.next(|s| skipped.push(s.to_string())), "οσ (3)");
        assert_eq!(skipped, ["οσ (2)"]);
        dest.save(book(&["οσ", "οσ (3)"]), "οσ").unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["ß"]), "ß")
            .unwrap();
        let mut p = Package::read(&fs::read(&path).unwrap()).unwrap();
        let names: Vec<_> = p.sheets().unwrap().into_iter().map(|s| s.name).collect();
        assert_eq!(names, ["οσ", "ος (2)", "SS", "οσ (3)", "ß"]);
        let duplicate = p.text(BOOK).unwrap().replace("ος (2)", "ος");
        p.set(BOOK, duplicate);
        assert_invalid_sheet(&p, "ος");
    }

    #[test]
    fn replacing_a_locked_workbook_keeps_an_open_reader_on_the_original() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("harbor.xlsx");
        let original = book(&["Pier"]);
        fs::write(&path, &original).unwrap();
        let mut reader = File::open(&path).unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["Dock"]), "Dock")
            .unwrap();
        let mut old = Vec::new();
        reader.read_to_end(&mut old).unwrap();
        assert_eq!(old, original);
        let p = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(p.sheets().unwrap().len(), 2);
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
            assert_eq!(
                path.metadata().unwrap().file_attributes() & FILE_ATTRIBUTE_TEMPORARY,
                0
            );
        }
    }

    #[test]
    fn failed_staging_and_other_writers_keep_the_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("station.xlsx");
        let next = || book(&["New"]);
        let missing = Destination::open(&path).unwrap();
        let bytes = book(&["Original"]);
        fs::write(&path, &bytes).unwrap();
        assert!(missing.save(next(), "New").is_err());
        let mut dest = Destination::open(&path).unwrap();
        assert!(Destination::open(&path).is_err());
        dest.target = path.join("not-a-directory");
        assert!(dest.save(next(), "New").is_err());
        assert_eq!(fs::read(&path).unwrap(), bytes);
        let dest = Destination::open(&path).unwrap();
        let other = dir.path().join("other.xlsx");
        fs::write(&other, b"another writer").unwrap();
        // Move the open file aside before installing its substitute on Windows.
        let moved = dir.path().join("moved.xlsx");
        fs::rename(&path, &moved).unwrap();
        fs::rename(other, &path).unwrap();
        assert!(dest.save(next(), "New").is_err());
        assert_eq!(fs::read(path).unwrap(), b"another writer");
        fs::remove_file(moved).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn malformed_or_aliased_sheet_links_never_reach_the_destination() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("broken.xlsx");
        for (part, from, to) in [
            (BOOK, "r:id=\"rId2\"", "r:id=\"rId1\""),
            (BOOK, "sheetId=\"2\"", "sheetId=\"1\""),
            (BOOK, "name=\"Pier\"", "name=\"dock\""),
            (BOOK, "</sheets>", "</broken>"),
            (RELS, "Id=\"rId2\"", "Id=\"rId1\""),
            (RELS, "worksheets/sheet2.xml", "/xl/worksheets/./sheet1.xml"),
            (RELS, "worksheets/sheet2.xml", "styles.xml"),
            (RELS, "worksheets/sheet2.xml", "worksheets/absent.xml"),
            (
                RELS,
                "Target=\"worksheets/sheet2.xml\"",
                "TargetMode=\"External\" Target=\"worksheets/sheet2.xml\"",
            ),
            (STYLES, "</styleSheet>", "</broken>"),
        ] {
            let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
            let changed = p.text(part).unwrap().replace(from, to);
            assert_ne!(changed, p.text(part).unwrap());
            p.set(part, changed);
            let bytes = crate::office::zip(&p.parts).unwrap();
            fs::write(&path, &bytes).unwrap();
            let result = Destination::open(&path).and_then(|d| d.save(book(&["Pier"]), "Pier"));
            assert!(result.is_err(), "{from}");
            assert_eq!(fs::read(&path).unwrap(), bytes);
        }
    }

    #[test]
    fn local_prefixes_macros_and_calendar_survive_a_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("weather.xlsx");
        let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
        let xml = p
            .text(BOOK)
            .unwrap()
            .replace(
                "<workbookPr ",
                "<workbookPr date1904='true' codeName='Weather' ",
            )
            .replace("<sheets>", &format!("<m:sheets xmlns:m='{MAIN}'>"))
            .replace("</sheets>", "</m:sheets>")
            .replace("r:id=", &format!("xmlns:l='{REL}' l:id="))
            .replace("name=\"Pier\"", "name='P&#105;er'");
        p.set(BOOK, xml);
        let first = "xl/worksheets/sheet1.xml";
        let second = "xl/worksheets/sheet2.xml";
        let original = p
            .text(first)
            .unwrap()
            .replace("</worksheet>", "<drawing r:id='map'/></worksheet>");
        assert!(original.contains("17+4"));
        p.set(first, original.clone());
        let rels = relationships(first).unwrap();
        let drawing = format!(
            "<Relationships xmlns='{PKG}'><Relationship Id='map' Type='{REL}/drawing' Target='../drawings/map.xml'/></Relationships>"
        );
        p.set(&rels, drawing.clone());
        p.set("xl/drawings/map.xml", "<map/>".into());
        p.set(
            second,
            p.text(second)
                .unwrap()
                .replace("<dimension ", "<sheetPr codeName='Gauge'/><dimension "),
        );
        p.set(RELS,p.text(RELS).unwrap().replace("</Relationships>","<Relationship Id='macro' Type='http://schemas.microsoft.com/office/2006/relationships/vbaProject' Target='vbaProject.bin'/></Relationships>"));
        p.parts.push(("xl/vbaProject.bin".into(), vec![0, 255, 1]));
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        let mut session = crate::session::Session::default();
        session.run("DATA LIST LIST /stamp (ADATE10) elapsed (F6).\nBEGIN DATA\n01/02/2020 21600\nEND DATA.\nFORMATS elapsed (TIME8).",None).unwrap();
        let syntax = format!(
            "SAVE TRANSLATE OUTFILE='{}' /APPEND /EXCELOPTIONS SHEET='pier'.",
            path.display()
        );
        session.check(&syntax, None).unwrap();
        assert_eq!(fs::read(&path).unwrap(), bytes);
        session.run(&syntax, None).unwrap();
        session
            .run(&syntax.replace("'pier'", "'Delta'"), None)
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(out.text(first).unwrap(), original);
        assert_eq!(out.text(&rels).unwrap(), drawing);
        assert_eq!(out.text("xl/drawings/map.xml").unwrap(), "<map/>");
        assert!(
            out.parts
                .contains(&("xl/vbaProject.bin".into(), vec![0, 255, 1]))
        );
        assert!(out.text(BOOK).unwrap().contains("codeName='Weather'"));
        assert!(out.text(RELS).unwrap().contains("Id='macro'"));
        assert!(out.text(second).unwrap().contains("codeName=\"Gauge\""));
        let doc = out.xml(second, MAIN, "worksheet").unwrap();
        let values: Vec<_> = doc
            .descendants()
            .filter(|n| n.has_tag_name((MAIN, "v")))
            .map(|n| n.text().unwrap().parse::<f64>().unwrap())
            .collect();
        // 116 years from 1904, including 29 leap days, then one day into January.
        assert_eq!(values, [116.0 * 365.0 + 29.0 + 1.0, 0.25]);
        assert_eq!(out.sheets().unwrap().len(), 3);
    }

    #[test]
    fn same_length_and_timestamp_do_not_identify_a_workbook() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("equal.xlsx");
        let bytes = book(&["Old"]);
        fs::write(&path, &bytes).unwrap();
        let dest = Destination::open(&path).unwrap();
        let other = dir.path().join("other.xlsx");
        fs::write(&other, &bytes).unwrap();
        let modified = path.metadata().unwrap().modified().unwrap();
        File::options()
            .write(true)
            .open(&other)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let moved = dir.path().join("moved.xlsx");
        fs::rename(&path, &moved).unwrap();
        fs::rename(other, &path).unwrap();
        assert_eq!(fs::metadata(moved).unwrap().len(), bytes.len() as u64);
        assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
        assert_eq!(dest.save(book(&["New"]), "New").unwrap_err(), CHANGED);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[cfg(unix)]
    #[test]
    fn dangling_links_create_the_target_and_retargeting_cancels_the_write() {
        let dir = tempfile::tempdir().unwrap();
        let link = dir.path().join("alias.xlsx");
        std::os::unix::fs::symlink("target.xlsx", &link).unwrap();
        let bytes = book(&["Old"]);
        Destination::open(&link)
            .unwrap()
            .save(bytes.clone(), "Old")
            .unwrap();
        assert!(link.is_symlink());
        assert_eq!(fs::read(dir.path().join("target.xlsx")).unwrap(), bytes);
        let dest = Destination::open(&link).unwrap();
        fs::remove_file(&link).unwrap();
        std::os::unix::fs::symlink("missing.xlsx", &link).unwrap();
        assert!(dest.save(book(&["New"]), "New").is_err());
        assert!(!dir.path().join("missing.xlsx").exists());
        assert_eq!(fs::read(dir.path().join("target.xlsx")).unwrap(), bytes);
    }

    #[test]
    fn only_replacement_invalidates_the_calculation_chain() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("formula.xlsx");
        for calc in [
            "",
            "<calcPr calcId='5'/>",
            "<x:calcPr xmlns:x='http://schemas.openxmlformats.org/spreadsheetml/2006/main' fullCalcOnLoad='0'/>",
        ] {
            let mut p = Package::read(&book(&["Data", "Totals"])).unwrap();
            let doc = p.xml(BOOK, MAIN, "workbook").unwrap();
            let range = optional(doc.root_element(), "calcPr")
                .unwrap()
                .unwrap()
                .range();
            let mut xml = p.text(BOOK).unwrap().to_string();
            xml.replace_range(range, calc);
            p.set(BOOK, xml);
            let formula = p.text("xl/worksheets/sheet2.xml").unwrap().to_string();
            let chain = "xl/old-order.xml";
            p.set(
                chain,
                format!("<calcChain xmlns='{MAIN}'><c r='A1' i='1'/></calcChain>"),
            );
            p.set(RELS,p.text(RELS).unwrap().replace("</Relationships>",&format!("<Relationship Type='{REL}/calcChain' Target='/xl/old-order.xml' Id='order'/></Relationships>")));
            p.set(
                TYPES,
                p.text(TYPES).unwrap().replace(
                    "</Types>",
                    &format!("<Override PartName='/{chain}' ContentType='{CHAIN}'/></Types>"),
                ),
            );
            fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
            for name in ["Extra", "data"] {
                Destination::open(&path)
                    .unwrap()
                    .save(book(&[name]), name)
                    .unwrap();
                let out = Package::read(&fs::read(&path).unwrap()).unwrap();
                assert_eq!(out.text("xl/worksheets/sheet2.xml").unwrap(), formula);
                assert_eq!(out.text(chain).is_ok(), name == "Extra");
                assert_eq!(
                    out.text(RELS).unwrap().contains("/calcChain"),
                    name == "Extra"
                );
                assert_eq!(out.text(TYPES).unwrap().contains(CHAIN), name == "Extra");
                if name == "data" {
                    let doc = out.xml(BOOK, MAIN, "workbook").unwrap();
                    let settings = optional(doc.root_element(), "calcPr").unwrap().unwrap();
                    assert_eq!(settings.attribute("fullCalcOnLoad"), Some("1"));
                }
            }
        }
    }

    #[test]
    fn signature_origin_outside_the_usual_directory_is_also_protected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("signed.xlsx");
        let mut p = Package::read(&book(&["Records"])).unwrap();
        let root = "_rels/.rels";
        p.set(root,p.text(root).unwrap().replace("</Relationships>",&format!("<Relationship Id='signed' Type='{PKG}/digital-signature/origin' Target='proof/origin.sigs'/></Relationships>")));
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        assert_eq!(Destination::open(&path).err().unwrap(), SIGNED);
        assert_eq!(fs::read(&path).unwrap(), bytes);
    }

    #[test]
    fn unrelated_parts_stream_and_inconsistent_sizes_fail_without_publication() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("large.xlsx");
        let mut p = Package::read(&book(&["Chart"])).unwrap();
        let media = "xl/media/wide.bin";
        p.parts.push((media.into(), vec![17; 4 * 1024 * 1024]));
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        let dest = Destination::open(&path).unwrap();
        let package = &dest.old.as_ref().unwrap().3;
        assert!(package.pending.contains_key(media));
        assert!(package.pending.contains_key("xl/worksheets/sheet1.xml"));
        assert_eq!(package.parts.len(), 5);
        dest.save(book(&["Series"]), "Series").unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            out.text(media).unwrap().as_bytes(),
            vec![17; 4 * 1024 * 1024]
        );
        for key in [media, STYLES] {
            for size in [1u32, u32::MAX - 1] {
                let mut damaged = bytes.clone();
                let start = damaged
                    .windows(key.len())
                    .rposition(|w| w == key.as_bytes())
                    .unwrap()
                    - 46;
                assert_eq!(&damaged[start..start + 4], b"PK\x01\x02");
                damaged[start + 24..start + 28].copy_from_slice(&size.to_le_bytes());
                fs::write(&path, &damaged).unwrap();
                assert!(
                    Destination::open(&path)
                        .and_then(|d| d.save(book(&["Next"]), "Next"))
                        .is_err()
                );
                assert_eq!(fs::read(&path).unwrap(), damaged);
            }
        }
    }

    #[test]
    fn discarded_relationships_must_be_well_formed_and_intact() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("archive.xlsx");
        let key = "XL/WorkSheets/_rels/SHEET1.xml.rels";
        let valid = format!(
            "<p:Relationships xmlns:p='{PKG}'><p:Relationship Id='a' Type='{REL}/hyperlink' Target='https://example.org/' TargetMode='External'/></p:Relationships>"
        );
        for (xml, corrupt) in [
            (valid.clone(), Some(16)),
            (valid.clone(), Some(24)),
            (valid.replace(PKG, "urn:wrong"), None),
            (valid.replace("</p:Relationships>", ""), None),
            (valid.replace("p:Relationship ", "Relationship "), None),
            (valid.replace("Id='a'", ""), None),
        ] {
            let mut p = Package::read(&book(&["Dock", "Spare"])).unwrap();
            p.set(key, xml);
            let mut bytes = crate::office::zip(&p.parts).unwrap();
            if let Some(offset) = corrupt {
                let header = bytes
                    .windows(key.len())
                    .rposition(|w| w == key.as_bytes())
                    .unwrap()
                    - 46;
                assert_eq!(&bytes[header..header + 4], b"PK\x01\x02");
                bytes[header + offset] ^= 1;
            }
            fs::write(&path, &bytes).unwrap();
            let stamp = path.metadata().unwrap().modified().unwrap();
            assert!(
                Destination::open(&path)
                    .and_then(|d| d.save(book(&["Dock"]), "Dock"))
                    .is_err()
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(path.metadata().unwrap().modified().unwrap(), stamp);
            assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
        }
        let mut p = Package::read(&book(&["Dock"])).unwrap();
        p.set(key, valid);
        let mime = "application/vnd.openxmlformats-package.relationships+xml";
        let keep = format!("<Override PartName='/{RELS}' ContentType='{mime}'/>");
        let drop = format!(
            "<Override PartName='/xl/worksheets/_rels/sheet1.XML.RELS' ContentType='{mime}'/>"
        );
        let expected = p
            .text(TYPES)
            .unwrap()
            .replace("</Types>", &format!("{keep}</Types>"));
        p.set(
            TYPES,
            expected.replace("</Types>", &format!("{drop}</Types>")),
        );
        fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["Dock"]), "Dock")
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert!(out.text(key).is_err());
        assert_eq!(out.text(TYPES).unwrap(), expected);
    }

    #[test]
    fn escaped_namespace_uris_keep_live_strings_during_compaction() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("channels.xlsx");
        let mut workbook = Workbook::new();
        for (name, value) in [("Dock", "discard"), ("Pier", "retain")] {
            let sheet = workbook.add_worksheet();
            sheet.set_name(name).unwrap();
            sheet.write_string(0, 0, value).unwrap();
        }
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        let decimal = MAIN.replace("main", "ma&#105;n");
        let hex = MAIN.replace("main", "ma&#x69;n");
        let sheet = "xl/worksheets/sheet2.xml";
        let strings = "xl/sharedStrings.xml";
        let xml = format!(
            "<worksheet xmlns='{MAIN}' xmlns:q='urn:other'><sheetData xmlns='{decimal}'><row>\
             <c t='s'><v>1</v></c><q:c xmlns:q='{hex}' t='s'><q:v>1</q:v></q:c>\
             </row></sheetData></worksheet>"
        );
        p.set(sheet, xml.clone());
        let live = format!("<q:si xmlns:q='{decimal}'><q:t>retain</q:t></q:si>");
        for (uri, item) in [
            (MAIN, "<si><t>retain</t></si>"),
            (hex.as_str(), live.as_str()),
        ] {
            p.set(
                strings,
                format!(
                    "<sst xmlns='{uri}' count='3' uniqueCount='2'><si><t>discard</t></si>{item}</sst>"
                ),
            );
            fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
            Destination::open(&path)
                .unwrap()
                .save(book(&["Dock"]), "Dock")
                .unwrap();
            let out = Package::read(&fs::read(&path).unwrap()).unwrap();
            assert_eq!(out.text(sheet).unwrap(), xml.replace(">1<", ">0<"));
            assert_eq!(
                out.text(strings).unwrap(),
                format!("<sst xmlns='{uri}' count='2' uniqueCount='1'>{item}</sst>")
            );
        }
    }

    #[test]
    fn dialog_sheet_strings_are_validated_and_remapped() {
        let mut workbook = Workbook::new();
        for (name, value) in [("Dock", "discard"), ("Pier", "retain")] {
            let sheet = workbook.add_worksheet();
            sheet.set_name(name).unwrap();
            sheet.write_string(0, 0, value).unwrap();
        }
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        let key = "xl/worksheets/sheet2.xml";
        for (part, attr, target, kind, value) in [
            (
                RELS,
                "Target",
                "worksheets/sheet2.xml",
                "Type",
                format!("{REL}/dialogsheet"),
            ),
            (
                TYPES,
                "PartName",
                "/xl/worksheets/sheet2.xml",
                "ContentType",
                WORKSHEET.replace(".worksheet+", ".dialogsheet+"),
            ),
        ] {
            let mut xml = p.text(part).unwrap().to_owned();
            let doc = Document::parse(&xml).unwrap();
            let node = doc
                .descendants()
                .find(|n| n.attribute(attr) == Some(target))
                .unwrap();
            xml.replace_range(node.attribute_node(kind).unwrap().range_value(), &value);
            p.set(part, xml);
        }
        let dialog = format!(
            "<dialogsheet xmlns='{MAIN}'><sheetData><row><c t='s'><v>1</v></c></row></sheetData></dialogsheet>"
        );
        p.set(key, dialog.replace("<v>1", "<v>2"));
        assert_invalid_sheet(&p, "invalid dialog index");
        p.set(key, dialog.clone());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("dialog.xlsx");
        fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["Dock"]), "Dock")
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(out.text(key).unwrap(), dialog.replace("<v>1", "<v>0"));
        let table = out.xml("xl/sharedStrings.xml", MAIN, "sst").unwrap();
        assert_eq!(table.root_element().attribute("count"), Some("1"));
        assert_eq!(table.root_element().attribute("uniqueCount"), Some("1"));
        assert_eq!(
            table
                .descendants()
                .find(|n| n.has_tag_name((MAIN, "t")))
                .unwrap()
                .text(),
            Some("retain")
        );
    }

    #[test]
    fn replacement_removes_private_text_and_keeps_shared_and_rich_strings() {
        use calamine::{Data, Reader};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("strings.xlsx");
        let mut workbook = Workbook::new();
        for (name, values) in [
            ("Old", vec!["private note", "public", "private note"]),
            ("Keep", vec!["public", "rich", "public"]),
            ("Also", vec!["rich", "public"]),
        ] {
            let sheet = workbook.add_worksheet();
            sheet.set_name(name).unwrap();
            for (row, value) in values.iter().enumerate() {
                sheet.write_string(row as u32, 0, *value).unwrap();
            }
        }
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        let key = "xl/sharedStrings.xml";
        let rich = "<r><rPr><b/></rPr><t>Amber</t></r><r><t xml:space='preserve'> bay</t></r>";
        let text = p.text(key).unwrap().replace("<t>rich</t>", rich);
        let text = format!("\u{feff}{text}")
            .replace("<si>", &format!("<q:si xmlns:q='{MAIN}'>"))
            .replace("</si>", "</q:si>");
        assert!(text.contains("private note"));
        p.set(key, text);
        let survivor = "xl/worksheets/sheet2.xml";
        let original = p.text(survivor).unwrap().to_string();
        p.set(survivor, original.replace("<v>2</v>", "<v>92</v>"));
        let damaged = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &damaged).unwrap();
        assert!(
            Destination::open(&path)
                .and_then(|d| d.save(book(&["Old"]), "Old"))
                .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), damaged);
        p.set(survivor, original);
        fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["Old"]), "Old")
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        let doc = out.xml(key, MAIN, "sst").unwrap();
        assert_eq!(doc.root_element().attribute("count"), Some("5"));
        assert_eq!(doc.root_element().attribute("uniqueCount"), Some("2"));
        assert!(out.text(key).unwrap().contains(rich));
        assert!(!out.text(key).unwrap().contains("private note"));
        let mut result: calamine::Xlsx<_> = calamine::open_workbook(&path).unwrap();
        for (name, values) in [
            ("Keep", vec!["public", "Amber bay", "public"]),
            ("Also", vec!["Amber bay", "public"]),
        ] {
            let cells = result.worksheet_range(name).unwrap();
            for (row, value) in values.iter().enumerate() {
                assert_eq!(
                    cells.get_value((row as u32, 0)),
                    Some(&Data::String(value.to_string()))
                );
            }
        }
        drop(result);
        for name in ["Keep", "Also"] {
            Destination::open(&path)
                .unwrap()
                .save(book(&[name]), name)
                .unwrap();
        }
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        let doc = out.xml(key, MAIN, "sst").unwrap();
        assert_eq!(doc.root_element().attribute("count"), Some("0"));
        assert_eq!(doc.root_element().attribute("uniqueCount"), Some("0"));
        assert!(
            !doc.root_element()
                .children()
                .any(|n| n.has_tag_name((MAIN, "si")))
        );
    }

    fn assert_invalid_sheet(p: &Package, bad: &str) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("original.xlsx");
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        let modified = path.metadata().unwrap().modified().unwrap();
        for name in ["Dock", "Pier", "New"] {
            assert!(
                Destination::open(&path)
                    .and_then(|d| d.save(book(&[name]), name))
                    .is_err(),
                "{bad} with {name}"
            );
            assert_eq!(fs::read(&path).unwrap(), bytes);
            assert_eq!(path.metadata().unwrap().modified().unwrap(), modified);
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn duplicate_default_types_leave_the_workbook_untouched() {
        for extension in ["rels", "ReLs", "XML"] {
            let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
            let extra = format!(
                "<Default Extension='{extension}' ContentType='application/octet-stream'/>"
            );
            let xml = p
                .text(TYPES)
                .unwrap()
                .replace("</Types>", &format!("{extra}</Types>"));
            p.set(TYPES, xml);
            assert_invalid_sheet(&p, extension);
        }
    }

    #[test]
    fn wrapped_package_indexes_leave_the_workbook_untouched() {
        let sheet = "xl/worksheets/sheet1.xml";
        for (part, before, record) in [
            (BOOK, "workbookPr", "<workbookPr date1904='1'/>"),
            (BOOK, "calcPr", "<calcPr fullCalcOnLoad='0'/>"),
            (STYLES, "</cellXfs>", "<xf numFmtId='14'/>"),
            (STYLES, "</cellStyleXfs>", "<xf numFmtId='0'/>"),
            (STYLES, "</fonts>", "<font/>"),
            (
                STYLES,
                "</styleSheet>",
                "<numFmts><numFmt numFmtId='199' formatCode='0.00'/></numFmts>",
            ),
            (
                TYPES,
                "</Types>",
                "<Override PartName='/xl/extra.xml' ContentType='application/xml'/>",
            ),
            (
                TYPES,
                "</Types>",
                "<Default Extension='bin' ContentType='application/octet-stream'/>",
            ),
            (
                RELS,
                "</Relationships>",
                "<Relationship Id='extra' Type='urn:custom' Target='extra.xml'/>",
            ),
            (
                "_rels/.rels",
                "</Relationships>",
                "<Relationship Id='extra' Type='urn:custom' Target='extra.xml'/>",
            ),
            (sheet, "</worksheet>", "<sheetPr codeName='Previous'/>"),
            (sheet, "</sheetViews>", "<sheetView workbookViewId='0'/>"),
        ] {
            let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
            let wrapped = format!(
                "<mc:AlternateContent xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' xmlns:f='urn:feature'>\
                 <mc:Choice Requires='f'>{record}</mc:Choice><mc:Fallback/></mc:AlternateContent>"
            );
            let mut xml = p.text(part).unwrap().to_owned();
            if part == BOOK {
                let doc = Document::parse(&xml).unwrap();
                let node = optional(doc.root_element(), before).unwrap().unwrap();
                xml.replace_range(node.range(), &wrapped);
            } else {
                xml.insert_str(xml.find(before).unwrap(), &wrapped);
            }
            assert_ne!(xml, p.text(part).unwrap());
            p.set(part, xml);
            assert_invalid_sheet(&p, record);
        }
    }

    #[test]
    fn wrapped_calc_successor_blocks_ambiguous_insertion() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.xlsx");
        let mut p = Package::read(&book(&["Dock"])).unwrap();
        let mut xml = p.text(BOOK).unwrap().to_owned();
        let doc = Document::parse(&xml).unwrap();
        let calc = optional(doc.root_element(), "calcPr").unwrap().unwrap();
        xml.replace_range(calc.range(), "<mc:AlternateContent xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006' xmlns:f='urn:feature'><mc:Choice Requires='f'><fileRecoveryPr autoRecover='1'/></mc:Choice></mc:AlternateContent>");
        p.set(BOOK, xml);
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        let dest = Destination::open(&path).unwrap();
        assert!(dest.save(book(&["Dock"]), "Dock").is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn unrelated_style_extensions_survive_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("extensions.xlsx");
        let mut p = Package::read(&book(&["Dock"])).unwrap();
        let extension = "<extLst><ext uri='urn:local'><f:cellXfs xmlns:f='urn:other'><f:xf/></f:cellXfs></ext></extLst>";
        let xml = p
            .text(STYLES)
            .unwrap()
            .replace("</styleSheet>", &format!("{extension}</styleSheet>"));
        p.set(STYLES, xml);
        fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
        Destination::open(&path)
            .unwrap()
            .save(book(&["Dock"]), "Dock")
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert!(out.text(STYLES).unwrap().contains(extension));
    }

    #[test]
    fn wrapped_shared_strings_leave_the_workbook_untouched() {
        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.set_name("Dock").unwrap();
        sheet.write_string(0, 0, "amber").unwrap();
        workbook.add_worksheet().set_name("Pier").unwrap();
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        for item in ["<si><t>hidden</t></si>", "<q:si/>"] {
            p.set("xl/sharedStrings.xml", format!(
                "<sst xmlns='{MAIN}' xmlns:q='{MAIN}' xmlns:mc='http://schemas.openxmlformats.org/markup-compatibility/2006'>\
                <mc:AlternateContent><mc:Choice Requires='q'>{item}</mc:Choice></mc:AlternateContent>\
                <si><t>amber</t></si></sst>"
            ));
            assert_invalid_sheet(&p, item);
        }
    }

    #[test]
    fn unclaimed_or_wrapped_sheet_records_leave_the_workbook_untouched() {
        let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
        let links = p.text(RELS).unwrap().to_owned();
        for kind in ["worksheet", "chartsheet", "dialogsheet"] {
            let link = format!("<Relationship Id='extra' Type='{REL}/{kind}' Target='extra.xml'/>");
            for record in [link.clone(), format!("<wrapper>{link}</wrapper>")] {
                p.set(
                    RELS,
                    links.replace("</Relationships>", &format!("{record}</Relationships>")),
                );
                assert_invalid_sheet(&p, &record);
            }
        }
        p.set(RELS, links);
        let wrapped = "<wrapper><sheet name='Other' sheetId='3' r:id='rId1'/></wrapper>";
        p.set(
            BOOK,
            p.text(BOOK)
                .unwrap()
                .replace("</sheets>", &format!("{wrapped}</sheets>")),
        );
        assert_invalid_sheet(&p, wrapped);
    }

    #[test]
    fn shared_cells_require_one_direct_index_before_publication() {
        let valid = format!(
            "<row xmlns='{MAIN}'><c/><c t='s'><v>&#48;</v></c><c t='s'><v><![CDATA[1]]></v></c></row>"
        );
        let mut indices = Vec::new();
        shared_cells(valid.as_bytes(), std::io::sink(), |index| {
            indices.push(index);
            Ok(None)
        })
        .unwrap();
        assert_eq!(indices, [0, 1]);

        let mut workbook = Workbook::new();
        let sheet = workbook.add_worksheet();
        sheet.set_name("Dock").unwrap();
        sheet.write_string(0, 0, "amber").unwrap();
        workbook.add_worksheet().set_name("Pier").unwrap();
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        for bad in [
            "<c t='s'/>",
            "<c t='s'></c>",
            "<c t='s'><v/></c>",
            "<c t='s'><v> </v></c>",
            "<c t='s'><v>0</v><v>0</v></c>",
            "<c t='s'><v>0</v><v/></c>",
            "<c t='s'><v>0</v><x><v>0</v></x></c>",
            "<c t='s'><v>0<x/></v></c>",
            "<c t='s'><c t='s'><v>0</v></c></c>",
            "<c><c t='s'><v>0</v></c></c>",
            "<c t='s'><v><![CDATA[&#48;]]></v></c>",
        ] {
            p.set(
                "xl/worksheets/sheet1.xml",
                format!(
                    "<worksheet xmlns='{MAIN}'><sheetData><row>{bad}</row></sheetData></worksheet>"
                ),
            );
            assert_invalid_sheet(&p, bad);
        }
    }

    #[test]
    fn unresolved_names_and_missing_string_tables_leave_the_workbook_untouched() {
        for bad in [
            "<sheetData><row><c><v>&unknown;</v></c></row></sheetData>",
            "<extLst label='before &unknown; after'/>",
            "<extLst label='&unknown;'></extLst>",
            "<unbound:flag/>",
            "<unbound:flag></unbound:flag>",
            "<extLst unbound:flag='1'/>",
            "<extLst unbound:flag='1'></extLst>",
            "<sheetData><row><c t='s'><v>0</v></c></row></sheetData>",
        ] {
            let mut p = Package::read(&book(&["Dock", "Pier"])).unwrap();
            let sheet = "xl/worksheets/sheet1.xml";
            let xml = format!("<worksheet xmlns='{MAIN}'>{bad}</worksheet>");
            p.set(sheet, xml);
            assert!(p.text("xl/sharedStrings.xml").is_err());
            assert!(!p.text(RELS).unwrap().contains("/sharedStrings"));
            assert_invalid_sheet(&p, bad);
        }
    }

    #[test]
    fn selected_tabs_survive_replacement_and_an_added_tab_stays_unselected() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("views.xlsx");
        let mut p = Package::read(&book(&["Dock", "Pier", "Bay"])).unwrap();
        let second = "xl/worksheets/sheet2.xml";
        let xml = p.text(second).unwrap().replace(
            "<sheetView ",
            "<sheetView tabSelected='true' xmlns:m='urn:metadata' m:label='west' ",
        );
        p.set(second, xml);
        fs::write(&path, crate::office::zip(&p.parts).unwrap()).unwrap();
        for name in ["Dock", "Pier", "Bay", "New"] {
            Destination::open(&path)
                .unwrap()
                .save(book(&[name]), name)
                .unwrap();
            let out = Package::read(&fs::read(&path).unwrap()).unwrap();
            let mut selected = vec![];
            for s in out.sheets().unwrap() {
                let doc = out.xml(&s.path, MAIN, "worksheet").unwrap();
                if doc.descendants().any(|n| {
                    n.has_tag_name((MAIN, "sheetView"))
                        && matches!(n.attribute("tabSelected"), Some("1" | "true"))
                }) {
                    selected.push(s.name);
                }
            }
            assert_eq!(selected, ["Dock", "Pier"]);
        }
    }

    #[test]
    fn shared_text_streams_on_addition_and_replacement_checks_the_original_part() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("archive.xlsx");
        let mut workbook = Workbook::new();
        workbook
            .add_worksheet()
            .set_name("Dock")
            .unwrap()
            .write_string(0, 0, "kept")
            .unwrap();
        workbook
            .add_worksheet()
            .set_name("Pier")
            .unwrap()
            .write_string(0, 0, "gone")
            .unwrap();
        let mut p = Package::read(&workbook.save_to_buffer().unwrap()).unwrap();
        let key = "xl/sharedStrings.xml";
        let extra = "<si><t>long &amp; unused</t></si>".repeat(40000);
        let text = format!(
            "<sst xmlns='{MAIN}' uniqueCount='40002' count='2'><si><t>kept</t></si><si><t>gone</t></si>{extra}</sst>"
        );
        p.set(key, text.clone());
        let bytes = crate::office::zip(&p.parts).unwrap();
        fs::write(&path, &bytes).unwrap();
        let mut dest = Destination::open(&path).unwrap();
        let package = &mut dest.old.as_mut().unwrap().3;
        package
            .merge(
                Package::read(&book(&["Extra"])).unwrap(),
                "Extra",
                dir.path(),
            )
            .unwrap();
        assert!(package.pending.contains_key(key));
        assert!(package.strings.is_none());
        assert!(package.text(key).is_err());
        drop(dest);
        Destination::open(&path)
            .unwrap()
            .save(book(&["Extra"]), "Extra")
            .unwrap();
        let added = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(added.text(key).unwrap(), text);
        Destination::open(&path)
            .unwrap()
            .save(book(&["Pier"]), "Pier")
            .unwrap();
        let out = Package::read(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            out.text(key).unwrap(),
            format!("<sst xmlns='{MAIN}' uniqueCount='1' count='1'><si><t>kept</t></si></sst>")
        );
        let header = bytes
            .windows(key.len())
            .rposition(|w| w == key.as_bytes())
            .unwrap()
            - 46;
        for offset in [16, 24] {
            let mut damaged = bytes.clone();
            damaged[header + offset] ^= 1;
            fs::write(&path, &damaged).unwrap();
            for name in ["Extra", "Pier"] {
                assert!(
                    Destination::open(&path)
                        .and_then(|d| d.save(book(&[name]), name))
                        .is_err()
                );
                assert_eq!(fs::read(&path).unwrap(), damaged);
            }
        }
        for bad in [
            "<si><t>&missing;</t></si>",
            "<si><t bogus='&missing;'/></si>",
            "<m:si/>",
            "<si><t></si>",
        ] {
            p.set(key, format!("<sst xmlns='{MAIN}'><si/><si/>{bad}</sst>"));
            let damaged = crate::office::zip(&p.parts).unwrap();
            fs::write(&path, &damaged).unwrap();
            for name in ["Extra", "Pier"] {
                assert!(
                    Destination::open(&path)
                        .and_then(|d| d.save(book(&[name]), name))
                        .is_err()
                );
                assert_eq!(fs::read(&path).unwrap(), damaged);
            }
        }
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
