//! Changes to a dataset. Each one leaves data and dictionary consistent, or returns an error
//! and changes nothing.

use crate::{
    Dataset, Dictionary, Error, Measure, MissingValues, MultipleResponseSet, SplitFile, Value,
    VariableDef, VariableSet, non_empty, same_name, sav,
};
use arrow::array::builder::make_view;
use arrow::array::{
    Array, ArrayRef, AsArray, BooleanArray, Float64Array, StringViewArray, UInt64Array,
};
use arrow::buffer::{BooleanBuffer, Buffer, MutableBuffer, NullBuffer, ScalarBuffer};
use arrow::datatypes::DataType;
use std::sync::Arc;

const RESERVED_WORDS: [&str; 13] = [
    "ALL", "AND", "BY", "EQ", "GE", "GT", "LE", "LT", "NE", "NOT", "OR", "TO", "WITH",
];
const MAX_NAME_BYTES: usize = 64;
const MAX_STRING_WIDTH: usize = 32767;
/// A file stores a value label behind a one-byte length.
const MAX_VALUE_LABEL_BYTES: usize = 255;
const MAX_MISSING_STRING_BYTES: usize = 8;

impl Dataset {
    /// `None` or an empty label removes the label.
    pub fn set_variable_label(&mut self, name: &str, label: Option<&str>) -> Result<(), Error> {
        self.def_mut(name)?.label = label.and_then(non_empty);
        Ok(())
    }

    /// Replaces all value labels of a variable; an empty list removes them. When a value occurs
    /// twice the later label wins.
    pub fn set_value_labels(
        &mut self,
        name: &str,
        labels: Vec<(Value, String)>,
    ) -> Result<(), Error> {
        let def = self.def_mut(name)?;
        let mut unique: Vec<(Value, String)> = Vec::with_capacity(labels.len());
        for (value, label) in labels {
            let value = match (value, def.width) {
                (Value::Number(v), None) => Value::Number(v),
                (Value::String(s), Some(width)) => Value::String(fitting(&s, width, def)?),
                (Value::String(_), None) => return Err(def.wrong_type("string")),
                (Value::Number(_), Some(_)) => return Err(def.wrong_type("numeric")),
            };
            if label.len() > MAX_VALUE_LABEL_BYTES {
                return Err(Error::Invalid(format!(
                    "value label longer than {MAX_VALUE_LABEL_BYTES} bytes: {label}"
                )));
            }
            match unique.iter_mut().find(|(seen, _)| *seen == value) {
                Some(entry) => entry.1 = label,
                None => unique.push((value, label)),
            }
        }
        def.value_labels = unique;
        Ok(())
    }

    /// `None` or an empty label removes the file label.
    pub fn set_file_label(&mut self, label: Option<&str>) {
        Arc::make_mut(&mut self.dict).file_label = label.and_then(non_empty);
    }

    /// Notes the data file the dataset was read from or saved to (or forgets it).
    pub fn set_file(&mut self, file: Option<std::path::PathBuf>) {
        Arc::make_mut(&mut self.dict).file = file;
    }

    pub fn set_documents(&mut self, lines: Vec<String>) {
        Arc::make_mut(&mut self.dict).documents = lines;
    }

    /// Records where the data came from: the encoding name and "none", "bytecode" or "zlib".
    pub fn set_source(&mut self, encoding: &str, compression: &str) -> Result<(), Error> {
        let compression = ["none", "bytecode", "zlib"]
            .into_iter()
            .find(|c| *c == compression)
            .ok_or_else(|| Error::Invalid(format!("unknown compression {compression}")))?;
        let dict = Arc::make_mut(&mut self.dict);
        dict.encoding = encoding.to_string();
        dict.compression = compression;
        Ok(())
    }

    /// Replaces the data file attributes.
    pub fn set_attributes(&mut self, attributes: Vec<(String, Vec<String>)>) {
        Arc::make_mut(&mut self.dict).attributes = attributes;
    }

    /// Replaces the variable sets; every variable must exist, and is stored as the dictionary
    /// spells it.
    pub fn set_variable_sets(&mut self, sets: Vec<VariableSet>) -> Result<(), Error> {
        let mut checked = Vec::with_capacity(sets.len());
        for set in sets {
            let variables = set
                .variables
                .iter()
                .map(|name| Ok(self.dict.variables[self.index_of(name)?].name.clone()))
                .collect::<Result<_, Error>>()?;
            checked.push(VariableSet { variables, ..set });
        }
        Arc::make_mut(&mut self.dict).variable_sets = checked;
        Ok(())
    }

    /// The encoding `write_sav` writes text in: an encoding name such as "UTF-8" or
    /// "windows-1252", or a Windows code page number such as "1252".
    pub fn set_encoding(&mut self, encoding: &str) -> Result<(), Error> {
        let name = sav::encoding_name(encoding)?;
        Arc::make_mut(&mut self.dict).encoding = name;
        Ok(())
    }

    /// `MissingValues::None` clears the definition.
    pub fn set_missing_values(&mut self, name: &str, missing: MissingValues) -> Result<(), Error> {
        let def = self.def_mut(name)?;
        let invalid = |why: &str| Err(Error::Invalid(format!("{}: {why}", def.name)));
        let missing = match missing {
            MissingValues::None => MissingValues::None,
            MissingValues::Numbers(v) if v.is_empty() => MissingValues::None,
            MissingValues::Strings(v) if v.is_empty() => MissingValues::None,
            MissingValues::Strings(values) => {
                let Some(width) = def.width else {
                    return Err(def.wrong_type("string"));
                };
                if values.len() > 3 {
                    return invalid("more than three missing values");
                }
                let width = width.min(MAX_MISSING_STRING_BYTES);
                let trimmed: Result<_, _> = values.iter().map(|s| fitting(s, width, def)).collect();
                MissingValues::Strings(trimmed?)
            }
            _ if def.width.is_some() => return Err(def.wrong_type("numeric")),
            MissingValues::Numbers(values) if values.len() > 3 => {
                return invalid("more than three missing values");
            }
            MissingValues::Numbers(values) if values.iter().any(|v| v.is_nan()) => {
                return invalid("a missing value must be a number");
            }
            MissingValues::Range { low, high, extra }
                if low.is_nan() || high.is_nan() || extra.is_some_and(f64::is_nan) =>
            {
                return invalid("a missing value must be a number");
            }
            MissingValues::Range { low, high, .. } if low > high => {
                return invalid("a missing range needs low <= high");
            }
            numeric => numeric,
        };
        def.missing = missing;
        Ok(())
    }

    pub fn set_measure(&mut self, name: &str, measure: Measure) -> Result<(), Error> {
        self.def_mut(name)?.measure = measure;
        Ok(())
    }

    /// Sets the display (print) format and the write format, for example "F8.2", "COMMA12.0" or
    /// "DATE11". A string variable accepts only the A format of its own width.
    pub fn set_format(&mut self, name: &str, format: &str) -> Result<(), Error> {
        let def = self.def_mut(name)?;
        def.format = sav::canonical_format(format, def)?;
        def.extras.write_format = None;
        Ok(())
    }

    /// Replaces the values of a numeric variable, or adds a new one (format F8.2, scale) after
    /// the existing variables. `None` is system-missing.
    pub fn set_numeric_values(
        &mut self,
        name: &str,
        values: Vec<Option<f64>>,
    ) -> Result<(), Error> {
        self.check_length(values.len())?;
        self.put_numeric(name, Arc::new(Float64Array::from(values)))
    }

    /// Like `set_numeric_values`, from the values themselves and a bitmap of which are present
    /// (bit `i % 8` of byte `i / 8` is 1 when case `i` has a value; the value of a case without
    /// one is ignored). The values are kept as they are, 8 bytes a case instead of 16.
    pub fn set_numeric_column(
        &mut self,
        name: &str,
        values: Vec<f64>,
        present: Vec<u8>,
    ) -> Result<(), Error> {
        self.check_length(values.len())?;
        if present.len() * 8 < values.len() {
            return Err(Error::Invalid(
                "the bitmap of present values is too short".into(),
            ));
        }
        // a buffer arrow made, which a later change can take over in place
        let nulls = bitmap(MutableBuffer::from(present), values.len());
        self.put_numeric(name, Arc::new(Float64Array::new(values.into(), nulls)))
    }

    /// Sets one value of a numeric variable (`None` is system-missing). The other cases and the
    /// dictionary stay as they are. When this dataset alone holds the column's values (the first
    /// change after a copy, such as the one undo keeps, copies them once) the value changes in
    /// place, without a pass over the column.
    pub fn set_numeric_cell(
        &mut self,
        name: &str,
        case: usize,
        value: Option<f64>,
    ) -> Result<(), Error> {
        let index = self.index_of(name)?;
        if self.dict.variables[index].width.is_some() {
            return Err(self.dict.variables[index].wrong_type("numeric"));
        }
        self.check_case(case)?;
        let cases = self.case_count();
        let (values, nulls) = numeric_parts(take_column(&mut self.columns[index]));
        let mut bytes = editable(values.into_inner(), 0);
        bytes.typed_data_mut::<f64>()[case] = value.unwrap_or(0.0);
        let nulls = match (nulls, value) {
            (None, Some(_)) => None,
            (nulls, _) => {
                let missing = nulls.as_ref().map_or(0, NullBuffer::null_count);
                let mut present = present_buffer(nulls, cases, 0);
                let bits = present.as_slice_mut();
                let was_present = bits[case / 8] >> (case % 8) & 1 == 1;
                match value {
                    Some(_) => bits[case / 8] |= 1 << (case % 8),
                    None => bits[case / 8] &= !(1 << (case % 8)),
                }
                // the cases that were missing, less or plus the one that changed
                let missing = match (was_present, value.is_some()) {
                    (false, true) => missing - 1,
                    (true, false) => missing + 1,
                    _ => missing,
                };
                bitmap_counted(present, cases, missing)
            }
        };
        self.columns[index] = Arc::new(Float64Array::new(ScalarBuffer::from(bytes), nulls));
        Ok(())
    }

    /// Sets one value of a string variable; trailing spaces are padding, and a value longer than
    /// the variable's width is an error.
    pub fn set_string_cell(&mut self, name: &str, case: usize, value: &str) -> Result<(), Error> {
        let index = self.index_of(name)?;
        let Some(width) = self.dict.variables[index].width else {
            return Err(self.dict.variables[index].wrong_type("string"));
        };
        self.check_case(case)?;
        let value = value.trim_end_matches(' ');
        if value.len() > width {
            return Err(Error::Invalid(format!(
                "{name}: value does not fit in {width} bytes: {value}"
            )));
        }
        let column = take_column(&mut self.columns[index]);
        let array = column.as_string_view().clone();
        drop(column);
        // a string column holds no missing values: `taken`, the filters, the readers and the
        // setters all make it so; a column that did would lose them here, so it stops
        assert!(
            array.nulls().is_none(),
            "a string column with missing values"
        );
        let (views, mut buffers, _) = array.into_parts();
        let view = if value.len() <= 12 {
            make_view(value.as_bytes(), 0, 0)
        } else {
            let (block, offset) = place(&mut buffers, value.as_bytes());
            make_view(value.as_bytes(), block, offset)
        };
        let mut bytes = editable(views.into_inner(), 0);
        bytes.typed_data_mut::<u128>()[case] = view;
        self.columns[index] = Arc::new(string_column(bytes, buffers));
        Ok(())
    }

    fn put_numeric(&mut self, name: &str, column: ArrayRef) -> Result<(), Error> {
        match self.variable_index(name) {
            Some(index) => match &self.dict.variables[index] {
                def if def.width.is_some() => Err(def.wrong_type("numeric")),
                _ => {
                    self.columns[index] = column;
                    Ok(())
                }
            },
            // unknown, like the original: procedures that care (CTABLES) guess the level from the data
            None => self.add_variable(name, "F8.2".to_string(), None, Measure::Unknown, column),
        }
    }

    /// Replaces the values of a string variable of that width, or adds a new one (format
    /// A`width`, nominal) after the existing variables. Trailing spaces are padding. A value
    /// longer than `width` bytes is an error, not truncated.
    pub fn set_string_values(
        &mut self,
        name: &str,
        width: usize,
        values: Vec<String>,
    ) -> Result<(), Error> {
        self.check_length(values.len())?;
        if !(1..=MAX_STRING_WIDTH).contains(&width) {
            return Err(Error::Invalid(format!(
                "string width must be 1 to {MAX_STRING_WIDTH}, got {width}"
            )));
        }
        let trimmed = values.iter().map(|v| v.trim_end_matches(' '));
        if let Some(value) = trimmed.clone().find(|v| v.len() > width) {
            return Err(Error::Invalid(format!(
                "{name}: value does not fit in {width} bytes: {value}"
            )));
        }
        let column: ArrayRef = Arc::new(StringViewArray::from_iter_values(trimmed));
        match self.variable_index(name) {
            Some(index) => match &self.dict.variables[index] {
                def if def.width.is_none() => Err(def.wrong_type("string")),
                def if def.width != Some(width) => Err(Error::Invalid(format!(
                    "{} has width {}, not {width}",
                    def.name,
                    def.width.unwrap_or(0)
                ))),
                _ => {
                    self.columns[index] = column;
                    Ok(())
                }
            },
            None => self.add_variable(
                name,
                format!("A{width}"),
                Some(width),
                Measure::Nominal,
                column,
            ),
        }
    }

    /// Cases `offset` to `offset + length`, sharing the values and the dictionary. Panics when
    /// they are out of range.
    pub fn slice(&self, offset: usize, length: usize) -> Dataset {
        Dataset {
            columns: self
                .columns
                .iter()
                .map(|c| c.slice(offset, length))
                .collect(),
            case_count: length,
            dict: self.dict.clone(),
        }
    }

    /// The cases of `parts` one after the other, with the dictionary of `template`. A part
    /// that lacks a variable of the template has it blank there (system-missing, empty).
    pub fn from_parts(template: &Dataset, parts: &[Dataset]) -> Result<Dataset, Error> {
        let mut columns = Vec::with_capacity(template.columns.len());
        for (index, def) in template.dict.variables.iter().enumerate() {
            let mut arrays: Vec<ArrayRef> = Vec::with_capacity(parts.len() + 1);
            arrays.push(template.columns[index].clone());
            for part in parts {
                let same = part
                    .dict
                    .variables
                    .get(index)
                    .is_some_and(|d| d.name == def.name);
                let found = if same {
                    Some(index)
                } else {
                    part.variable_index(&def.name)
                };
                arrays.push(match found {
                    Some(i) => part.columns[i].clone(),
                    None if def.width.is_some() => Arc::new(StringViewArray::from_iter_values(
                        std::iter::repeat_n("", part.case_count),
                    )),
                    None => Arc::new(Float64Array::from(vec![None; part.case_count])),
                });
            }
            let refs: Vec<&dyn arrow::array::Array> = arrays.iter().map(|a| a.as_ref()).collect();
            columns.push(arrow::compute::concat(&refs).map_err(|e| Error::Invalid(e.to_string()))?);
        }
        Ok(Dataset {
            columns,
            case_count: template.case_count + parts.iter().map(|p| p.case_count).sum::<usize>(),
            dict: template.dict.clone(),
        })
    }

    /// Keeps the cases whose mask entry is true.
    pub fn select_cases(&mut self, keep: &[bool]) -> Result<(), Error> {
        self.check_length(keep.len())?;
        let mask = BooleanArray::from(keep.to_vec());
        let filtered: Result<Vec<_>, _> = self
            .columns
            .iter()
            .map(|column| arrow::compute::filter(column, &mask))
            .collect();
        self.columns = filtered.map_err(|e| Error::Invalid(e.to_string()))?;
        self.case_count = mask.true_count();
        Ok(())
    }

    /// Puts the cases in a new order: old case `order[i]` becomes case `i`. `order` must name
    /// every case exactly once.
    pub fn reorder_cases(&mut self, order: &[usize]) -> Result<(), Error> {
        self.check_length(order.len())?;
        let mut seen = vec![false; order.len()];
        for &case in order {
            match seen.get_mut(case) {
                Some(seen) if !*seen => *seen = true,
                _ => {
                    return Err(Error::Invalid(format!(
                        "case order must name every case once: {case} is repeated or out of range"
                    )));
                }
            }
        }
        let indices = UInt64Array::from_iter_values(order.iter().map(|&case| case as u64));
        let taken: Result<Vec<_>, _> = self
            .columns
            .iter()
            .map(|column| arrow::compute::take(column, &indices, None))
            .collect();
        self.columns = taken.map_err(|e| Error::Invalid(e.to_string()))?;
        Ok(())
    }

    /// Builds a new list of cases: entry `i` names the old case that becomes case `i`, or is
    /// `None` for a blank case (system-missing, empty strings). Cases may repeat or drop out.
    pub fn take_cases(&mut self, cases: &[Option<usize>]) -> Result<(), Error> {
        self.columns = self
            .columns
            .iter()
            .map(|column| taken(column, cases))
            .collect::<Result<_, _>>()?;
        self.case_count = cases.len();
        Ok(())
    }

    /// Adds one blank case after the last (system-missing numbers, empty strings), as `take_cases`
    /// with every case and one `None` does. A column this dataset alone holds grows in place, with
    /// room to spare, so many cases added one after another cost the cases added, not the cases
    /// there are; the first one after a copy (such as the one undo keeps) copies each column once.
    pub fn append_blank_case(&mut self) {
        for index in 0..self.columns.len() {
            let column = take_column(&mut self.columns[index]);
            self.columns[index] = match column.as_string_view_opt() {
                Some(array) => {
                    // a string column holds no missing values (see `set_string_cell`)
                    assert!(
                        array.nulls().is_none(),
                        "a string column with missing values"
                    );
                    let (views, buffers, _) = array.clone().into_parts();
                    drop(column);
                    let room = views.len() * 2 + 4096;
                    let mut bytes = editable(views.into_inner(), room);
                    bytes.push(0u128); // length 0: an inline empty string
                    Arc::new(string_column(bytes, buffers))
                }
                None => {
                    debug_assert_eq!(column.data_type(), &DataType::Float64);
                    let cases = column.len();
                    let (values, nulls) = numeric_parts(column);
                    let mut bytes = editable(values.into_inner(), cases + 1024);
                    bytes.push(0.0f64);
                    // the new case is missing; the bytes after the last case's are zero already
                    let missing = nulls.as_ref().map_or(0, NullBuffer::null_count) + 1;
                    let mut present = present_buffer(nulls, cases + 1, cases / 64 + 64);
                    present.as_slice_mut()[cases / 8] &= !(1 << (cases % 8));
                    Arc::new(Float64Array::new(
                        ScalarBuffer::from(bytes),
                        bitmap_counted(present, cases + 1, missing),
                    ))
                }
            };
        }
        self.case_count += 1;
    }

    /// Adds variable `name` of `from`, with its whole dictionary entry, after the existing
    /// variables. Its values come from the cases of `from` that `cases` names, one entry per
    /// case of this dataset; `None` gives a blank value.
    pub fn copy_variable(
        &mut self,
        from: &Dataset,
        name: &str,
        cases: &[Option<usize>],
    ) -> Result<(), Error> {
        let index = from.index_of(name)?;
        self.copy_variable_as(from, name, &from.dict.variables[index].name, cases)
    }

    /// `copy_variable` under the name `new_name`.
    pub fn copy_variable_as(
        &mut self,
        from: &Dataset,
        name: &str,
        new_name: &str,
        cases: &[Option<usize>],
    ) -> Result<(), Error> {
        self.check_length(cases.len())?;
        check_name(new_name)?;
        let index = from.index_of(name)?;
        let mut def = from.dict.variables[index].clone();
        def.name = new_name.to_string();
        if self.variable_index(&def.name).is_some() {
            return Err(Error::DuplicateName(def.name));
        }
        let column = taken(&from.columns[index], cases)?;
        let dict = Arc::make_mut(&mut self.dict);
        dict.names.pushed(&def.name, dict.variables.len());
        dict.variables.push(def);
        self.columns.push(column);
        Ok(())
    }

    /// Changes the width of a string variable; its format becomes A`width`. Every value must
    /// fit in the new width.
    pub fn set_string_width(&mut self, name: &str, width: usize) -> Result<(), Error> {
        let index = self.index_of(name)?;
        let variable = self.variable_at(index);
        let values = variable.string()?;
        if !(1..=MAX_STRING_WIDTH).contains(&width) {
            return Err(Error::Invalid(format!(
                "string width must be 1 to {MAX_STRING_WIDTH}, got {width}"
            )));
        }
        if let Some(value) = values.iter().find(|v| v.len() > width) {
            return Err(Error::Invalid(format!(
                "{name}: value does not fit in {width} bytes: {value}"
            )));
        }
        let def = &mut Arc::make_mut(&mut self.dict).variables[index];
        def.width = Some(width);
        def.format = format!("A{width}");
        Ok(())
    }

    /// Multiple response sets, the weight and filter variables and the split follow the new
    /// name.
    pub fn rename_variable(&mut self, name: &str, new_name: &str) -> Result<(), Error> {
        let index = self.index_of(name)?;
        check_name(new_name)?;
        if self.variable_index(new_name).is_some_and(|i| i != index) {
            return Err(Error::DuplicateName(new_name.to_string()));
        }
        let dict = Arc::make_mut(&mut self.dict);
        let old = std::mem::replace(&mut dict.variables[index].name, new_name.to_string());
        dict.names.renamed(&old, new_name, index);
        let references = dict
            .multiple_response_sets
            .iter_mut()
            .flat_map(|set| &mut set.variables)
            .chain(
                dict.variable_sets
                    .iter_mut()
                    .flat_map(|set| &mut set.variables),
            )
            .chain(&mut dict.weight_variable)
            .chain(&mut dict.filter_variable)
            .chain(dict.split.iter_mut().flat_map(|split| &mut split.variables));
        for reference in references.filter(|r| **r == old) {
            *reference = new_name.to_string();
        }
        Ok(())
    }

    /// Deleted variables leave their multiple response sets, and a set they leave with fewer
    /// than two variables is dropped (a set needs at least two); they stop being the weight
    /// variable, the filter or the split. At least one variable must remain.
    pub fn delete_variables(&mut self, names: &[&str]) -> Result<(), Error> {
        let mut keep = vec![true; self.columns.len()];
        for name in names {
            keep[self.index_of(name)?] = false;
        }
        if !keep.contains(&true) {
            return Err(Error::Invalid("cannot delete every variable".to_string()));
        }
        let dict = Arc::make_mut(&mut self.dict);
        dict.names = Default::default();
        let mut kept = keep.iter();
        dict.variables.retain(|_| *kept.next().unwrap());
        let mut kept = keep.iter();
        self.columns.retain(|_| *kept.next().unwrap());
        drop_dangling_references(dict);
        Ok(())
    }

    /// Keeps only the named variables, in the order given. Each name may occur once and at
    /// least one is needed. References to the other variables end as in `delete_variables`.
    pub fn keep_variables(&mut self, names: &[&str]) -> Result<(), Error> {
        let mut indices = Vec::with_capacity(names.len());
        let mut seen = vec![false; self.columns.len()];
        for name in names {
            let index = self.index_of(name)?;
            if std::mem::replace(&mut seen[index], true) {
                return Err(Error::DuplicateName(name.to_string()));
            }
            indices.push(index);
        }
        if indices.is_empty() {
            return Err(Error::Invalid("cannot delete every variable".to_string()));
        }
        let dict = Arc::make_mut(&mut self.dict);
        dict.names = Default::default();
        dict.variables = indices
            .iter()
            .map(|&index| dict.variables[index].clone())
            .collect();
        self.columns = indices
            .iter()
            .map(|&index| self.columns[index].clone())
            .collect();
        drop_dangling_references(dict);
        Ok(())
    }

    /// `None` turns weighting off. The weight variable must be numeric.
    pub fn set_weight_variable(&mut self, name: Option<&str>) -> Result<(), Error> {
        let weight = match name {
            Some(name) => {
                let def = &self.dict.variables[self.index_of(name)?];
                if def.width.is_some() {
                    return Err(def.wrong_type("numeric"));
                }
                Some(def.name.clone())
            }
            None => None,
        };
        Arc::make_mut(&mut self.dict).weight_variable = weight;
        Ok(())
    }

    /// Sets or (with `None`) turns off the split. The variables must exist; they are stored as
    /// the dictionary spells them.
    pub fn set_split_file(&mut self, split: Option<SplitFile>) -> Result<(), Error> {
        let split = match split {
            Some(mut split) => {
                for name in &mut split.variables {
                    *name = self.dict.variables[self.index_of(name)?].name.clone();
                }
                Some(split)
            }
            None => None,
        };
        Arc::make_mut(&mut self.dict).split = split;
        Ok(())
    }

    /// Sets or (with `None`) turns off the filter. The variable must be numeric.
    pub fn set_filter_variable(&mut self, name: Option<&str>) -> Result<(), Error> {
        let filter = match name {
            Some(name) => {
                let def = &self.dict.variables[self.index_of(name)?];
                if def.width.is_some() {
                    return Err(def.wrong_type("numeric"));
                }
                Some(def.name.clone())
            }
            None => None,
        };
        Arc::make_mut(&mut self.dict).filter_variable = filter;
        Ok(())
    }

    /// Adds a multiple response set, or replaces the set of the same name (names compare
    /// without regard to case). The name is "$" followed by a valid variable name. The set
    /// has at least two different variables of one type; they are stored as the dictionary
    /// spells them. A dichotomy set has a counted value, a whole number for numeric variables
    /// or a text no wider than the narrowest string variable; a category set has none.
    pub fn set_multiple_response_set(&mut self, set: MultipleResponseSet) -> Result<(), Error> {
        let invalid = |why: String| Err(Error::Invalid(format!("{}: {why}", set.name)));
        let rest = set.name.strip_prefix('$').unwrap_or("");
        if !set.name.starts_with('$')
            || set.name.len() > MAX_NAME_BYTES
            || check_name(rest).is_err()
        {
            return Err(Error::Invalid(format!(
                "invalid name of a multiple response set: {} (a set name is $ followed by a variable name)",
                set.name
            )));
        }
        if !matches!(set.kind, "dichotomy" | "category") {
            return invalid(format!("unknown kind of set {}", set.kind));
        }
        if set.counted_value_labels && set.kind != "dichotomy" {
            return invalid("only a dichotomy set labels its categories by counted value".into());
        }
        if set.label_from_variables && !set.counted_value_labels {
            return invalid("a label from the variables needs counted value labels".into());
        }
        if set.variables.len() < 2 {
            return invalid("a set needs at least two variables".into());
        }
        let mut defs: Vec<&VariableDef> = Vec::with_capacity(set.variables.len());
        for name in &set.variables {
            let def = &self.dict.variables[self.index_of(name)?];
            if defs.iter().any(|d| d.name == def.name) {
                return invalid(format!("{} is listed twice", def.name));
            }
            if def.width.is_some() != defs.first().unwrap_or(&def).width.is_some() {
                return invalid(format!(
                    "{} and {} differ in type; the variables of a set are all numeric or all strings",
                    defs[0].name, def.name
                ));
            }
            defs.push(def);
        }
        let variables = defs.iter().map(|d| d.name.clone()).collect();
        let narrowest = defs.iter().filter_map(|d| d.width).min();
        let counted_value = match (set.kind, &set.counted_value, narrowest) {
            ("category", None, _) => None,
            ("category", Some(_), _) => {
                return invalid("a category set has no counted value".into());
            }
            (_, None, _) => return invalid("a dichotomy set needs a counted value".into()),
            (_, Some(text), None) => match text.trim().parse::<f64>() {
                Ok(v) if v.fract() == 0.0 && v.abs() < 9.0e15 => Some((v as i64).to_string()),
                _ => {
                    return invalid(format!(
                        "the counted value of numeric variables must be a whole number, not {text}"
                    ));
                }
            },
            (_, Some(text), Some(narrowest)) => {
                let text = text.trim_end_matches(' ');
                if text.len() > narrowest {
                    return invalid(format!(
                        "the counted value '{text}' is wider than {narrowest} bytes, the width of the narrowest variable"
                    ));
                }
                Some(text.to_string())
            }
        };
        let set = MultipleResponseSet {
            variables,
            counted_value,
            ..set
        };
        let sets = &mut Arc::make_mut(&mut self.dict).multiple_response_sets;
        match sets
            .iter_mut()
            .find(|known| same_name(&known.name, &set.name))
        {
            Some(known) => *known = set,
            None => sets.push(set),
        }
        Ok(())
    }

    /// Removes the named multiple response sets (names compare without regard to case). An
    /// unknown name is an error and removes nothing.
    pub fn delete_multiple_response_sets(&mut self, names: &[&str]) -> Result<(), Error> {
        let sets = &self.dict.multiple_response_sets;
        if let Some(name) = names
            .iter()
            .find(|name| !sets.iter().any(|set| same_name(&set.name, name)))
        {
            return Err(Error::Invalid(format!(
                "unknown multiple response set {name}"
            )));
        }
        Arc::make_mut(&mut self.dict)
            .multiple_response_sets
            .retain(|set| !names.iter().any(|name| same_name(&set.name, name)));
        Ok(())
    }

    /// The definition of a variable to change. Not its name: `rename_variable` does that and keeps
    /// the name index.
    pub(crate) fn def_mut(&mut self, name: &str) -> Result<&mut VariableDef, Error> {
        let index = self.index_of(name)?;
        Ok(&mut Arc::make_mut(&mut self.dict).variables[index])
    }

    fn check_case(&self, case: usize) -> Result<(), Error> {
        let cases = self.case_count;
        match case < cases {
            true => Ok(()),
            false => Err(Error::Invalid(format!(
                "case {} is past the {cases} cases",
                case + 1
            ))),
        }
    }

    fn check_length(&self, actual: usize) -> Result<(), Error> {
        let expected = self.case_count;
        if actual == expected {
            Ok(())
        } else {
            Err(Error::LengthMismatch { expected, actual })
        }
    }

    fn add_variable(
        &mut self,
        name: &str,
        format: String,
        width: Option<usize>,
        measure: Measure,
        column: ArrayRef,
    ) -> Result<(), Error> {
        check_name(name)?;
        let dict = Arc::make_mut(&mut self.dict);
        dict.names.pushed(name, dict.variables.len());
        dict.variables.push(VariableDef {
            name: name.to_string(),
            label: None,
            format,
            width,
            measure,
            value_labels: Vec::new(),
            missing: MissingValues::None,
            extras: Default::default(),
        });
        self.columns.push(column);
        Ok(())
    }
}

/// Takes a column out of its slot, so the slot no longer holds its buffers; the caller puts a
/// column back, with nothing that can fail in between.
fn take_column(slot: &mut ArrayRef) -> ArrayRef {
    std::mem::replace(slot, Arc::new(Float64Array::new_null(0)))
}

/// The values and the missing-value bitmap of a numeric column, held by nothing else than the
/// caller when the column was not shared.
fn numeric_parts(column: ArrayRef) -> (ScalarBuffer<f64>, Option<NullBuffer>) {
    let array = column
        .as_primitive::<arrow::datatypes::Float64Type>()
        .clone();
    drop(column);
    let (_, values, nulls) = array.into_parts();
    (values, nulls)
}

/// `buffer` as one that can change in place. When something else also holds it (an undo copy of
/// the dataset, a slice) or it came from outside arrow, its bytes are copied once, with `spare`
/// bytes of room to grow.
fn editable(buffer: Buffer, spare: usize) -> MutableBuffer {
    buffer.into_mutable().unwrap_or_else(|shared| {
        let mut own = MutableBuffer::with_capacity(shared.len() + spare);
        own.extend_from_slice(shared.as_slice());
        own
    })
}

/// The bitmap of a column's present values (one bit a case, set: present) as a buffer that
/// changes in place and has the bytes of `bits` bits, with `spare` bytes of room to grow. The
/// bits past the old ones are zero. A column held by this dataset alone keeps its buffer; else
/// the bytes are copied once.
fn present_buffer(nulls: Option<NullBuffer>, bits: usize, spare: usize) -> MutableBuffer {
    let bytes = bits.div_ceil(8);
    let mut own = match nulls {
        Some(nulls) if nulls.offset() == 0 => editable(nulls.into_inner().into_inner(), spare),
        Some(nulls) => editable(nulls.inner().sliced(), spare),
        None => {
            let mut all = MutableBuffer::with_capacity(bytes + spare);
            all.resize(bytes, 0xff);
            all
        }
    };
    own.resize(bytes, 0);
    own
}

/// The bitmap as a null buffer, or none when every case is present.
fn bitmap(present: MutableBuffer, cases: usize) -> Option<NullBuffer> {
    let nulls = NullBuffer::new(BooleanBuffer::new(present.into(), 0, cases));
    (nulls.null_count() > 0).then_some(nulls)
}

/// `bitmap` for a caller that knows how many of the `cases` are missing, so that the bits are
/// not counted again: a change of one case would otherwise cost a pass over the whole bitmap
/// (about 15 microseconds a column at 1,000,000 cases).
fn bitmap_counted(present: MutableBuffer, cases: usize, missing: usize) -> Option<NullBuffer> {
    let bits = BooleanBuffer::new(present.into(), 0, cases);
    debug_assert_eq!(bits.count_set_bits(), cases - missing);
    // SAFETY: `missing` is the number of cases whose bit is not set: the callers take it from
    // the column before the change and add or take away the one case whose bit they changed
    // (checked against the count of the bits in debug builds and by the model test).
    (missing > 0).then(|| unsafe { NullBuffer::new_unchecked(bits, missing) })
}

/// A data block is not grown past this; the next text goes in a new one.
const BLOCK_LIMIT: usize = 16 << 20;

/// Puts the bytes of a text longer than 12 at the end of the last data block when this dataset
/// alone holds it (the views already made point only before the end), else in a new block. The
/// old text of an edited case stays in its block until the column is rebuilt.
fn place(buffers: &mut Vec<Buffer>, bytes: &[u8]) -> (u32, u32) {
    if let Some(last) = buffers.pop() {
        match last.into_mutable() {
            Ok(mut own) if own.len() + bytes.len() <= BLOCK_LIMIT => {
                let offset = own.len();
                own.extend_from_slice(bytes);
                buffers.push(own.into());
                return (buffers.len() as u32 - 1, offset as u32);
            }
            Ok(own) => buffers.push(own.into()),
            Err(shared) => buffers.push(shared),
        }
    }
    buffers.push(Buffer::from_slice_ref(bytes));
    (buffers.len() as u32 - 1, 0)
}

/// A string column from its views and data blocks, without the pass over every view that
/// `StringViewArray::try_new` makes.
fn string_column(views: MutableBuffer, buffers: Vec<Buffer>) -> StringViewArray {
    // SAFETY: the views are those of a valid column with the same blocks in the same order (a
    // block only gets bytes added at its end), plus one the callers made with `make_view` from a
    // `&str` they put in a block (or inline), or an empty inline one; there are no nulls.
    unsafe { StringViewArray::new_unchecked(ScalarBuffer::from(views), buffers, None) }
}

/// The values of `column` at `cases`; `None` is a blank value. String columns hold no nulls,
/// so a blank string is an empty one.
fn taken(column: &ArrayRef, cases: &[Option<usize>]) -> Result<ArrayRef, Error> {
    if let Some(&case) = cases.iter().flatten().find(|&&case| case >= column.len()) {
        return Err(Error::Invalid(format!(
            "case {case} is out of range: there are {} cases",
            column.len()
        )));
    }
    if let Some(strings) = column.as_string_view_opt() {
        let values = cases
            .iter()
            .map(|case| case.map_or("", |c| strings.value(c)));
        return Ok(Arc::new(StringViewArray::from_iter_values(values)));
    }
    let indices = UInt64Array::from_iter(cases.iter().map(|case| case.map(|c| c as u64)));
    arrow::compute::take(column, &indices, None).map_err(|e| Error::Invalid(e.to_string()))
}

fn drop_dangling_references(dict: &mut Dictionary) {
    let variables = &dict.variables;
    let exists = |name: &String| variables.iter().any(|v| v.name == *name);
    // a set a deletion leaves with fewer than two variables is no set; one that had fewer
    // before (read from a file) is left as it is
    let mut dropped = Vec::new();
    for set in &mut dict.multiple_response_sets {
        let before = set.variables.len();
        set.variables.retain(exists);
        if set.variables.len() < before && set.variables.len() < 2 {
            dropped.push(set.name.clone());
        }
    }
    dict.multiple_response_sets
        .retain(|set| !dropped.contains(&set.name));
    for set in &mut dict.variable_sets {
        set.variables.retain(exists);
    }
    if !dict.weight_variable.as_ref().is_some_and(exists) {
        dict.weight_variable = None;
    }
    if !dict.filter_variable.as_ref().is_some_and(exists) {
        dict.filter_variable = None;
    }
    if !dict.split.iter().flat_map(|s| &s.variables).all(exists) {
        dict.split = None;
    }
}

/// A string value of the dictionary (value label key, missing value) without its padding, or an
/// error when it is longer than `width` bytes.
fn fitting(value: &str, width: usize, def: &VariableDef) -> Result<String, Error> {
    let value = value.trim_end_matches(' ');
    if value.len() > width {
        return Err(Error::Invalid(format!(
            "{}: value longer than {width} bytes: {value}",
            def.name
        )));
    }
    Ok(value.to_string())
}

/// Whether `name` can name a variable of a data file.
pub fn is_valid_name(name: &str) -> bool {
    check_name(name).is_ok()
}

fn check_name(name: &str) -> Result<(), Error> {
    let mut chars = name.chars();
    // "$" starts system variables; "#" scratch variables, which a file never holds
    let valid = chars
        .next()
        .is_some_and(|c| c.is_alphabetic() || c == '@' || c == '#')
        && chars.all(|c| c.is_alphanumeric() || "_.$#@".contains(c))
        && name.len() <= MAX_NAME_BYTES
        && !name.ends_with('.')
        && !RESERVED_WORDS.iter().any(|word| same_name(word, name));
    if valid {
        Ok(())
    } else {
        Err(Error::InvalidName(name.to_string()))
    }
}

#[cfg(test)]
mod grow_tests {
    use super::*;

    #[derive(Clone)]
    struct Model {
        numbers: Vec<Option<f64>>,
        texts: Vec<String>,
    }

    fn check(data: &Dataset, model: &Model, what: &str) {
        for column in &data.columns {
            if let Some(strings) = column.as_string_view_opt() {
                // the views must be what a checked construction accepts
                let (views, buffers, nulls) = strings.clone().into_parts();
                StringViewArray::try_new(views, buffers, nulls).unwrap_or_else(|e| {
                    panic!("{what}: invalid views: {e}");
                });
            }
        }
        assert_eq!(data.case_count(), model.numbers.len(), "{what}");
        // the bitmap of missing values counts the same cases as the model
        let numbers = data.columns[data.variable_index("n").unwrap()].clone();
        let missing = model.numbers.iter().filter(|v| v.is_none()).count();
        assert_eq!(numbers.null_count(), missing, "{what}");
        // the count the column keeps is what its bits say
        if let Some(nulls) = numbers.nulls() {
            assert_eq!(
                nulls.len() - nulls.inner().count_set_bits(),
                missing,
                "{what}"
            );
        }
        assert_eq!(numbers.len(), model.numbers.len(), "{what}");
        let numbers: Vec<Option<u64>> = data
            .variable("n")
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .map(|v| v.map(f64::to_bits))
            .collect();
        let want: Vec<Option<u64>> = model.numbers.iter().map(|v| v.map(f64::to_bits)).collect();
        assert_eq!(numbers, want, "{what}");
        let texts: Vec<&str> = data
            .variable("s")
            .unwrap()
            .string()
            .unwrap()
            .iter()
            .collect();
        assert_eq!(texts, model.texts, "{what}");
    }

    fn start() -> (Dataset, Model) {
        let mut data = Dataset::new(5);
        let numbers: Vec<Option<f64>> = vec![Some(1.0), None, Some(3.0), Some(4.0), Some(5.0)];
        data.set_numeric_values("n", numbers.clone()).unwrap();
        let texts: Vec<String> = [
            "a",
            "",
            "twelve bytes",
            "thirteen byte",
            "a longer text of 30 bytes ok",
        ]
        .map(String::from)
        .to_vec();
        data.set_string_values("s", 40, texts.clone()).unwrap();
        (data, Model { numbers, texts })
    }

    /// Edits and appended cases agree with plain vectors after every step, a copy taken in the
    /// middle keeps what it had, and a slice (which does not start at its buffers' start) edits
    /// and grows too.
    #[test]
    fn cells_and_blank_cases_in_place_agree_with_plain_vectors() {
        let (mut data, mut model) = start();
        let mut held: Vec<(Dataset, Model)> = Vec::new();
        let mut seed = 12345u64;
        let mut next = move |limit: usize| {
            seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((seed >> 33) as usize) % limit
        };
        for step in 0..400 {
            let what = format!("step {step}");
            match next(9) {
                0 | 1 => {
                    data.append_blank_case();
                    model.numbers.push(None);
                    model.texts.push(String::new());
                }
                2 | 3 => {
                    let case = next(model.numbers.len());
                    let value = (next(4) != 0).then(|| next(1000) as f64 / 8.0);
                    data.set_numeric_cell("n", case, value).unwrap();
                    model.numbers[case] = value;
                }
                4..=6 => {
                    let case = next(model.numbers.len());
                    // lengths around the 12 bytes an inline view holds, and past it
                    let length = [0, 1, 11, 12, 13, 14, 25, 40][next(8)];
                    let text: String = (0..length)
                        .map(|i| (b'a' + ((i + step) % 26) as u8) as char)
                        .collect();
                    data.set_string_cell("s", case, &text).unwrap();
                    model.texts[case] = text;
                }
                7 => held.push((data.clone(), model.clone())),
                _ => {
                    let cut = next(3).min(model.numbers.len() - 1);
                    let length = model.numbers.len() - cut;
                    data = data.slice(cut, length);
                    model.numbers.drain(..cut);
                    model.texts.drain(..cut);
                }
            }
            check(&data, &model, &what);
        }
        assert!(held.len() > 10);
        for (i, (copy, was)) in held.iter().enumerate() {
            check(copy, was, &format!("copy {i} after the later edits"));
        }
    }

    /// A column with no missing value has no bitmap; the bits made for it are all set, and the
    /// case added after it, in each place of a byte, must still be missing, as must one after.
    #[test]
    fn a_blank_case_after_a_column_without_missing_values_is_missing() {
        for cases in 1..=20usize {
            let mut data = Dataset::new(cases);
            data.set_numeric_values("n", (0..cases).map(|i| Some(i as f64)).collect())
                .unwrap();
            let mut model: Vec<Option<f64>> = (0..cases).map(|i| Some(i as f64)).collect();
            // missing and back again leaves no bitmap at all
            data.set_numeric_cell("n", 0, None).unwrap();
            data.set_numeric_cell("n", 0, Some(0.0)).unwrap();
            assert_eq!(data.columns[0].null_count(), 0);
            let read = |data: &Dataset| -> Vec<Option<u64>> {
                data.variable("n")
                    .unwrap()
                    .numeric()
                    .unwrap()
                    .iter()
                    .map(|v| v.map(f64::to_bits))
                    .collect()
            };
            let bits = |model: &[Option<f64>]| -> Vec<Option<u64>> {
                model.iter().map(|v| v.map(f64::to_bits)).collect()
            };
            for round in 0..3 {
                data.append_blank_case();
                model.push(None);
                assert_eq!(read(&data), bits(&model), "{cases} cases, round {round}");
                // a value into the added case and back to missing
                let last = model.len() - 1;
                data.set_numeric_cell("n", last, Some(7.0)).unwrap();
                model[last] = Some(7.0);
                assert_eq!(
                    read(&data),
                    bits(&model),
                    "{cases} cases, round {round}, set"
                );
                data.set_numeric_cell("n", last, None).unwrap();
                model[last] = None;
                assert_eq!(
                    read(&data),
                    bits(&model),
                    "{cases} cases, round {round}, unset"
                );
            }
        }
    }

    #[test]
    fn a_text_edit_that_does_not_fit_in_a_view_goes_to_a_new_block_when_the_last_is_shared() {
        let (mut data, _) = start();
        let copy = data.clone();
        data.set_string_cell("s", 0, "this one is long enough for a block")
            .unwrap();
        assert_eq!(
            copy.variable("s").unwrap().string().unwrap().iter().next(),
            Some("a")
        );
        let again = data.clone();
        data.set_string_cell("s", 1, "and a second one that is long too")
            .unwrap();
        let first: Vec<&str> = again
            .variable("s")
            .unwrap()
            .string()
            .unwrap()
            .iter()
            .collect();
        assert_eq!(first[1], "");
        assert_eq!(first[0], "this one is long enough for a block");
    }
}
