//! Matrix data files for the procedures that read or write them through MATRIX=IN and
//! MATRIX=OUT (REGRESSION, PARTIAL CORR, RELIABILITY, ONEWAY).
//!
//! The file: the split variables, ROWTYPE_ (A8), for ONEWAY its independent variable,
//! VARNAME_ (as wide as the longest variable name, at least A8) and the variables (F10.4).
//! The layout is that of MATRIX DATA, so a file made there reads the same as one written here.
//! N is one record without a VARNAME_ when every coefficient rests on the same number of cases
//! and a matrix of records (with the variable names) when pairwise missing values make them
//! differ.
//!
//! Choices where the manual is silent:
//! - A reader takes the numeric variables after VARNAME_ as the variables of the file and the
//!   variables before ROWTYPE_ as split variables: a file of several split groups gives the
//!   rows of the group that runs. A triangle fills the other half.
//! - Records of types the procedure does not know are skipped.

use crate::cluster::value_text;
use crate::crosstabs::Key;
use crate::matrix::Matrix;
use crate::{Engine, Error, Table};
use statscraft_data::{Dataset, Values};
use statscraft_syntax::Command;

/// Matrix records to write: a type, the VARNAME_ and the values (NaN is missing).
pub(crate) struct MatrixRows {
    pub names: Vec<String>,
    pub labels: Vec<Option<String>>,
    /// Variables between ROWTYPE_ and VARNAME_ (ONEWAY's independent variable, MANOVA's
    /// factors): each with its name and its value in every record.
    pub factors: Vec<(String, Vec<Option<f64>>)>,
    pub rows: Vec<(String, String, Vec<f64>)>,
}

impl MatrixRows {
    pub(crate) fn new(names: Vec<String>, labels: Vec<Option<String>>) -> Self {
        Self {
            names,
            labels,
            factors: Vec::new(),
            rows: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, kind: &str, varname: &str, values: Vec<f64>) {
        self.rows
            .push((kind.to_string(), varname.to_string(), values));
    }

    /// The records of a square matrix, one per variable.
    pub(crate) fn matrix(&mut self, kind: &str, m: &Matrix) {
        for (i, name) in self.names.clone().iter().enumerate() {
            self.push(kind, name, m[i].clone());
        }
    }

    /// N: one record when the counts of all pairs agree, else a matrix.
    pub(crate) fn counts(&mut self, n: &Matrix) {
        self.counts_as("N", n);
    }

    /// Counts as records of `kind`: one vector when all are equal, else a matrix.
    pub(crate) fn counts_as(&mut self, kind: &str, n: &Matrix) {
        let first = n.first().and_then(|r| r.first()).copied();
        if n.iter().flatten().all(|v| Some(*v) == first) {
            let row = vec![first.unwrap_or(f64::NAN); self.names.len()];
            self.push(kind, "", row);
        } else {
            self.matrix(kind, n);
        }
    }
}

/// The records of a matrix data file read for one split group.
pub(crate) struct Materials {
    pub data: Dataset,
    rows: Vec<usize>,
    rowtype: String,
    varname: String,
    /// The variables of the file, in its order.
    pub all: Vec<String>,
}

impl Materials {
    fn of_kind<'a>(&'a self, kind: &'a str) -> impl Iterator<Item = usize> + 'a {
        self.rows.iter().copied().filter(move |&r| {
            let var = self.data.variable(&self.rowtype).expect("ROWTYPE_");
            value_text(&var, r).eq_ignore_ascii_case(kind)
        })
    }

    fn number(&self, name: &str, row: usize) -> f64 {
        match self.data.variable(name).map(|v| v.values()) {
            Ok(Values::Numeric(v)) => v.get(row).unwrap_or(f64::NAN),
            _ => f64::NAN,
        }
    }

    /// The records of `kind` that have a value of the variable `factor`, each with that value
    /// and its values over `names`, in the order of the file.
    pub(crate) fn leveled(
        &self,
        kind: &str,
        factor: &str,
        names: &[String],
    ) -> Vec<(f64, Vec<f64>)> {
        self.of_kind(kind)
            .filter_map(|r| {
                let level = self.number(factor, r);
                level
                    .is_finite()
                    .then(|| (level, names.iter().map(|n| self.number(n, r)).collect()))
            })
            .collect()
    }

    /// The variables between ROWTYPE_ and VARNAME_, in the order of the file.
    pub(crate) fn grouping_names(&self) -> Vec<String> {
        let names: Vec<&str> = self.data.variable_names().collect();
        let at = |n: &str| names.iter().position(|x| *x == n);
        match (at(&self.rowtype), at(&self.varname)) {
            (Some(r), Some(v)) if v > r => names[r + 1..v].iter().map(|n| n.to_string()).collect(),
            _ => Vec::new(),
        }
    }

    /// Every record of `kind` with its values of the grouping variables `groups` (None where
    /// missing) and of the variables `names`, in the order of the file.
    pub(crate) fn records(
        &self,
        kind: &str,
        groups: &[String],
        names: &[String],
    ) -> Vec<(Vec<Option<f64>>, Vec<f64>)> {
        self.of_kind(kind)
            .map(|r| {
                (
                    groups
                        .iter()
                        .map(|g| Some(self.number(g, r)).filter(|v| v.is_finite()))
                        .collect(),
                    names.iter().map(|n| self.number(n, r)).collect(),
                )
            })
            .collect()
    }

    /// How many variables stand between ROWTYPE_ and VARNAME_.
    pub(crate) fn grouping_count(&self) -> usize {
        let names: Vec<&str> = self.data.variable_names().collect();
        let at = |n: &str| names.iter().position(|x| *x == n);
        match (at(&self.rowtype), at(&self.varname)) {
            (Some(r), Some(v)) if v > r => v - r - 1,
            _ => 0,
        }
    }

    /// Whether `name` stands between ROWTYPE_ and VARNAME_ (a grouping variable).
    pub(crate) fn is_grouping(&self, name: &str) -> bool {
        let names: Vec<&str> = self.data.variable_names().collect();
        let at = |n: &str| names.iter().position(|x| x.eq_ignore_ascii_case(n));
        match (at(&self.rowtype), at(name), at(&self.varname)) {
            (Some(r), Some(f), Some(v)) => r < f && f < v,
            _ => false,
        }
    }

    /// An error when the file has variables between ROWTYPE_ and VARNAME_ (grouping
    /// variables), which this command does not read as split variables yet.
    pub(crate) fn no_grouping(&self, who: &str) -> Result<(), Error> {
        let names: Vec<&str> = self.data.variable_names().collect();
        let at = |n: &str| names.iter().position(|x| *x == n);
        let (Some(r), Some(v)) = (at(&self.rowtype), at(&self.varname)) else {
            return Ok(());
        };
        match names.get(r + 1..v) {
            Some([first, ..]) => Err(Error(format!(
                "{who} /MATRIX=IN: the matrix file has the variable {first} between ROWTYPE_ and VARNAME_ (grouping variables), which is not supported"
            ))),
            _ => Ok(()),
        }
    }

    /// The first record of `kind` as a vector over `names`; None when there is none.
    pub(crate) fn vector(&self, kind: &str, names: &[String]) -> Option<Vec<f64>> {
        let row = self.of_kind(kind).next()?;
        Some(names.iter().map(|n| self.number(n, row)).collect())
    }

    /// The records of `kind` as a square matrix over `names`, rows picked by VARNAME_ and a
    /// triangle mirrored; None when there are no such records.
    pub(crate) fn matrix(&self, kind: &str, names: &[String]) -> Result<Option<Matrix>, String> {
        self.matrix_where(kind, names, |_| true)
    }

    /// The records of `kind` of one group as a square matrix over `names`: those whose grouping
    /// variable `factor` has the value `level`, or none when `level` is None.
    pub(crate) fn matrix_of_group(
        &self,
        kind: &str,
        factor: &str,
        level: Option<f64>,
        names: &[String],
    ) -> Result<Option<Matrix>, String> {
        self.matrix_where(kind, names, |r| {
            let v = self.number(factor, r);
            match level {
                Some(l) => v == l,
                None => !v.is_finite(),
            }
        })
    }

    fn matrix_where(
        &self,
        kind: &str,
        names: &[String],
        keep: impl Fn(usize) -> bool,
    ) -> Result<Option<Matrix>, String> {
        let varname = self.data.variable(&self.varname).expect("VARNAME_");
        let rows: Vec<(String, usize)> = self
            .of_kind(kind)
            .filter(|&r| keep(r))
            .map(|r| (value_text(&varname, r).to_uppercase(), r))
            .collect();
        if rows.is_empty() {
            return Ok(None);
        }
        let p = names.len();
        let mut m = vec![vec![f64::NAN; p]; p];
        for (i, name) in names.iter().enumerate() {
            if let Some((_, row)) = rows.iter().find(|(v, _)| *v == name.to_uppercase()) {
                for (j, other) in names.iter().enumerate() {
                    m[i][j] = self.number(other, *row);
                }
            }
        }
        let seen = m.clone();
        for (i, row) in m.iter_mut().enumerate() {
            for (j, v) in row.iter_mut().enumerate() {
                if v.is_nan() {
                    *v = seen[j][i];
                }
            }
        }
        if let Some((i, j)) = (0..p)
            .flat_map(|i| (0..p).map(move |j| (i, j)))
            .find(|&(i, j)| m[i][j].is_nan())
        {
            return Err(format!(
                "the matrix has no {kind} value for {} with {}",
                names[i], names[j]
            ));
        }
        Ok(Some(m))
    }

    /// N as the count behind each pair: a matrix of records as it is, a single record as the
    /// smaller count of the two variables.
    pub(crate) fn counts(&self, names: &[String]) -> Result<Option<Matrix>, String> {
        self.counts_of("N", names)
    }

    /// The records of `kind` read as counts: a matrix, or a vector whose pairs take the
    /// smaller count.
    pub(crate) fn counts_of(&self, kind: &str, names: &[String]) -> Result<Option<Matrix>, String> {
        let varname = self.data.variable(&self.varname).expect("VARNAME_");
        let by_variable = self
            .of_kind(kind)
            .any(|r| !value_text(&varname, r).trim().is_empty());
        if by_variable {
            return self.matrix(kind, names);
        }
        Ok(self.vector(kind, names).map(|n| {
            names
                .iter()
                .enumerate()
                .map(|(i, _)| (0..names.len()).map(|j| n[i].min(n[j])).collect())
                .collect()
        }))
    }
}

impl Engine {
    /// Runs a procedure whose runs (one per split group) each leave a matrix for MATRIX=OUT,
    /// and writes them to `target` when it is done. Nothing stays behind when it fails.
    pub(crate) fn procedure_with_matrix_out(
        &mut self,
        command: &Command,
        target: &Option<String>,
    ) -> Result<Vec<Table>, Error> {
        let split = self.active()?.split_file().cloned();
        self.matrix_parts = (split, Vec::new());
        match self.procedure(command) {
            Ok(tables) => {
                self.finish_matrix_out(target)?;
                Ok(tables)
            }
            Err(error) => {
                self.matrix_parts = (None, Vec::new());
                Err(error)
            }
        }
    }

    /// An error unless the split file in effect covers the split variables a matrix file was
    /// written with (the variables before ROWTYPE_, at `rowtype`) wherever the file holds more
    /// than one of their groups. The manual asks for the
    /// same split file when the file is read; without it one group would pass for all.
    pub(crate) fn same_split(
        &self,
        who: &str,
        data: &Dataset,
        rowtype: usize,
    ) -> Result<(), Error> {
        let split_now = |name: &str| {
            self.split_group
                .as_ref()
                .is_some_and(|s| s.iter().any(|(n, _)| n.eq_ignore_ascii_case(name)))
        };
        // a file left with one group (say by SELECT IF) is no longer ambiguous
        let cases = data.case_count();
        match data
            .variables()
            .take(rowtype)
            .find(|v| {
                !split_now(v.name())
                    && match v.values() {
                        Values::Numeric(x) => (1..cases).any(|k| x.get(k) != x.get(0)),
                        Values::String(x) => (1..cases).any(|k| x.get(k) != x.get(0)),
                    }
            })
            .map(|v| v.name().to_string())
        {
            Some(name) => Err(Error(format!(
                "{who}: the matrix file was written by split-file groups of {name}; read it with SPLIT FILE by the same variables"
            ))),
            None => Ok(()),
        }
    }

    /// The rows of a matrix file that belong to the split group that runs, after checking the
    /// file's split variables with `same_split`. `from_file` is false for `*`, whose cases are
    /// the group's already.
    pub(crate) fn split_rows(
        &self,
        who: &str,
        data: &Dataset,
        rowtype: usize,
        from_file: bool,
    ) -> Result<Vec<usize>, Error> {
        self.same_split(who, data, rowtype)?;
        // a file of several split groups: the rows of the group that runs; only the variables
        // before ROWTYPE_ are split variables of the file
        let group: Vec<(String, Option<Key>)> = match (from_file, &self.split_group) {
            (true, Some(split)) => split
                .iter()
                .filter(|(name, _)| data.variable_index(name).is_some_and(|i| i < rowtype))
                .cloned()
                .collect(),
            _ => Vec::new(),
        };
        let in_group = |case: usize| {
            group.iter().all(|(name, key)| {
                let Ok(v) = data.variable(name) else {
                    return false;
                };
                match (v.values(), key) {
                    (Values::Numeric(values), Some(Key::Number(x))) => values.get(case) == Some(*x),
                    (Values::Numeric(values), None) => values.get(case).is_none(),
                    (Values::String(values), Some(Key::Text(x))) => {
                        values.get(case).trim_end() == x.trim_end()
                    }
                    _ => false,
                }
            })
        };
        Ok((0..data.case_count()).filter(|&c| in_group(c)).collect())
    }

    /// The matrix materials MATRIX=IN names: the active dataset for `*`, else the file or
    /// dataset. `who` names the command in messages.
    pub(crate) fn matrix_materials(
        &self,
        who: &str,
        source: Option<&String>,
    ) -> Result<Materials, Error> {
        let data = match source {
            None => self.active()?.clone(),
            Some(name) => self.data_file(name)?,
        };
        let string = |name: &str| {
            data.variables()
                .find(|v| v.name().eq_ignore_ascii_case(name) && v.is_string())
                .map(|v| v.name().to_string())
                .ok_or_else(|| {
                    Error(format!(
                        "{who} /MATRIX=IN needs the string variable {name} in the matrix file"
                    ))
                })
        };
        let (rowtype, varname) = (string("ROWTYPE_")?, string("VARNAME_")?);
        let at = |name: &str| data.variable_index(name).expect("found");
        let all: Vec<String> = data
            .variables()
            .skip(at(&varname) + 1)
            .filter(|v| !v.is_string())
            .map(|v| v.name().to_string())
            .collect();
        let rows = self.split_rows(who, &data, at(&rowtype), source.is_some())?;
        Ok(Materials {
            data,
            rows,
            rowtype,
            varname,
            all,
        })
    }

    /// The matrix file of one run: the records, with the split variables of the group in
    /// front of them.
    pub(crate) fn matrix_part(&self, who: &str, m: &MatrixRows) -> Result<Dataset, Error> {
        let n = m.rows.len();
        let mut part = Dataset::new(n);
        part.set_string_values("ROWTYPE_", 8, m.rows.iter().map(|r| r.0.clone()).collect())?;
        for (name, values) in &m.factors {
            part.set_numeric_values(name, values.clone())?;
        }
        let width = m
            .names
            .iter()
            .map(String::len)
            .chain(m.rows.iter().map(|r| r.1.len()))
            .max()
            .unwrap_or(0)
            .max(8);
        part.set_string_values(
            "VARNAME_",
            width,
            m.rows.iter().map(|r| r.1.clone()).collect(),
        )?;
        for (j, name) in m.names.iter().enumerate() {
            let values = m
                .rows
                .iter()
                .map(|r| Some(r.2[j]).filter(|v| v.is_finite()));
            part.set_numeric_values(name, values.collect())?;
            part.set_format(name, "F10.4")?;
            part.set_variable_label(name, m.labels[j].as_deref())?;
        }
        self.after_split_values(who, part)
    }

    /// The matrix file of a factor-loading matrix (FACTOR's FAC type): ROWTYPE_ FACTOR, FACTOR_
    /// with the number of the factor, and the variables, one record per factor.
    pub(crate) fn loading_part(
        &self,
        who: &str,
        names: &[String],
        labels: &[Option<String>],
        loadings: &Matrix,
    ) -> Result<Dataset, Error> {
        let factors = loadings.first().map_or(0, Vec::len);
        let mut part = Dataset::new(factors);
        part.set_string_values("ROWTYPE_", 8, vec!["FACTOR".to_string(); factors])?;
        part.set_numeric_values("FACTOR_", (1..=factors).map(|k| Some(k as f64)).collect())?;
        part.set_format("FACTOR_", "F8.0")?;
        for (i, name) in names.iter().enumerate() {
            let column = (0..factors).map(|k| Some(loadings[i][k]).filter(|v| v.is_finite()));
            part.set_numeric_values(name, column.collect())?;
            part.set_format(name, "F10.4")?;
            part.set_variable_label(name, labels[i].as_deref())?;
        }
        self.after_split_values(who, part)
    }

    /// Writes the matrices of MATRIX=OUT that the runs of the split groups left, one after
    /// the other, into the active dataset (`*`), a dataset or a file. A group with fewer
    /// variables has the others blank; strings take the widest.
    pub(crate) fn finish_matrix_out(&mut self, target: &Option<String>) -> Result<(), Error> {
        let (split, parts) = std::mem::take(&mut self.matrix_parts);
        let Some(widest) = parts.iter().max_by_key(|d| d.variable_count()) else {
            self.warn("MATRIX=OUT: the procedure left no matrix, so none was written".to_string());
            return Ok(());
        };
        let mut out = join_parts(widest, &parts)?;
        match target {
            None => {
                // the matrix keeps the split, so MATRIX=IN(*) reads it group by group
                // the split the groups ran under, whatever TEMPORARY restored
                if split.is_some() {
                    out.set_split_file(split)?;
                }
                self.dataset = Some(out);
            }
            Some(file) => self.write_data_file(file, out)?,
        }
        Ok(())
    }

    /// `part` with the split variables of the running group (the values of its first case)
    /// in front.
    fn after_split_values(&self, who: &str, part: Dataset) -> Result<Dataset, Error> {
        self.with_split_variables(who, "/MATRIX=OUT", "of the matrix file", part)
    }

    /// `part` with the split variables of the running group in front; `subcommand` and
    /// `what` name the output in the message about a clash of names.
    pub(crate) fn with_split_variables(
        &self,
        who: &str,
        subcommand: &str,
        what: &str,
        part: Dataset,
    ) -> Result<Dataset, Error> {
        let Some(split) = &self.matrix_parts.0 else {
            return Ok(part);
        };
        let group = self.active()?;
        if let Some(name) = split
            .variables
            .iter()
            .find(|name| part.variable_index(name).is_some())
        {
            return Err(Error(format!(
                "{who} {subcommand}: the split variable {name} has the name of a variable {what}"
            )));
        }
        let n = part.case_count();
        let mut joined = Dataset::new(n);
        for name in &split.variables {
            joined.copy_variable(group, name, &vec![Some(0); n])?;
        }
        let cases: Vec<Option<usize>> = (0..n).map(Some).collect();
        for name in part.variable_names() {
            joined.copy_variable(&part, name, &cases)?;
        }
        Ok(joined)
    }

    /// The datasets the groups of a procedure left, the parts of one name joined in the order of
    /// the groups.
    fn joined_named_parts(parts: &[(String, Dataset)]) -> Result<Vec<(String, Dataset)>, Error> {
        let mut names: Vec<String> = Vec::new();
        for (name, _) in parts {
            if !names.iter().any(|n| n.eq_ignore_ascii_case(name)) {
                names.push(name.clone());
            }
        }
        let mut made = Vec::new();
        for name in names {
            let mine: Vec<Dataset> = parts
                .iter()
                .filter(|(n, _)| n.eq_ignore_ascii_case(&name))
                .map(|(_, d)| d.clone())
                .collect();
            let Some(widest) = mine.iter().max_by_key(|d| d.variable_count()) else {
                continue;
            };
            made.push((name, join_parts(widest, &mine)?));
        }
        Ok(made)
    }

    /// Stores the datasets the groups of a procedure left, the parts of one name joined in the
    /// order of the groups.
    pub(crate) fn store_named_parts(&mut self, parts: Vec<(String, Dataset)>) -> Result<(), Error> {
        for (name, out) in Self::joined_named_parts(&parts)? {
            self.store_dataset(name, Some(out));
        }
        Ok(())
    }

    /// Writes the files (or declared datasets) the groups of a procedure left, the parts of one
    /// target joined in the order of the groups.
    pub(crate) fn write_named_parts(&mut self, parts: Vec<(String, Dataset)>) -> Result<(), Error> {
        for (target, out) in Self::joined_named_parts(&parts)? {
            self.write_data_file(&target, out)?;
        }
        Ok(())
    }
}

/// The parts of the split groups one after the other: a group with fewer variables has the
/// others blank, strings take the widest. `widest` is the part with the most variables.
pub(crate) fn join_parts(widest: &Dataset, parts: &[Dataset]) -> Result<Dataset, Error> {
    let mut template = widest.slice(0, 0);
    // the variables of every group, in case groups have items of different names
    for part in parts {
        for name in part.variable_names() {
            if template.variable_index(name).is_none() {
                template.copy_variable(part, name, &[])?;
            }
        }
    }
    let strings: Vec<String> = template
        .variables()
        .filter(|v| v.is_string())
        .map(|v| v.name().to_string())
        .collect();
    for name in strings {
        let width = parts
            .iter()
            .filter_map(|p| p.variable(&name).ok()?.string_width())
            .max()
            .unwrap_or(1);
        template.set_string_width(&name, width)?;
    }
    Ok(Dataset::from_parts(&template, parts)?)
}
