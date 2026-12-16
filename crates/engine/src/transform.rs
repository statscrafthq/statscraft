//! The transformation commands that work with expressions: COMPUTE, IF, SELECT IF, STRING,
//! NUMERIC and the DO IF block. Each one changes the dataset when it runs.

use crate::expr::{Column, Evaluator};
use crate::{Engine, Error};
use statscraft_data::{Dataset, Values};
use statscraft_syntax::{BinaryOp, Command, Expr, Format, FormatType, UnaryOp};

/// One open DO IF block.
#[derive(Clone)]
pub(crate) struct Block {
    /// The cases of the branch that is open now.
    active: Vec<bool>,
    /// The cases a later branch can still take: every condition so far was false for them.
    pending: Vec<bool>,
    else_seen: bool,
    /// A LOOP iteration rather than DO IF: the cases that left the loop by BREAK.
    broken: Option<Vec<bool>>,
}

impl Block {
    /// The block of one LOOP iteration over the cases of `running`.
    pub(crate) fn for_loop(running: Vec<bool>) -> Block {
        let cases = running.len();
        Block {
            active: running,
            pending: vec![false; cases],
            else_seen: false,
            broken: Some(vec![false; cases]),
        }
    }

    pub(crate) fn is_loop(&self) -> bool {
        self.broken.is_some()
    }

    /// The cases that left this loop by BREAK.
    pub(crate) fn broken(&self) -> Vec<bool> {
        self.broken.clone().unwrap_or_default()
    }

    /// The cases of `leaving` run no more commands of this block.
    pub(crate) fn leave(&mut self, leaving: &[bool]) {
        for mask in [&mut self.active, &mut self.pending] {
            for (case, open) in mask.iter_mut().enumerate() {
                *open &= !leaving[case];
            }
        }
    }

    /// Records that the cases of `leaving` left this loop.
    pub(crate) fn broke(&mut self, leaving: &[bool]) {
        if let Some(broken) = self.broken.as_mut() {
            for (case, broke) in broken.iter_mut().enumerate() {
                *broke |= leaving[case];
            }
        }
    }
    /// The block for the cases of `cases` only.
    pub(crate) fn slice(&self, cases: std::ops::Range<usize>) -> Block {
        Block {
            active: self.active[cases.clone()].to_vec(),
            pending: self.pending[cases.clone()].to_vec(),
            else_seen: self.else_seen,
            broken: self.broken.as_ref().map(|b| b[cases].to_vec()),
        }
    }

    /// Keeps the entries of the cases whose `keep` entry is true.
    pub(crate) fn retain(&mut self, keep: &[bool]) {
        for mask in [&mut self.active, &mut self.pending]
            .into_iter()
            .chain(self.broken.as_mut())
        {
            let mut kept = keep.iter();
            mask.retain(|_| *kept.next().unwrap_or(&true));
        }
    }
}

/// A string value cut to the width of its variable, as an assignment does.
pub(crate) fn fit(mut value: String, width: usize) -> String {
    let mut end = width.min(value.len());
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    value.truncate(end);
    value
}

/// An expression that gives the same value for every case and the same one every time: literals,
/// $SYSMIS, arithmetic and the functions that make a date or a length of time from numbers.
fn constant(expr: &Expr) -> bool {
    match expr {
        Expr::Number(_) | Expr::String(_) => true,
        Expr::Variable(name) => name.eq_ignore_ascii_case("$SYSMIS"),
        Expr::Unary { op, operand } => *op == UnaryOp::Neg && constant(operand),
        Expr::Binary { op, left, right } => {
            matches!(
                op,
                BinaryOp::Add | BinaryOp::Sub | BinaryOp::Mul | BinaryOp::Div
            ) && constant(left)
                && constant(right)
        }
        Expr::Call { name, args } => {
            matches!(
                name.to_uppercase().as_str(),
                "DATE.DMY" | "DATE.MDY" | "TIME.HMS" | "TIME.DAYS"
            ) && args.iter().all(constant)
        }
        Expr::Range(..) => false,
    }
}

/// How deep DO IF structures may stand in one another.
const MAX_NESTED_DO_IF: usize = 100;

impl Engine {
    /// The cases the open DO IF branch applies to: one entry per case, true where a command
    /// may change the case. None outside DO IF, where every case is active. A command that is
    /// allowed inside DO IF must leave the other cases as they are.
    pub fn active_cases(&self) -> Option<&[bool]> {
        self.blocks.last().map(|block| block.active.as_slice())
    }

    /// To be called when a run ends. An open DO IF block is an error, because the block is not
    /// kept between runs. The end of a run ends the data pass: N OF CASES takes effect and
    /// TEMPORARY changes are undone. A waiting time program stays for the COXREG of a later
    /// run, with the transformations it has: the end of the run ends its list.
    pub fn finish(&mut self) -> Result<(), Error> {
        if self.collecting.is_some() {
            return Err(Error(
                "LOOP without END LOOP: close the loop with END LOOP in the same run".into(),
            ));
        }
        if let Some(open) = &self.collecting_input {
            return Err(Error(format!(
                "{} without {}: close it in the same run",
                open.opener(),
                open.closer()
            )));
        }
        if self.pending_data.is_some() {
            return Err(Error(
                "DATA LIST or input program without its BEGIN DATA: give the data lines in the \
                 same run"
                    .into(),
            ));
        }
        let open = match self.pending {
            Some(_) => self.pending_depth > 0,
            None => !self.blocks.is_empty(),
        };
        if open {
            return Err(Error(
                "DO IF without END IF: close the block with END IF in the same run".into(),
            ));
        }
        // with the vectors in force, which the pass clears
        let program = self.time_program.take().map(|mut program| {
            program.collecting = false;
            program.vectors.extend(self.vectors.clone());
            program
        });
        let result = self.begin_pass();
        self.finish_domain_warning(result.is_ok());
        result?;
        self.end_pass(None);
        self.clean = None;
        self.time_program = program;
        Ok(())
    }

    /// Whether a DO IF or LOOP block may hold the command (`input`: inside an input program):
    /// the commands that honour `active_cases`.
    pub(crate) fn allowed_in_block(command: &Command, input: bool) -> bool {
        matches!(
            command,
            Command::Compute { .. }
                | Command::VectorAssign { .. }
                | Command::Vector(_)
                | Command::DoRepeat(_)
                | Command::Loop(_)
                | Command::EndLoop(_)
                | Command::Break
                | Command::If { .. }
                | Command::Recode(_)
                | Command::Count(_)
                | Command::Sample(_)
                | Command::DoIf(_)
                | Command::ElseIf(_)
                | Command::Else
                | Command::EndIf
                | Command::Print(_)
                | Command::PrintSpace(_)
                | Command::Xsave(_)
                | Command::EndCase
                | Command::EndFile
                | Command::Reread { .. }
                | Command::RepeatingData(_)
        ) || (input && matches!(command, Command::DataList(_) | Command::KeyedDataList(_)))
    }

    /// Whether a DO IF is open (one a LOOP body runs in counts).
    pub(crate) fn block_open(&self) -> bool {
        match self.pending {
            Some(_) => self.pending_depth > 0,
            None => !self.blocks.is_empty(),
        }
    }

    /// Inside DO IF only the commands that honour `active_cases` may run, and those that take
    /// effect at once for every case (`unconditional_in_block`).
    pub(crate) fn check_block(&self, command: &Command) -> Result<(), Error> {
        if !self.block_open()
            || Self::allowed_in_block(command, self.input.is_some())
            || unconditional_in_block(command)
        {
            return Ok(());
        }
        Err(block_error_for(command))
    }

    pub(crate) fn evaluator<'a>(
        &'a self,
        active: Option<&'a [bool]>,
    ) -> Result<Evaluator<'a>, Error> {
        Ok(self.evaluator_over(self.active()?, active))
    }

    /// An evaluator over the cases of `data`, which need not be the active dataset.
    fn evaluator_over<'a>(
        &'a self,
        data: &'a Dataset,
        active: Option<&'a [bool]>,
    ) -> Evaluator<'a> {
        Evaluator {
            data,
            active,
            vectors: &self.vectors,
            random: &self.random,
            fuzzbits: self.fuzzbits(),
            reading: self.reading(),
            engine: self,
            now: std::cell::OnceCell::new(),
            page: (
                self.setting_str("LENGTH").parse().ok(),
                self.setting_str("WIDTH").parse().unwrap_or(80.0),
            ),
            first_case: self.row.as_ref().map_or(0, |row| row.case),
            previous: self.row.as_ref().map_or(&[], |row| &row.previous[..]),
        }
    }

    /// COMPUTE, or IF when there is a condition.
    pub(crate) fn assign(
        &mut self,
        target: &str,
        expr: &Expr,
        condition: Option<&Expr>,
    ) -> Result<(), Error> {
        if let Some(condition) = condition
            && self.assign_cell(target, expr, condition)?
        {
            return Ok(());
        }
        // a new scratch variable is 0 until a case gives it a value; any other new variable
        // that its own expression reads is system-missing there
        if self.active()?.variable_index(target).is_none() {
            let (mut names, mut ranges) = (Vec::new(), Vec::new());
            crate::rows::expr_names(expr, &mut names, &mut ranges);
            let scratch = self.carried(target);
            if scratch || names.iter().any(|n| n.eq_ignore_ascii_case(target)) {
                let cases = self.active()?.case_count();
                let start = scratch.then_some(0.0);
                self.active_mut()?
                    .set_numeric_values(target, vec![start; cases])?;
            }
        }
        // the cases that get the value: those of the open DO IF branch where the condition holds
        let mut chosen = self.active_cases().map(<[bool]>::to_vec);
        if let Some(condition) = condition {
            let truth = self.evaluator(chosen.as_deref())?.condition(condition)?;
            let holds = truth.iter().enumerate().map(|(case, truth)| {
                *truth == Some(true) && chosen.as_ref().is_none_or(|chosen| chosen[case])
            });
            chosen = Some(holds.collect());
        }
        let value = self.evaluator(chosen.as_deref())?.eval(expr)?;
        self.put(target, value, chosen)
    }

    /// `IF ($CASENUM = k) target = constant.`, the line of an edit of one cell, on a variable that
    /// exists, outside a DO IF, a loop, an input program and a case-by-case pass: it sets that one
    /// value and nothing else, as the general path does, without going over all the cases. False
    /// when the line is anything else (or would fail). In a TIME PROGRAM, one case number can
    /// match several expanded rows, so the general path handles the assignment.
    fn assign_cell(&mut self, target: &str, expr: &Expr, condition: &Expr) -> Result<bool, Error> {
        let Expr::Binary {
            op: BinaryOp::Eq,
            left,
            right,
        } = condition
        else {
            return Ok(false);
        };
        let (Expr::Variable(name), Expr::Number(number)) = (&**left, &**right) else {
            return Ok(false);
        };
        if !name.eq_ignore_ascii_case("$CASENUM")
            || !self.blocks.is_empty()
            || self.row.is_some()
            || self.program_cases.is_some()
            || self.input.is_some()
            || self.loop_depth != 0
            || crate::rows::is_scratch(target)
            || !constant(expr)
        {
            return Ok(false);
        }
        let Some(data) = self.dataset.as_ref() else {
            return Ok(false);
        };
        let (Some(variable), cases) = (data.variable(target).ok(), data.case_count()) else {
            return Ok(false);
        };
        if number.fract() != 0.0 || *number < 1.0 || *number > cases as f64 {
            return Ok(false);
        }
        let case = *number as usize - 1;
        let width = variable.string_width();
        let one = Dataset::new(1);
        let mut evaluator = self.evaluator_over(&one, None);
        evaluator.first_case = case;
        let Ok(value) = evaluator.eval(expr) else {
            return Ok(false);
        };
        let data = self.active_mut()?;
        match (width, value) {
            (None, Column::Number(values)) if values.len() == 1 => {
                data.set_numeric_cell(target, case, values[0])?
            }
            (Some(width), Column::String(mut values)) if values.len() == 1 => {
                let value = fit(values.remove(0), width);
                data.set_string_cell(target, case, &value)?
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    /// Stores `value` in `target` for the cases of `chosen` (None: all); the other cases keep
    /// their value, or are missing in a new variable.
    pub(crate) fn put(
        &mut self,
        target: &str,
        value: Column,
        chosen: Option<Vec<bool>>,
    ) -> Result<(), Error> {
        if crate::rows::is_scratch(target) {
            self.mark_assigned(target, chosen.as_deref());
        }
        let chosen = |case: usize| chosen.as_ref().is_none_or(|chosen| chosen[case]);

        let data = self.active_mut()?;
        let existing = data.variable(target).ok();
        let width = existing.and_then(|variable| variable.string_width());
        let merged = match (existing.map(|variable| variable.values()), value) {
            (None, Column::Number(new)) => {
                let values = new.into_iter().enumerate();
                Column::Number(values.map(|(case, v)| v.filter(|_| chosen(case))).collect())
            }
            (Some(Values::Numeric(old)), Column::Number(new)) => {
                let values = new.into_iter().enumerate();
                let merge = |(case, v)| if chosen(case) { v } else { old.get(case) };
                Column::Number(values.map(merge).collect())
            }
            (Some(Values::String(old)), Column::String(new)) => {
                let width = width.unwrap_or(0);
                let merge = |(case, v): (usize, String)| match chosen(case) {
                    true => fit(v, width),
                    false => old.get(case).to_string(),
                };
                Column::String(new.into_iter().enumerate().map(merge).collect())
            }
            (None, Column::String(_)) => {
                return Err(Error(format!(
                    "the expression gives a string, but {target} does not exist: declare it \
                     first, for example STRING {target} (A20)"
                )));
            }
            (Some(Values::String(_)), Column::Number(_)) => {
                return Err(Error(format!(
                    "{target} is a string variable, but the expression gives a number; \
                     convert it with STRING(number, F8.2)"
                )));
            }
            (Some(Values::Numeric(_)), Column::String(_)) => {
                return Err(Error(format!(
                    "{target} is a numeric variable, but the expression gives a string; \
                     convert it with NUMBER(string, F8.2)"
                )));
            }
        };
        match merged {
            Column::Number(values) => data.set_numeric_values(target, values)?,
            Column::String(values) => data.set_string_values(target, width.unwrap_or(0), values)?,
        }
        Ok(())
    }

    pub(crate) fn select_if(&mut self, condition: &Expr) -> Result<(), Error> {
        let truth = self.evaluator(None)?.condition(condition)?;
        let keep: Vec<bool> = truth.iter().map(|truth| *truth == Some(true)).collect();
        if let Some(row) = self.row.as_mut()
            && keep == [false]
        {
            let data = self.dataset.as_ref().expect("checked above");
            row.dropped = Some(crate::rows::scratch_values(data, 0, &self.leave));
        }
        self.select_kept(&keep)
    }

    /// STRING and NUMERIC: new variables, empty or system-missing. Nothing is added when one
    /// of the names cannot be. After NEW FILE (no dataset) they start the blank dataset that
    /// NEW FILE stands for.
    pub(crate) fn declare<'a>(
        &mut self,
        groups: impl Iterator<Item = (&'a [String], Option<&'a Format>)>,
    ) -> Result<(), Error> {
        let mut data = match &self.dataset {
            Some(data) => data.clone(),
            None => Dataset::new(0),
        };
        let cases = data.case_count();
        for (names, format) in groups {
            for name in names {
                if data.variable_index(name).is_some() {
                    // case by case, a scratch variable arrives with the value of the case before;
                    // in an input program the first pass on no case declared it
                    let input = self.input.is_some() && cases == 1;
                    if (self.row.is_some() && self.carried(name)) || input {
                        continue;
                    }
                    return Err(Error(format!("variable {name} already exists")));
                }
                if format.is_some_and(|format| format.kind == FormatType::A) {
                    let width = format.map_or(0, |format| usize::from(format.width));
                    data.set_string_values(name, width, vec![String::new(); cases])?;
                    continue;
                }
                // a scratch or LEAVE variable starts at 0, any other at system-missing
                let start = self.carried(name).then_some(0.0);
                data.set_numeric_values(name, vec![start; cases])?;
                if let Some(format) = format {
                    let mut text = format!("{}{}", format.kind.name(), format.width);
                    if format.decimals > 0 {
                        text.push_str(&format!(".{}", format.decimals));
                    }
                    data.set_format(name, &text)?;
                }
            }
        }
        self.dataset = Some(data);
        Ok(())
    }

    pub(crate) fn do_if(&mut self, condition: &Expr) -> Result<(), Error> {
        // each level keeps a mask of the cases and every command looks through the levels (the
        // blocks that are no loop are the DO IF structures)
        if self.blocks.iter().filter(|b| !b.is_loop()).count() >= MAX_NESTED_DO_IF {
            return Err(Error(format!(
                "DO IF is nested more than {MAX_NESTED_DO_IF} levels deep"
            )));
        }
        let cases = self.active()?.case_count();
        let pending = match self.active_cases() {
            Some(outer) => outer.to_vec(),
            None => vec![true; cases],
        };
        // DO IF is the first branch of a block in which every case of the outer branch is pending
        self.blocks.push(Block {
            active: Vec::new(),
            pending,
            else_seen: false,
            broken: None,
        });
        let result = self.next_branch(Some(condition));
        if result.is_err() {
            self.blocks.pop();
        }
        result
    }

    /// ELSE IF, or ELSE when there is no condition. A case whose condition is missing leaves
    /// the pending cases without entering the branch, so no later branch runs for it.
    pub(crate) fn next_branch(&mut self, condition: Option<&Expr>) -> Result<(), Error> {
        let name = if condition.is_some() {
            "ELSE IF"
        } else {
            "ELSE"
        };
        let Some(block) = self.blocks.last() else {
            return Err(Error(format!("{name} without DO IF")));
        };
        if block.else_seen {
            return Err(Error(format!(
                "{name} after ELSE: ELSE must be the last branch of its DO IF block"
            )));
        }
        let pending = &block.pending;
        let truth = match condition {
            Some(condition) => self.evaluator(Some(pending))?.condition(condition)?,
            None => vec![Some(true); pending.len()],
        };
        let branch = |wanted: bool| -> Vec<bool> {
            let cases = pending.iter().zip(&truth);
            cases
                .map(|(pending, truth)| *pending && *truth == Some(wanted))
                .collect()
        };
        let next = Block {
            active: branch(true),
            pending: branch(false),
            else_seen: condition.is_none(),
            broken: None,
        };
        *self.blocks.last_mut().expect("checked above") = next;
        Ok(())
    }

    pub(crate) fn end_if(&mut self) -> Result<(), Error> {
        let closed = self.blocks.pop();
        closed
            .map(|_| ())
            .ok_or_else(|| Error("END IF without DO IF".into()))
    }
}

/// The error of a command that a DO IF or LOOP block cannot hold. A command that otherwise
/// takes effect at once but changes the cases, the files or the syntax being run says so.
pub(crate) fn block_error_for(command: &Command) -> Error {
    let immediate = matches!(
        command,
        Command::Get { .. }
            | Command::DeleteVariables(_)
            | Command::RenameVariables(_)
            | Command::ApplyDictionary(_)
            | Command::SplitFile(_)
            | Command::Filter { .. }
            | Command::NOfCases(_)
            | Command::Use(_)
            | Command::Dataset(_)
            | Command::Host(_)
            | Command::Insert { .. }
            | Command::Erase(_)
            | Command::Output(_)
    );
    if immediate {
        return Error(
            "this command cannot be used inside DO IF or LOOP: it would change the cases, the files \
             or the syntax being run while the block goes through the cases; put it before or after \
             the block"
                .into(),
        );
    }
    block_error()
}

/// The error of a command that a DO IF or LOOP block cannot hold.
fn block_error() -> Error {
    Error(
        "this command cannot be used inside DO IF or LOOP; only COMPUTE, IF, RECODE, COUNT, \
         SAMPLE, VECTOR, DO REPEAT, BREAK, PRINT, PRINT SPACE, WRITE, XSAVE, nested DO IF \
         and LOOP, and in an input program DATA LIST, KEYED DATA LIST, END CASE, END FILE, REREAD and \
         REPEATING DATA can"
            .into(),
    )
}

/// The commands that take effect at once and for every case, also inside DO IF or LOOP, where
/// the condition does not apply to them: those that only change the dictionary (labels, missing
/// values, formats, levels, roles, widths, alignment, attributes, documents, multiple response
/// sets, new variables, WEIGHT) and those that need no data (settings, titles, displays, file
/// handles, output requests). A block does not hold them: they run where they stand.
/// The commands of `unconditional_in_block` that name variables of the dataset, which may be
/// variables that the block makes.
pub(crate) fn names_variables(command: &Command) -> bool {
    matches!(
        command,
        Command::VariableLabels(_)
            | Command::ValueLabels(_)
            | Command::AddValueLabels(_)
            | Command::MissingValues(_)
            | Command::VariableLevel(_)
            | Command::VariableWidth(_)
            | Command::VariableRole(_)
            | Command::VariableAlignment(_)
            | Command::Attribute(_)
            | Command::Formats(_)
            | Command::PrintFormats(_)
            | Command::WriteFormats(_)
            | Command::Mrsets(_)
            | Command::Weight(_)
            | Command::Display(_)
    )
}

pub(crate) fn unconditional_in_block(command: &Command) -> bool {
    matches!(
        command,
        Command::VariableLabels(_)
            | Command::ValueLabels(_)
            | Command::AddValueLabels(_)
            | Command::MissingValues(_)
            | Command::VariableLevel(_)
            | Command::VariableWidth(_)
            | Command::VariableRole(_)
            | Command::VariableAlignment(_)
            | Command::Attribute(_)
            | Command::Formats(_)
            | Command::PrintFormats(_)
            | Command::WriteFormats(_)
            | Command::FileLabel { .. }
            | Command::AddDocument(_)
            | Command::DropDocuments
            | Command::Mrsets(_)
            | Command::Numeric(_)
            | Command::String(_)
            | Command::Weight(_)
            | Command::Set(_)
            | Command::Show(_)
            | Command::Preserve(_)
            | Command::Restore(_)
            | Command::Title { .. }
            | Command::Echo(_)
            | Command::Display(_)
            | Command::Tset(_)
            | Command::Tshow
            | Command::FileHandle { .. }
            | Command::Cd(_)
            | Command::SysfileInfo { .. }
            | Command::Oms(_)
            | Command::Omsend(_)
            | Command::Omsinfo
            | Command::Omslog(_)
    )
}
