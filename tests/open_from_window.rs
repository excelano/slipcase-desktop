//! Open in the window, as far as the program that does the opening.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! `start_with` is handed a script in place of `slipcase-open`. The script
//! points the real program at a temporary world, with no session bus and a
//! launcher that opens nothing, and leaves its process id behind so that the
//! instance can be ended with the test.
#![cfg(all(unix, not(target_os = "macos")))]

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use slipcase_desktop::session::{close_through, refused, start_with};

struct World {
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().display();
        for sub in ["state", "run", "config", "bin"] {
            std::fs::create_dir(dir.path().join(sub)).unwrap();
        }
        script(&dir.path().join("bin/xdg-open"), "exit 0");
        script(
            &dir.path().join("slipcase-open"),
            &format!(
                "echo $$ >> '{at}/pids'\n\
                 export HOME='{at}' XDG_STATE_HOME='{at}/state' XDG_RUNTIME_DIR='{at}/run'\n\
                 export XDG_CONFIG_HOME='{at}/config' PATH='{at}/bin':\"$PATH\"\n\
                 export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/no-bus\n\
                 exec '{}' \"$@\"",
                slipcase_open().display()
            ),
        );
        Self { dir }
    }

    fn program(&self) -> PathBuf {
        self.dir.path().join("slipcase-open")
    }

    fn container(&self, file: &OsStr, content_name: &str) -> PathBuf {
        let path = self.dir.path().join(file);
        slpc::pack_reader(
            content_name,
            &b"first"[..],
            slpc::toml_edit::DocumentMut::new(),
            std::fs::File::create(&path).unwrap(),
        )
        .unwrap();
        path
    }

    fn session_on(&self, container: &Path) -> Option<slipcase_open::session::Session> {
        let sessions = self.dir.path().join("state/slipcase-open/sessions");
        slipcase_open::session::scan(&sessions)
            .unwrap()
            .into_iter()
            .find(|s| s.record().container == container.canonicalize().unwrap())
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let pids = std::fs::read_to_string(self.dir.path().join("pids")).unwrap_or_default();
        for pid in pids.lines() {
            let _ = std::process::Command::new("kill")
                .arg(pid)
                .stderr(std::process::Stdio::null())
                .status();
        }
    }
}

/// Put a copy of `from` at `to` that can be run at once.
///
/// Copied by another process. A file this one had open for writing is held open
/// by whatever a neighbouring test forks at that moment, and Linux will not run
/// a file somebody can still write to: `Text file busy`, one run in several.
fn install(from: &Path, to: &Path) {
    let copied = std::process::Command::new("install")
        .args(["-m", "755"])
        .args([from, to])
        .status()
        .unwrap();
    assert!(copied.success());
}

fn script(at: &Path, body: &str) {
    let written = at.with_extension("source");
    std::fs::write(&written, format!("#!/bin/sh\n{body}\n")).unwrap();
    install(&written, at);
}

/// The program this workspace built, which cargo names only to its own
/// package's tests.
fn slipcase_open() -> PathBuf {
    let tests = std::env::current_exe().unwrap();
    tests
        .ancestors()
        .map(|above| above.join("slipcase-open"))
        .find(|built| built.is_file())
        .expect("run `cargo build --workspace` first")
}

/// The defect this catches is an edit that has nowhere to go once the window
/// is closed.
#[test]
fn an_edit_made_after_the_window_closed_reaches_the_container() {
    let world = World::new();
    let c = world.container(OsStr::new("report.txt.slpc"), "report.txt");
    start_with(&world.program(), &c).unwrap();

    let session = world.session_on(&c).unwrap();
    std::fs::write(session.content_path(), b"edited").unwrap();

    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let mut held = Vec::new();
        let mut container = slpc::Container::open(&c).unwrap();
        std::io::Read::read_to_end(&mut container.content().unwrap(), &mut held).unwrap();
        if held == b"edited" {
            break;
        }
        assert!(Instant::now() < deadline, "the edit never landed");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The defect this catches is a container that can never have its content file
/// replaced again once it was opened, because nothing in the window ends the
/// session.
#[test]
fn closing_from_the_window_ends_the_session_and_keeps_the_edit() {
    let world = World::new();
    let c = world.container(OsStr::new("report.txt.slpc"), "report.txt");
    start_with(&world.program(), &c).unwrap();
    let session = world.session_on(&c).unwrap();
    std::fs::write(session.content_path(), b"edited").unwrap();

    let sessions = world.dir.path().join("state/slipcase-open/sessions");
    let door = world.dir.path().join("run/slipcase-open/front-door");
    close_through(&door, &sessions, &c).unwrap();

    assert!(world.session_on(&c).is_none());
    let mut kept = Vec::new();
    let mut container = slpc::Container::open(&c).unwrap();
    std::io::Read::read_to_end(&mut container.content().unwrap(), &mut kept).unwrap();
    assert_eq!(kept, b"edited");
}

/// The defect this catches is "Session closed" said of a document its
/// application still has open, and the replacement refused straight after.
#[test]
fn closing_under_a_working_application_says_it_is_still_open() {
    let world = World::new();
    let c = world.container(OsStr::new("report.txt.slpc"), "report.txt");
    start_with(&world.program(), &c).unwrap();
    let session = world.session_on(&c).unwrap();
    std::fs::write(session.content_dir().join(".~lock.report.txt#"), b"").unwrap();

    let sessions = world.dir.path().join("state/slipcase-open/sessions");
    let door = world.dir.path().join("run/slipcase-open/front-door");
    let said = close_through(&door, &sessions, &c).unwrap_err();
    assert!(said.contains("application still has"), "{said}");
}

/// Paths reach the program as they are, whatever is in them.
#[test]
fn a_name_with_spaces_opens() {
    let world = World::new();
    let c = world.container(OsStr::new("-- my  report.slpc"), "report.txt");
    start_with(&world.program(), &c).unwrap();
    assert!(world.session_on(&c).is_some());
}

/// `slipcase-open` records the container's path as text and says so where it
/// cannot. The defect this catches is that refusal arriving as silence, or a
/// path rewritten on the way and another file opened.
#[test]
fn a_name_that_is_not_unicode_is_refused_with_the_reason() {
    let world = World::new();
    let c = world.container(OsStr::from_bytes(b"r\xe9port.slpc"), "report.txt");
    let said = start_with(&world.program(), &c).unwrap_err();
    assert!(said.contains("not Unicode"), "{said}");
}

/// The defect this catches is a press that does nothing and says nothing.
#[test]
fn a_missing_program_is_said() {
    let said = start_with(Path::new("/nonexistent/slipcase-open"), Path::new("x.slpc"));
    let said = said.unwrap_err();
    assert!(said.contains("/nonexistent/slipcase-open"), "{said}");
}

/// The allowlist applies to the window's Open, and the reason reaches the card.
#[test]
fn a_denied_type_is_refused_with_the_reason() {
    let world = World::new();
    let c = world.container(OsStr::new("inner.zip.slpc"), "inner.zip");
    let said = start_with(&world.program(), &c).unwrap_err();
    assert!(said.contains("zip is not in the allowed set"), "{said}");
    assert!(world.session_on(&c).is_none(), "nothing was extracted");
}

/// What the card says before anybody presses it.
#[test]
fn a_type_outside_the_allowed_set_is_known_before_the_press() {
    assert!(refused("inner.zip").is_some_and(|why| why.contains("zip")));
    assert!(refused("no-extension").is_some());
    assert_eq!(refused("report.pdf"), None);
}
