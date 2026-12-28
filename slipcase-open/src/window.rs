//! The window that shows a container, which is a program of its own.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)

use std::io;
use std::path::Path;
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
        .args(container)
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
