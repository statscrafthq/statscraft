//! Reading syntax files that are not UTF-8.
//!
//! A syntax file is UTF-8 when it decodes as UTF-8, with or without a byte order mark; a file
//! that starts with a UTF-16 byte order mark is UTF-16. Anything else was written in a legacy
//! code page: by default the one of the system (on Windows its ANSI code page, elsewhere the
//! character set of the locale, else Windows-1252), or the one the caller names.

use encoding_rs::Encoding;

/// The encoding a name stands for: an IANA or WHATWG label such as `windows-1257`, `cp1257`
/// or `iso-8859-15`, a Windows code page number such as `1257`, `UTF8`, or `LOCALE` for the
/// system's legacy code page.
pub fn encoding_for(name: &str) -> Option<&'static Encoding> {
    let name = name.trim();
    if name.eq_ignore_ascii_case("locale") {
        return Some(legacy_encoding());
    }
    if name.eq_ignore_ascii_case("utf8") {
        return Some(encoding_rs::UTF_8);
    }
    if name.eq_ignore_ascii_case("utf16") || name.eq_ignore_ascii_case("utf16le") {
        return Some(encoding_rs::UTF_16LE);
    }
    if name.eq_ignore_ascii_case("utf16be") {
        return Some(encoding_rs::UTF_16BE);
    }
    if let Ok(page) = name.parse::<u32>() {
        return code_page(page);
    }
    let digits = name
        .strip_prefix("cp")
        .or_else(|| name.strip_prefix("CP"))
        .and_then(|d| d.parse::<u32>().ok());
    digits
        .and_then(code_page)
        .or_else(|| Encoding::for_label(name.as_bytes()))
}

fn code_page(page: u32) -> Option<&'static Encoding> {
    let label = match page {
        65001 => "utf-8",
        1200 => "utf-16le",
        1201 => "utf-16be",
        932 => "shift_jis",
        936 => "gbk",
        949 => "euc-kr",
        950 => "big5",
        28591..=28606 => {
            return Encoding::for_label(format!("iso-8859-{}", page - 28590).as_bytes());
        }
        _ => return Encoding::for_label(format!("windows-{page}").as_bytes()),
    };
    Encoding::for_label(label.as_bytes())
}

/// The legacy code page of this system, used for syntax files that are not UTF-8.
pub fn legacy_encoding() -> &'static Encoding {
    #[cfg(windows)]
    {
        unsafe extern "system" {
            fn GetACP() -> u32;
        }
        // SAFETY: GetACP takes no arguments and only reads a process setting.
        if let Some(encoding) = code_page(unsafe { GetACP() }) {
            return encoding;
        }
    }
    // LANG=et_EE.ISO-8859-15 names a character set; a UTF-8 locale has no legacy one
    let locale = ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.is_empty()))
        .unwrap_or_default();
    locale
        .split_once('.')
        .map(|(_, charset)| charset.split('@').next().unwrap_or(charset))
        .and_then(|charset| Encoding::for_label(charset.as_bytes()))
        .filter(|e| *e != encoding_rs::UTF_8)
        .unwrap_or(encoding_rs::WINDOWS_1252)
}

/// The text of a syntax file. With `encoding` the bytes are read in that encoding (a byte
/// order mark still wins); without, UTF-8 when they are valid UTF-8, else the system's legacy
/// code page. The byte order mark is removed. Fails only on an unknown encoding name.
pub fn decode_syntax(bytes: &[u8], encoding: Option<&str>) -> Result<String, String> {
    decode_text(bytes, encoding).map(|(text, _)| text)
}

/// `decode_syntax`, and whether the columns of fixed data in that text count letters: true for
/// a code page or UTF-16 (whichever the bytes were really read in), false for UTF-8, whose
/// columns count bytes.
pub fn decode_text(bytes: &[u8], encoding: Option<&str>) -> Result<(String, bool), String> {
    let named = match encoding {
        Some(name) => Some(encoding_for(name).ok_or_else(|| format!("unknown encoding {name}"))?),
        None => None,
    };
    if let Some((bom, _)) = Encoding::for_bom(bytes) {
        let text = bom.decode_with_bom_removal(bytes).0.into_owned();
        return Ok((text, bom != encoding_rs::UTF_8));
    }
    let encoding = match (named, std::str::from_utf8(bytes)) {
        (Some(encoding), _) => encoding,
        (None, Ok(text)) => return Ok((text.to_string(), false)),
        (None, Err(_)) => legacy_encoding(),
    };
    let text = encoding.decode_without_bom_handling(bytes).0.into_owned();
    Ok((text, encoding != encoding_rs::UTF_8))
}

/// Whether text read with `encoding` (None: not named) is UTF-8 whatever the bytes say, as far as
/// the name goes: the file may still be in another form by its bytes (`has_other_mark`, or not valid).
pub fn plain_utf8(encoding: Option<&str>) -> bool {
    match encoding {
        None => true,
        Some(name) => encoding_for(name) == Some(encoding_rs::UTF_8),
    }
}

/// Whether the bytes start with the byte order mark of UTF-16 (or another form but UTF-8).
pub fn has_other_mark(bytes: &[u8]) -> bool {
    !bytes.starts_with(&[0xEF, 0xBB, 0xBF]) && Encoding::for_bom(bytes).is_some()
}

/// `decode_text` for bytes that are no longer needed: a UTF-8 file (with or without its byte
/// order mark) becomes the text without a second copy of it in memory.
pub fn decode_text_owned(bytes: Vec<u8>, encoding: Option<&str>) -> Result<(String, bool), String> {
    let utf8 = plain_utf8(encoding);
    let mark = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
    let other_mark = has_other_mark(&bytes);
    if !utf8 || other_mark {
        return decode_text(&bytes, encoding);
    }
    match String::from_utf8(bytes) {
        Ok(mut text) => {
            if mark {
                text.replace_range(..3, "");
            }
            Ok((text, false))
        }
        Err(wrong) => decode_text(wrong.as_bytes(), encoding),
    }
}

/// The text of a file that comes in pieces: what `decode_text` makes of the whole file, without
/// holding the whole file. A piece may end inside a character; the decoder keeps what it needs.
pub struct TextDecoder(encoding_rs::Decoder);

impl TextDecoder {
    /// The decoder `decode_text` would use for a file that starts with the bytes `first` (at
    /// least the first three, when the file has them) and is read as `named`: a mark of UTF-16
    /// decides, then the name. None when the file is read as UTF-8 text, with or without its
    /// mark. An unknown name is an error, as in `decode_text`.
    pub fn for_file(first: &[u8], named: Option<&str>) -> Result<Option<TextDecoder>, String> {
        let named = match named {
            Some(name) => {
                Some(encoding_for(name).ok_or_else(|| format!("unknown encoding {name}"))?)
            }
            None => None,
        };
        if let Some((mark, _)) = Encoding::for_bom(first) {
            return Ok((mark != encoding_rs::UTF_8)
                .then(|| TextDecoder(mark.new_decoder_with_bom_removal())));
        }
        Ok(named
            .filter(|encoding| *encoding != encoding_rs::UTF_8)
            .map(|encoding| TextDecoder(encoding.new_decoder_without_bom_handling())))
    }

    /// The decoder for a file read as UTF-8 that was found not to be: with a UTF-8 mark it is
    /// still UTF-8, what is not text becoming replacement characters; without one it is in the
    /// system's legacy code page, as `decode_text` takes it.
    pub fn after_invalid_utf8(marked: bool) -> TextDecoder {
        TextDecoder(match marked {
            true => encoding_rs::UTF_8.new_decoder_with_bom_removal(),
            false => legacy_encoding().new_decoder_without_bom_handling(),
        })
    }

    /// Adds the text of `bytes` to `text`; `last` says these are the last bytes of the file, so
    /// that a character left unfinished becomes a replacement character.
    pub fn decode(&mut self, bytes: &[u8], last: bool, text: &mut String) {
        let room = self.0.max_utf8_buffer_length(bytes.len());
        text.reserve(room.unwrap_or(bytes.len().saturating_mul(3) + 4));
        let (result, read, _) = self.0.decode_to_string(bytes, text, last);
        debug_assert!(matches!(result, encoding_rs::CoderResult::InputEmpty));
        debug_assert_eq!(read, bytes.len());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn owned_bytes_decode_as_borrowed_ones_do() {
        let cases: [(&[u8], Option<&str>); 13] = [
            ("ÕÄ,1\n".as_bytes(), None),
            (b"\xEF\xBB\xBFa,b\n", None),
            (b"\xEF\xBB\xBFa\xFF\n", None),
            (b"a\xE4\n", None),
            (b"a\xE4\n", Some("1257")),
            ("ÕÄ".as_bytes(), Some("windows-1252")),
            ("ÕÄ".as_bytes(), Some("UTF8")),
            (b"\xFF\xFEa\x00", None),
            (b"", None),
            (b"\xEF\xBB\xBFa,b\n", Some("UTF16LE")),
            (b"\xFE\xFFa\x00", Some("UTF8")),
            (b"a\xFFb", Some("UTF8")),
            (b"a\xFFb", Some("windows-1252")),
        ];
        for (bytes, name) in cases {
            assert_eq!(
                decode_text_owned(bytes.to_vec(), name),
                decode_text(bytes, name),
                "{bytes:?} {name:?}"
            );
        }
        assert!(decode_text_owned(b"x".to_vec(), Some("klingon")).is_err());
    }

    #[test]
    fn utf8_with_and_without_bom_and_legacy_code_pages() {
        assert_eq!(decode_syntax("ÕÄ.".as_bytes(), None).unwrap(), "ÕÄ.");
        assert_eq!(decode_syntax(b"\xEF\xBB\xBFGET.", None).unwrap(), "GET.");
        // 0xF0 is s with caron in Windows-1257 (Baltic) and eth in Windows-1252
        assert_eq!(decode_syntax(b"\xF0", Some("1257")).unwrap(), "š");
        assert_eq!(decode_syntax(b"\xF0", Some("cp1257")).unwrap(), "š");
        assert_eq!(decode_syntax(b"\xF0", Some("windows-1252")).unwrap(), "ð");
        assert_eq!(decode_syntax(b"\xF0", Some("iso-8859-15")).unwrap(), "ð");
        assert_eq!(decode_syntax(b"\xF0", Some("UTF8")).unwrap(), "\u{FFFD}");
        // not UTF-8 and no encoding named: the legacy code page, whatever it is, decodes it
        let legacy = decode_syntax(b"a\xE4", None).unwrap();
        assert_eq!(legacy.chars().count(), 2);
        assert!(!legacy.contains('\u{FFFD}'), "{legacy}");
        assert_eq!(decode_syntax(b"\xFF\xFEa\x00", None).unwrap(), "a");
        assert!(decode_syntax(b"x", Some("klingon")).is_err());
    }
}
