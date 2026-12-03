//! Text variables that hold numbers: which ones a one-step change to numeric would not harm,
//! and the format that fits their values.

use crate::{Values, Variable};

/// How a text reads as a number: the digits left of the decimal mark and right of it, with
/// the sign counted. None when the text is not a plain number.
///
/// Plain means an optional sign, digits (with the group mark only between groups of three, and
/// no leading zero), and a decimal mark followed by digits. A leading zero ("007", "01234") is
/// an identifier or a code, a number longer than 15 digits would lose its last digits, and an
/// exponent or a currency sign is not read here, so none of them is offered for a change.
fn shape(text: &str, comma: bool) -> Option<(usize, usize)> {
    let (group, decimal) = if comma { ('.', ',') } else { (',', '.') };
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let sign = text.len() - unsigned.len();
    let (whole, fraction) = match unsigned.split_once(decimal) {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (unsigned, None),
    };
    if fraction.is_some_and(|f| f.is_empty() || !f.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let digits = if whole.contains(group) {
        let mut groups = whole.split(group);
        let first = groups.next().unwrap_or_default();
        let proper = (1..=3).contains(&first.len())
            && groups.all(|g| g.len() == 3 && g.bytes().all(|b| b.is_ascii_digit()));
        if !proper || !first.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        whole.len() - whole.matches(group).count()
    } else {
        if !whole.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        whole.len()
    };
    let fraction = fraction.map_or(0, str::len);
    let leading_zero = whole.starts_with('0') && digits > 1;
    // ".5" has no digit before the mark; "-" and "" have none at all
    if (digits == 0 && fraction == 0) || leading_zero || digits > 15 {
        return None;
    }
    Some((sign + digits, fraction))
}

/// The format that holds every value of a text variable that is made of numbers (blank values
/// aside, which a change makes system-missing): `F8.2`, or `F5` without decimals. None when
/// one value is not a plain number, or when every value is blank. `comma` is SET DECIMAL=COMMA.
pub fn numbers_in_text<'a>(values: impl Iterator<Item = &'a str>, comma: bool) -> Option<String> {
    let (mut whole, mut decimals, mut any) = (1, 0, false);
    for value in values {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        let (digits, fraction) = shape(value, comma)?;
        whole = whole.max(digits);
        decimals = decimals.max(fraction);
        any = true;
    }
    any.then(|| match decimals {
        0 => format!("F{whole}"),
        d => format!("F{}.{d}", whole + 1 + d),
    })
}

impl Variable<'_> {
    /// The format a change to numeric would give this variable, when it is a text variable
    /// whose values are all plain numbers; see `numbers_in_text`.
    pub fn numeric_format_of_text(&self, comma: bool) -> Option<String> {
        match self.values() {
            Values::String(values) => numbers_in_text(values.iter(), comma),
            Values::Numeric(_) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::numbers_in_text;

    fn format(values: &[&str], comma: bool) -> Option<String> {
        numbers_in_text(values.iter().copied(), comma)
    }

    #[test]
    fn plain_numbers_give_the_format_that_holds_the_widest() {
        assert_eq!(format(&["1", "22", "-333"], false).as_deref(), Some("F4"));
        assert_eq!(format(&["1.5", "22.25"], false).as_deref(), Some("F5.2"));
        assert_eq!(format(&["-12.5", "3"], false).as_deref(), Some("F5.1"));
        assert_eq!(format(&["0", "0.5", ".5"], false).as_deref(), Some("F3.1"));
        assert_eq!(format(&["1,234.5", "12"], false).as_deref(), Some("F6.1"));
        assert_eq!(format(&["1.234,5", "12,25"], true).as_deref(), Some("F7.2"));
    }

    #[test]
    fn blank_values_are_left_out_and_all_blank_is_no_number() {
        assert_eq!(format(&["4", "", "  ", "7"], false).as_deref(), Some("F1"));
        assert_eq!(format(&[" 4 ", "7"], false).as_deref(), Some("F1"));
        assert_eq!(format(&["", " "], false), None);
        assert_eq!(format(&[], false), None);
    }

    #[test]
    fn one_value_that_is_not_a_plain_number_ends_the_offer() {
        for odd in [
            "abc",
            "1a",
            "-",
            "+",
            ".",
            "5.",
            "1e5",
            "$5",
            "12%",
            "1 2",
            "--1",
            "1.2.3",
            "1,2",
            "1,2345",
            "12,34,567",
            ",5",
            "1,",
            "007",
            "01234",
            "-01",
            "1234567890123456",
        ] {
            assert_eq!(format(&["1", odd], false), None, "{odd}");
        }
        // the other decimal mark
        assert_eq!(format(&["1,5"], false), None);
        assert_eq!(format(&["1.5"], true), None);
    }

    #[test]
    fn zero_and_fifteen_digits_are_numbers() {
        assert_eq!(format(&["0", "0.0"], false).as_deref(), Some("F3.1"));
        assert_eq!(format(&["123456789012345"], false).as_deref(), Some("F15"));
    }
}
