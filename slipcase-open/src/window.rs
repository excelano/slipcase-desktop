//! The window that shows a container, which is a program of its own.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Show `container` in the `slipcase-desktop` installed beside this program,
/// or the window with nothing open. Does not wait for it.
///
/// # Errors
///
/// Where the window is not installed, or would not start.
pub fn show(container: Option<&Path>) -> io::Result<()> {
    let program = std::env::current_exe()?
        .with_file_name(format!("slipcase-desktop{}", std::env::consts::EXE_SUFFIX));
    let mut command = Command::new(program);
    command
        .args(container.map(plain))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    // An interrupt at the terminal this was typed at is not one for the window.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    let mut child = command.spawn()?;
    // The resident instance outlives many windows, and each is waited for so
    // that it does not stay behind as a zombie.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// The path as a person would write it. Windows canonicalizes to a verbatim
/// path (`\\?\C:\…`), which is what a session records; the window shows its
/// path and starts its file dialogs there, and the shell takes no verbatim one.
/// A path too long for the plain form stays as it is.
fn plain(path: &Path) -> PathBuf {
    /// The longest path the shell takes without the prefix.
    const LONGEST: usize = 259;

    let written = path.to_str().and_then(|p| {
        let rest = p.strip_prefix(r"\\?\")?;
        match rest.strip_prefix(r"UNC\") {
            Some(share) => Some(format!(r"\\{share}")),
            None => (rest.as_bytes().get(1) == Some(&b':')).then(|| rest.to_owned()),
        }
    });
    match written {
        Some(p) if p.encode_utf16().count() <= LONGEST => p.into(),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::plain;
    use std::path::Path;

    /// Catches a window that shows `\\?\` before the place a container is in.
    #[test]
    fn the_window_is_given_a_path_a_person_would_write() {
        for (recorded, shown) in [
            (r"\\?\C:\Users\a\one.slpc", r"C:\Users\a\one.slpc"),
            (r"\\?\UNC\server\share\one.slpc", r"\\server\share\one.slpc"),
            (r"C:\Users\a\one.slpc", r"C:\Users\a\one.slpc"),
            (r"\\?\Volume{4c1b}\one.slpc", r"\\?\Volume{4c1b}\one.slpc"),
            ("/home/a/one.slpc", "/home/a/one.slpc"),
        ] {
            assert_eq!(plain(Path::new(recorded)), Path::new(shown));
        }
        let long = format!(r"\\?\C:\{}\one.slpc", "a".repeat(260));
        assert_eq!(plain(Path::new(&long)), Path::new(&long));
    }
}
