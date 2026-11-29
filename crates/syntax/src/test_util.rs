//! Helpers shared by the parser tests, so every test file checks a parse the same way.

use crate::{Command, SyntaxError, VarItem, parse};

/// Parses `source`, which must hold exactly one command and no error, and returns the command.
pub(crate) fn one(source: &str) -> Command {
    let (mut parsed, errors) = parse(source);
    assert!(errors.is_empty(), "{source}: {errors:?}");
    assert_eq!(parsed.len(), 1, "{source}");
    parsed.remove(0).command
}

/// Parses `source`, which must give exactly one error, and returns it.
pub(crate) fn syntax_error(source: &str) -> SyntaxError {
    let (_, mut errors) = parse(source);
    assert_eq!(errors.len(), 1, "{source}: {errors:?}");
    errors.remove(0)
}

/// The message of the one error that `source` gives.
pub(crate) fn err(source: &str) -> String {
    syntax_error(source).message
}

/// A plain variable name as a variable list item.
pub(crate) fn var(name: &str) -> VarItem {
    VarItem::Name(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_returns_the_only_command() {
        assert!(matches!(one("EXECUTE."), Command::Execute));
    }

    #[test]
    #[should_panic(expected = "EXECUTE. EXECUTE.")]
    fn one_refuses_two_commands() {
        one("EXECUTE. EXECUTE.");
    }

    #[test]
    #[should_panic(expected = "XYZZY 1 2.")]
    fn one_refuses_an_error() {
        one("XYZZY 1 2.");
    }

    #[test]
    #[should_panic(expected = "EXECUTE.")]
    fn err_refuses_a_good_command() {
        err("EXECUTE.");
    }
}
