//! The directories the XDG base directory specification names.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::ffi::OsString;
use std::path::PathBuf;

/// The directory `variable` names, where it names one.
#[must_use]
pub fn directory(variable: &str) -> Option<PathBuf> {
    absolute(std::env::var_os(variable))
}

/// The directory `variable` names, or `fallback` under the home directory.
#[must_use]
pub fn directory_or(variable: &str, fallback: &str) -> Option<PathBuf> {
    directory(variable).or_else(|| Some(directory("HOME")?.join(fallback)))
}

/// The specification has an empty variable count as unset and a relative path
/// ignored. Either would otherwise be a path under the current directory.
fn absolute(value: Option<OsString>) -> Option<PathBuf> {
    value.map(PathBuf::from).filter(|path| path.is_absolute())
}

#[cfg(test)]
mod tests {
    use super::absolute;

    /// Catches files written under whatever directory the program was started
    /// from, because a variable was set to nothing.
    #[test]
    fn a_variable_that_names_no_absolute_path_names_nothing() {
        assert_eq!(absolute(None), None);
        assert_eq!(absolute(Some("".into())), None);
        assert_eq!(absolute(Some("state".into())), None);
        let here = std::env::temp_dir();
        assert_eq!(absolute(Some(here.clone().into())), Some(here));
    }
}
