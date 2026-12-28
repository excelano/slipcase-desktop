//! Open, by way of the program that writes edits back.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! The session belongs to `slipcase-open`, a process of its own, so closing
//! this window does not end it.

use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};

use slipcase_open::ipc::{self, Request, Response};
use slipcase_open::policy::{self, Decision};
use slipcase_open::recover::Held;
use slipcase_open::{endpoint, recover, resident};

use crate::i18n::{fill, t};

/// Open the content file of `container` with the `slipcase-open` installed
/// beside this program. Returns once it is open or refused.
///
/// # Errors
///
/// Why it did not open, in a sentence for the card.
pub fn start(container: &Path) -> Result<(), String> {
    let program = std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name(format!("slipcase-open{}", std::env::consts::EXE_SUFFIX));
    start_with(&program, container)
}

/// [`start`], with the program named.
///
/// # Errors
///
/// As [`start`].
pub fn start_with(program: &Path, container: &Path) -> Result<(), String> {
    let mut command = Command::new(program);
    command
        .args(["open", "--report", "--"])
        .arg(container)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // An interrupt at the terminal this window was started from is not one for
    // the session.
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut command, 0);

    let mut child = command.spawn().map_err(|e| {
        fill(
            t("{program} could not be started: {reason}"),
            &[
                ("program", &slpc::display_path(program)),
                ("reason", &e.to_string()),
            ],
        )
    })?;

    let mut line = String::new();
    if let Some(said) = child.stdout.take() {
        // A read that fails leaves the line empty, which is answered below.
        let _ = BufReader::new(said).read_line(&mut line);
    }
    // It outlives this call, and is waited for so that it does not stay behind
    // as a zombie when it ends before the window does.
    std::thread::spawn(move || child.wait());

    match line.trim_end() {
        "ok" => Ok(()),
        said => Err(said.strip_prefix("err ").map_or_else(
            || t("The content file was not opened, and nothing said why.").to_owned(),
            ToOwned::to_owned,
        )),
    }
}

/// Why this machine's settings would refuse a content file of this name, for
/// saying so before anybody presses Open. `slipcase-open` decides again when
/// it is asked, and that decision is the one that counts.
#[must_use]
pub fn refused(content_name: &str) -> Option<String> {
    match policy::decide(&policy::for_this_platform(), content_name) {
        Ok(Decision::Open { .. }) => None,
        Ok(Decision::Denied { key }) => Some(fill(
            t("the settings on this computer block {type} files"),
            &[("type", &key)],
        )),
        Ok(Decision::NotPermitted { key }) => Some(fill(
            t("{type} files are not on the list of types Slipcase opens"),
            &[("type", &key)],
        )),
        Ok(Decision::NoUsableExtension) => {
            Some(t("its name does not say what type of file it is").to_owned())
        }
        Err(e) => Some(fill(
            t("the settings could not be read: {reason}"),
            &[("reason", &e.to_string())],
        )),
    }
}

/// What the content file of `container` is held for.
///
/// Free where that cannot be found out, because a container or a state
/// directory that cannot be read stops the save this guards by itself.
#[must_use]
pub fn held(sessions: &Path, container: &Path) -> Held {
    let running = endpoint::path()
        .is_ok_and(|door| matches!(ipc::hand_over(&door, &Request::Ping), Ok(Some(_))));
    recover::held(sessions, container, running).unwrap_or(Held::Free)
}

/// Close the session on `container`, which writes back what it has.
///
/// # Errors
///
/// Why it is still held, in a sentence for the window.
pub fn close(sessions: &Path, container: &Path) -> Result<(), String> {
    let door = endpoint::path().map_err(|e| e.to_string())?;
    close_through(&door, sessions, container)
}

/// [`close`], with the way to the instance named.
///
/// # Errors
///
/// As [`close`].
pub fn close_through(door: &Path, sessions: &Path, container: &Path) -> Result<(), String> {
    let on_it = || recover::sessions_on(sessions, container).map_err(|e| e.to_string());
    for held in on_it()? {
        match ipc::hand_over(door, &Request::Close(resident::id_of(&held))) {
            Ok(Some(Response::Ok(_)) | None) => {}
            Ok(Some(Response::Err(_))) if recover::state(&held).needs_a_person() => {
                return Err(t("A question about an earlier edit is waiting for you.").to_owned())
            }
            Ok(Some(Response::Err(why))) => return Err(why),
            Err(e) => return Err(e.to_string()),
        }
    }
    if on_it()?.is_empty() {
        Ok(())
    } else {
        Err(t("The application still has the document open. Close it there first.").to_owned())
    }
}
