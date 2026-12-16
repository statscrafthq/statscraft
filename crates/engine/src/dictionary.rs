//! The dictionary commands: ADD VALUE LABELS, FILE LABEL, documents, roles, widths,
//! alignments, attributes, ALTER TYPE, APPLY DICTIONARY, and KEEP, DROP and RENAME of GET
//! and SAVE.
//!
//! Choices where the manual is silent:
//! - Each DOCUMENT and ADD DOCUMENT appends its lines and then `(Entered YYYY-MM-DD)`, the date
//!   in the form that sorts.
//! - ALTER TYPE from string to numeric reads F, COMMA and DOT values (thousands separators
//!   allowed); other numeric formats are refused for now.

use crate::{Cell, Engine, Error, Table, format_value};
use statscraft_data::{Dataset, MissingValues, NewValues, Value, Values, cut_to};
use statscraft_syntax::{
    AlterTarget, AlterType, ApplyDictionary, AttributeChange, Command, FileOption, FormatType,
    VarItem,
};

/// Today as YYYY-MM-DD, from the system clock (UTC).
fn today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // days since 1970-01-01 to a civil date
    let z = (secs / 86_400) as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Sets or deletes attributes in a list of (name, values), arrays being several values.
fn change_attributes(attributes: &mut Vec<(String, Vec<String>)>, change: &AttributeChange) {
    let find = |list: &Vec<(String, Vec<String>)>, name: &str| {
        list.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))
    };
    for (name, index, value) in &change.set {
        let at = match find(attributes, name) {
            Some(at) => at,
            None => {
                attributes.push((name.clone(), Vec::new()));
                attributes.len() - 1
            }
        };
        let values = &mut attributes[at].1;
        match index {
            None => *values = vec![value.clone()],
            Some(i) => {
                if values.len() < *i {
                    values.resize(*i, String::new());
                }
                values[i - 1] = value.clone();
            }
        }
    }
    for (name, index) in &change.delete {
        let Some(at) = find(attributes, name) else {
            continue;
        };
        match index {
            None => {
                attributes.remove(at);
            }
            Some(i) => {
                let values = &mut attributes[at].1;
                if *i <= values.len() {
                    values.remove(i - 1);
                }
                if values.is_empty() {
                    attributes.remove(at);
                }
            }
        }
    }
}

/// The first `width` characters of `text` read as the number or date format `format` says;
/// None for a blank field and for text that is not valid in the format.
fn read_formatted(
    text: &str,
    format: statscraft_syntax::Format,
    epoch: Option<f64>,
) -> Option<f64> {
    let field: String = text.chars().take(usize::from(format.width)).collect();
    if field.trim().is_empty() {
        return None;
    }
    let read = match format.kind {
        FormatType::Date
        | FormatType::Adate
        | FormatType::Edate
        | FormatType::Sdate
        | FormatType::Jdate
        | FormatType::Qyr
        | FormatType::Moyr
        | FormatType::Wkyr => crate::data_list::date(&field, format.kind, epoch),
        FormatType::Datetime | FormatType::Ymdhms | FormatType::Time | FormatType::Mtime => {
            crate::get_data::number(&field, format, false, epoch)
        }
        FormatType::Dtime => crate::date_input::duration(&field),
        FormatType::Wkday | FormatType::Month => {
            crate::date_input::named(&field, format.kind == FormatType::Wkday)
        }
        _ => crate::data_list::number(&field, format.kind, format.decimals),
    };
    read.ok().flatten()
}

/// The values ALTER TYPE changed in one variable, for its report: the first 25, as rows of
/// variable, case number, old value and new value. `pairs` are (case index, old, new).
fn note(
    rows: &mut Vec<Vec<Cell>>,
    name: &str,
    pairs: impl Iterator<Item = (usize, String, String)>,
) {
    for (case, old, new) in pairs.take(25) {
        rows.push(vec![
            Cell::Text(name.to_string()),
            Cell::Number((case + 1) as f64),
            Cell::Text(old),
            Cell::Text(new),
        ]);
    }
}

fn report(title: &str, columns: &[&str], rows: Vec<Vec<Cell>>) -> Table {
    Table {
        title: title.into(),
        columns: columns.iter().map(|c| c.to_string()).collect(),
        rows,
        ..Table::default()
    }
}

/// A number written in a string, for ALTER TYPE to a numeric format; None when it is none.
fn read_number(text: &str, comma_decimal: bool) -> Option<f64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let (group, decimal) = if comma_decimal {
        ('.', ',')
    } else {
        (',', '.')
    };
    let cleaned: String = text
        .chars()
        .filter(|&c| c != group)
        .map(|c| if c == decimal { '.' } else { c })
        .collect();
    cleaned.parse::<f64>().ok().filter(|v| v.is_finite())
}

impl Engine {
    pub(crate) fn dictionary_value(
        &self,
        name: &str,
        value: &statscraft_syntax::Value,
    ) -> Result<Value, Error> {
        let variable = self.active()?.variable(name)?;
        let format = variable.format();
        if let statscraft_syntax::Value::String(text) = value
            && !variable.is_string()
            && crate::format::is_date_or_time(format)
        {
            return crate::expr::read_with_format(text, format, self.reading())
                .map(Value::Number)
                .ok_or_else(|| Error(format!("{name}: '{text}' does not match {format}")));
        }
        Ok(crate::value(value))
    }

    pub(crate) fn dictionary_labels(
        &mut self,
        name: &str,
        labels: &[(statscraft_syntax::Value, String)],
    ) -> Result<Vec<(Value, String)>, Error> {
        let width = self.active()?.variable(name)?.string_width();
        labels
            .iter()
            .map(|(value, label)| {
                let mut value = self.dictionary_value(name, value)?;
                if let (Value::String(text), Some(width)) = (&mut value, width)
                    && text.trim_end_matches(' ').len() > width
                {
                    let end = cut_to(text, width).len();
                    text.truncate(end);
                    self.warn(format!(
                        "{name}: shortened a value label key to fit in {width} bytes"
                    ));
                }
                Ok((value, label.clone()))
            })
            .collect()
    }

    /// The commands of this module; `execute_session` hands them over.
    pub(crate) fn execute_dictionary(&mut self, command: &Command) -> Result<(), Error> {
        match command {
            Command::AddValueLabels(groups) => {
                for group in groups {
                    for name in self.expand(&group.vars)? {
                        let mut labels = self.active()?.variable(&name)?.value_labels().to_vec();
                        for (value, label) in self.dictionary_labels(&name, &group.labels)? {
                            labels.retain(|(v, _)| *v != value);
                            labels.push((value, label));
                        }
                        self.active_mut()?.set_value_labels(&name, labels)?;
                    }
                }
            }
            Command::FileLabel { label, trailing } => {
                self.active_mut()?.set_file_label(Some(label));
                if *trailing {
                    self.warn("FILE LABEL ignored the text after the closing quote");
                }
            }
            Command::AddDocument(lines) => {
                let data = self.active_mut()?;
                let mut documents = data.documents().to_vec();
                documents.extend(lines.iter().cloned());
                documents.push(format!("(Entered {})", today()));
                data.set_documents(documents);
            }
            Command::DropDocuments => self.active_mut()?.set_documents(Vec::new()),
            Command::VariableRole(groups) => {
                for (role, vars) in groups {
                    for name in self.expand(vars)? {
                        let data = self.active_mut()?;
                        let v = data.variable(&name)?;
                        let (width, alignment) = (v.display_width(), v.alignment());
                        data.set_display(&name, width, alignment, Some(role))?;
                    }
                }
            }
            Command::VariableAlignment(groups) => {
                for (vars, alignment) in groups {
                    for name in self.expand(vars)? {
                        let data = self.active_mut()?;
                        let v = data.variable(&name)?;
                        let (width, role) = (v.display_width(), v.role());
                        data.set_display(&name, width, Some(alignment), role)?;
                    }
                }
            }
            Command::Attribute(changes) => {
                for change in changes {
                    match &change.variables {
                        None => {
                            let data = self.active_mut()?;
                            let mut attributes = data.attributes().to_vec();
                            change_attributes(&mut attributes, change);
                            data.set_attributes(attributes);
                        }
                        Some(vars) => {
                            for name in self.expand(vars)? {
                                let data = self.active_mut()?;
                                let mut attributes = data.variable(&name)?.attributes().to_vec();
                                change_attributes(&mut attributes, change);
                                data.set_variable_attributes(&name, attributes)?;
                            }
                        }
                    }
                }
            }
            Command::ApplyDictionary(apply) => self.apply_dictionary(apply)?,
            _ => unreachable!("only dictionary commands come here"),
        }
        Ok(())
    }

    /// ALTER TYPE; the reports of its /PRINT are the tables it returns.
    pub(crate) fn alter_type(&mut self, groups: &[AlterType]) -> Result<Vec<Table>, Error> {
        // a variable named in several groups takes the last one
        let mut plan: Vec<(String, &AlterType)> = Vec::new();
        for group in groups {
            for name in self.expand(&group.vars)? {
                plan.retain(|(n, _)| *n != name);
                plan.push((name, group));
            }
        }
        if plan.is_empty() {
            return Ok(Vec::new());
        }
        let print = plan[0].1.print;
        // the variables whose format changed, and the values that changed (the first 25 of each)
        let mut altered: Vec<(String, String, String)> = Vec::new();
        let mut changed: Vec<Vec<Cell>> = Vec::new();
        self.begin_pass()?;
        let comma = self.setting("DECIMAL").eq_ignore_ascii_case("COMMA");
        let epoch = self.reading().epoch;
        let currencies = self.currencies();
        for (name, group) in plan {
            let data = self.active_mut()?;
            let v = data.variable(&name)?;
            let width = v.string_width();
            if let Some((kind, only_width)) = group.only {
                let is_string = matches!(kind, FormatType::A | FormatType::Ahex);
                let same_kind = match width {
                    Some(_) => is_string,
                    None => !is_string && v.format().to_uppercase().starts_with(kind.name()),
                };
                let same_width = only_width.is_none_or(|w| match width {
                    // an AHEX width counts two digits a byte
                    Some(sw) if kind == FormatType::Ahex => 2 * sw == usize::from(w),
                    Some(sw) => sw == usize::from(w),
                    None => v.format().contains(&w.to_string()),
                });
                if !(same_kind && same_width) {
                    continue;
                }
            }
            let format = match &group.to {
                AlterTarget::Amin { plus, percent, hex } => {
                    let Values::String(values) = v.values() else {
                        continue; // AMIN changes strings only
                    };
                    let longest = values.iter().map(str::len).max().unwrap_or(0).max(1);
                    let extra = if *percent {
                        (longest as f64 * plus / 100.0).round()
                    } else {
                        *plus
                    };
                    let bytes = (longest + extra.max(0.0) as usize) as u16;
                    match hex {
                        true => statscraft_syntax::Format {
                            kind: FormatType::Ahex,
                            width: 2 * bytes,
                            decimals: 0,
                        },
                        false => statscraft_syntax::Format {
                            kind: FormatType::A,
                            width: bytes,
                            decimals: 0,
                        },
                    }
                }
                AlterTarget::Format(format) => *format,
            };
            let mut text = format!("{}{}", format.kind.name(), format.width);
            if format.decimals > 0 {
                text.push_str(&format!(".{}", format.decimals));
            }
            let to_string = matches!(format.kind, FormatType::A | FormatType::Ahex);
            // AHEX shows a byte as two hex digits: the string is half as wide as the format
            let new_width = match format.kind {
                FormatType::Ahex => usize::from(format.width / 2),
                _ => usize::from(format.width),
            }
            .max(1);
            let old_format = v.format().to_string();
            // F5 and F5.0 are one format
            let plain = |f: &str| f.trim_end_matches(".0").to_ascii_uppercase();
            if plain(&old_format) != plain(&text) {
                altered.push((name.clone(), old_format, text.clone()));
            }
            match (v.values(), to_string) {
                (Values::Numeric(_), false) => data.set_format(&name, &text)?,
                (Values::String(values), true) => {
                    let values: Vec<String> = values
                        .iter()
                        .map(|s| cut_to(s, new_width).to_string())
                        .collect();
                    if print.values {
                        let old = v.values();
                        if let Values::String(old) = old {
                            let pairs = old.iter().zip(&values).enumerate();
                            let pairs = pairs.filter(|(_, (o, n))| o != n);
                            note(
                                &mut changed,
                                &name,
                                pairs.map(|(i, (o, n))| (i, o.trim_end().to_string(), n.clone())),
                            );
                        }
                    }
                    data.retype_variable(
                        &name,
                        NewValues::String {
                            width: new_width,
                            values,
                        },
                        &text,
                    )?;
                }
                (Values::Numeric(values), true) => {
                    let old = currencies.resolve(v.format());
                    let old_shown: Vec<String> = if print.values {
                        values
                            .iter()
                            .map(|x| match x {
                                Some(x) => format_value(x, &old, true),
                                None => ".".to_string(),
                            })
                            .collect()
                    } else {
                        Vec::new()
                    };
                    let values: Vec<String> = values
                        .iter()
                        .map(|x| match x {
                            Some(x) => cut_to(&format_value(x, &old, true), new_width).to_string(),
                            None => String::new(),
                        })
                        .collect();
                    if print.values {
                        let pairs = values.iter().zip(old_shown).enumerate();
                        note(
                            &mut changed,
                            &name,
                            pairs.map(|(i, (n, o))| (i, o, n.clone())),
                        );
                    }
                    data.retype_variable(
                        &name,
                        NewValues::String {
                            width: new_width,
                            values,
                        },
                        &text,
                    )?;
                }
                (Values::String(values), false) => {
                    let old_strings: Vec<String> = if print.values {
                        values.iter().map(|s| s.trim_end().to_string()).collect()
                    } else {
                        Vec::new()
                    };
                    let values: Vec<Option<f64>> = match format.kind {
                        FormatType::F | FormatType::Comma | FormatType::Dot => {
                            let comma = comma || format.kind == FormatType::Dot;
                            values.iter().map(|s| read_number(s, comma)).collect()
                        }
                        // the formats DATA LIST and NUMBER read: a number or a date, in the width
                        FormatType::E
                        | FormatType::Dollar
                        | FormatType::Pct
                        | FormatType::N
                        | FormatType::Date
                        | FormatType::Adate
                        | FormatType::Edate
                        | FormatType::Sdate
                        | FormatType::Jdate
                        | FormatType::Qyr
                        | FormatType::Moyr
                        | FormatType::Wkyr
                        | FormatType::Datetime
                        | FormatType::Ymdhms
                        | FormatType::Time
                        | FormatType::Mtime
                        | FormatType::Dtime
                        | FormatType::Wkday
                        | FormatType::Month
                        | FormatType::Z => values
                            .iter()
                            .map(|s| read_formatted(s, format, epoch))
                            .collect(),
                        FormatType::Pibhex => values
                            .iter()
                            .map(|s| {
                                crate::data_list::pibhex(s, usize::from(format.width))
                                    .ok()
                                    .flatten()
                            })
                            .collect(),
                        FormatType::Cca
                        | FormatType::Ccb
                        | FormatType::Ccc
                        | FormatType::Ccd
                        | FormatType::Cce => {
                            let currency = currencies.reader(format.kind.name()).map_err(Error)?;
                            values.iter().map(|s| currency.read(s)).collect()
                        }
                        other => {
                            return Err(Error(format!(
                                "ALTER TYPE from string to {} is not supported because this binary format has no text reader",
                                other.name()
                            )));
                        }
                    };
                    if print.values {
                        let resolved = currencies.resolve(&text);
                        let shown = |x: &Option<f64>| match x {
                            Some(x) => format_value(*x, &resolved, true),
                            None => ".".to_string(),
                        };
                        let pairs = old_strings.into_iter().zip(&values).enumerate();
                        note(
                            &mut changed,
                            &name,
                            pairs.map(|(i, (o, n))| (i, o, shown(n))),
                        );
                    }
                    data.retype_variable(&name, NewValues::Numeric(values), &text)?;
                }
            }
        }
        let mut tables = Vec::new();
        if print.types && !altered.is_empty() {
            let rows = altered
                .into_iter()
                .map(|(name, old, new)| vec![Cell::Text(name), Cell::Text(old), Cell::Text(new)])
                .collect();
            tables.push(report(
                "Altered Types",
                &["Variable", "Old Format", "New Format"],
                rows,
            ));
        }
        if print.values && !changed.is_empty() {
            let columns = ["Variable", "Case Number", "Old Value", "New Value"];
            tables.push(report("Altered Values", &columns, changed));
        }
        Ok(tables)
    }

    fn apply_dictionary(&mut self, apply: &ApplyDictionary) -> Result<(), Error> {
        let source: Dataset = match &apply.from {
            None => self.active()?.clone(),
            Some(name) => self.data_file(name)?,
        };
        let source_names: Vec<String> = match &apply.source {
            Some(items) => Engine::with_dataset(Some(source.clone())).expand(items)?,
            None => source.variable_names().map(str::to_string).collect(),
        };
        let one_to_many = apply.source.is_some() && apply.target.is_some();
        if one_to_many && source_names.len() != 1 {
            return Err(Error(
                "APPLY DICTIONARY with SOURCE and TARGET takes one SOURCE variable".into(),
            ));
        }
        if apply.newvars && !one_to_many {
            // source variables the active dataset lacks come in with their dictionary entry and
            // no values; without an active dataset they make a new one without cases
            let data = self.dataset.get_or_insert_with(|| Dataset::new(0));
            let blank = vec![None; data.case_count()];
            for name in &source_names {
                if data.variable_index(name).is_none() {
                    data.copy_variable(&source, name, &blank)?;
                }
            }
        }
        if let (true, true, Some(items), [source_name]) = (
            apply.newvars,
            one_to_many,
            &apply.target,
            source_names.as_slice(),
        ) {
            let data = self.dataset.get_or_insert_with(|| Dataset::new(0));
            let blank = vec![None; data.case_count()];
            for item in items {
                if let VarItem::Name(name) = item
                    && data.variable_index(name).is_none()
                {
                    crate::no_scratch([name], "APPLY DICTIONARY")?;
                    data.copy_variable_as(&source, source_name, name, &blank)?;
                }
            }
        }
        let target_names: Vec<String> = match &apply.target {
            Some(items) => self.expand(items)?,
            None => self
                .active()?
                .variable_names()
                .map(str::to_string)
                .collect(),
        };
        let varinfo: Vec<(String, Option<String>)> = match &apply.varinfo {
            Some(list) if list.iter().any(|(k, _)| k == "ALL") => [
                "ALIGNMENT",
                "ATTRIBUTES",
                "FORMATS",
                "LEVEL",
                "MISSING",
                "ROLE",
                "VALLABELS",
                "VARLABEL",
                "WIDTH",
            ]
            .iter()
            .map(|k| {
                (
                    k.to_string(),
                    list.iter().find(|(n, _)| n == k).and_then(|e| e.1.clone()),
                )
            })
            .collect(),
            Some(list) => list.clone(),
            None => [
                "ALIGNMENT",
                "FORMATS",
                "LEVEL",
                "MISSING",
                "ROLE",
                "VALLABELS",
                "VARLABEL",
                "WIDTH",
            ]
            .iter()
            .map(|k| (k.to_string(), None))
            .collect(),
        };
        let wants = |key: &str| {
            varinfo
                .iter()
                .find(|(k, _)| k == key)
                .map(|e| e.1.as_deref())
        };
        let data = self
            .dataset
            .as_mut()
            .ok_or_else(|| Error("no active dataset".into()))?;
        let pairs: Vec<(String, String)> = if one_to_many {
            target_names
                .iter()
                .map(|t| (source_names[0].clone(), t.clone()))
                .collect()
        } else {
            source_names
                .iter()
                .filter_map(|s| {
                    let t = target_names.iter().find(|t| t.eq_ignore_ascii_case(s))?;
                    Some((s.clone(), t.clone()))
                })
                .collect()
        };
        for (s, t) in pairs {
            let from = source.variable(&s)?;
            let to = data.variable(&t)?;
            let to_string = to.is_string();
            let same_type = from.is_string() == to_string
                && (!to_string || from.string_width() == to.string_width() || !one_to_many);
            if wants("VARLABEL").is_some() && from.label().is_some() {
                data.set_variable_label(&t, from.label())?;
            }
            if !same_type {
                continue;
            }
            if let Some(mode) = wants("VALLABELS")
                && !from.value_labels().is_empty()
            {
                let mut labels = match mode {
                    Some("MERGE") => data.variable(&t)?.value_labels().to_vec(),
                    _ => Vec::new(),
                };
                for (value, label) in from.value_labels() {
                    labels.retain(|(v, _)| v != value);
                    labels.push((value.clone(), label.clone()));
                }
                data.set_value_labels(&t, labels)?;
            }
            if wants("MISSING").is_some() && *from.missing_values() != MissingValues::None {
                data.set_missing_values(&t, from.missing_values().clone())?;
            }
            if wants("LEVEL").is_some() {
                data.set_measure(&t, from.measure())?;
            }
            if wants("FORMATS").is_some() && !to_string {
                data.set_format(&t, from.format())?;
            }
            let to = data.variable(&t)?;
            let width = if wants("WIDTH").is_some() {
                from.display_width().or(to.display_width())
            } else {
                to.display_width()
            };
            let alignment = if wants("ALIGNMENT").is_some() {
                from.alignment().or(to.alignment())
            } else {
                to.alignment()
            };
            let role = if wants("ROLE").is_some() {
                from.role().or(to.role())
            } else {
                to.role()
            };
            data.set_display(&t, width, alignment, role)?;
            if let Some(mode) = wants("ATTRIBUTES")
                && !from.attributes().is_empty()
            {
                let mut attributes = match mode {
                    Some("MERGE") => data.variable(&t)?.attributes().to_vec(),
                    _ => Vec::new(),
                };
                for (name, values) in from.attributes() {
                    attributes.retain(|(n, _)| n != name);
                    attributes.push((name.clone(), values.clone()));
                }
                data.set_variable_attributes(&t, attributes)?;
            }
        }
        // file information, not when the source is the active dataset
        if apply.from.is_none() {
            return Ok(());
        }
        let fileinfo = &apply.fileinfo;
        let all = fileinfo.iter().any(|(k, _)| k == "ALL");
        let file_wants = |key: &str| {
            fileinfo
                .iter()
                .find(|(k, _)| k == key)
                .map(|e| e.1.as_deref())
                .or_else(|| all.then_some(None))
        };
        if (file_wants("WEIGHT").is_some() || fileinfo.is_empty())
            && let Some(weight) = source.weight_variable()
            && data.variable_index(weight).is_some()
        {
            data.set_weight_variable(Some(weight))?;
        }
        if let Some(mode) = file_wants("ATTRIBUTES")
            && !source.attributes().is_empty()
        {
            let mut attributes = match mode {
                Some("MERGE") => data.attributes().to_vec(),
                _ => Vec::new(),
            };
            for (name, values) in source.attributes() {
                attributes.retain(|(n, _)| n != name);
                attributes.push((name.clone(), values.clone()));
            }
            data.set_attributes(attributes);
        }
        if let Some(mode) = file_wants("DOCUMENTS")
            && !source.documents().is_empty()
        {
            let mut documents = match mode {
                Some("MERGE") => data.documents().to_vec(),
                _ => Vec::new(),
            };
            documents.extend(source.documents().iter().cloned());
            data.set_documents(documents);
        }
        if file_wants("FILELABEL").is_some() && source.file_label().is_some() {
            data.set_file_label(source.file_label());
        }
        let present =
            |data: &Dataset, vars: &[String]| vars.iter().all(|v| data.variable_index(v).is_some());
        if let Some(mode) = file_wants("MRSETS")
            && !source.multiple_response_sets().is_empty()
        {
            if mode != Some("MERGE") {
                let names: Vec<String> = data
                    .multiple_response_sets()
                    .iter()
                    .map(|s| s.name.clone())
                    .collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                data.delete_multiple_response_sets(&names)?;
            }
            for set in source.multiple_response_sets() {
                if present(data, &set.variables) {
                    data.set_multiple_response_set(set.clone())?;
                }
            }
        }
        if let Some(mode) = file_wants("VARSETS")
            && !source.variable_sets().is_empty()
        {
            let mut sets = match mode {
                Some("MERGE") => data.variable_sets().to_vec(),
                _ => Vec::new(),
            };
            for set in source.variable_sets() {
                if present(data, &set.variables) {
                    sets.retain(|s| s.name != set.name);
                    sets.push(set.clone());
                }
            }
            data.set_variable_sets(sets)?;
        }
        Ok(())
    }

    /// A copy of the active dataset with GET's or SAVE's KEEP, DROP and RENAME applied. With
    /// `keep_order` (SAVE TRANSLATE) KEEP leaves the variables in their order.
    pub(crate) fn file_options(
        &self,
        data: Dataset,
        options: &[FileOption],
        keep_order: bool,
    ) -> Result<Dataset, Error> {
        if options.is_empty() {
            return Ok(data);
        }
        let mut engine = Engine::with_dataset(Some(data));
        for option in options {
            match option {
                FileOption::Rename(groups) => engine.rename_variables(groups)?,
                FileOption::Keep(items) => {
                    let mut names = engine.expand(items)?;
                    let mut seen = Vec::new();
                    names.retain(|n| {
                        let fresh = !seen.contains(n);
                        seen.push(n.clone());
                        fresh
                    });
                    if keep_order {
                        let data = engine.active()?;
                        names.sort_by_key(|n| data.variable_index(n));
                    }
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    engine.active_mut()?.keep_variables(&names)?;
                }
                FileOption::Map => {}
                FileOption::Drop(items) => {
                    let names = engine.expand(items)?;
                    let names: Vec<&str> = names.iter().map(String::as_str).collect();
                    engine.active_mut()?.delete_variables(&names)?;
                }
            }
        }
        Ok(engine.dataset.expect("set above"))
    }
}
