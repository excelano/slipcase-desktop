//! The tests that run the program rather than the engine.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! There is one thing only a process can be asked: whether it stays. DESIGN §8
//! makes the instance live while an open session, a lingering one, or an
//! unanswered question exists, and `main` is where that becomes *return now* or
//! *serve the front door*. Every unit test in the crate can watch `is_idle`
//! answer correctly and none of them can watch `main` act on it.
//!
//! There is a second: what the paths resolve to. `policy` reports the files
//! this machine reads rather than the ones the documentation names, and every
//! one of them comes out of the environment a process was started with — so a
//! test of it is a test of a process or it is a test of nothing.
//!
//! **Nothing here touches the machine it runs on.** The state directory, the
//! front door and the configuration are all pointed at a temporary tree, the
//! session bus is pointed at nothing — so DESIGN §9's channel falls back to
//! the terminal and the suite does not put notifications on somebody's screen —
//! and the launcher is a stub, so a content file it opens goes nowhere.

// The level `Cargo.toml` explains: `forbid` everywhere Windows is not.
#![cfg_attr(not(windows), forbid(unsafe_code))]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use slipcase_open::{extract, session};

/// Long enough that a process which was going to return has, and short enough
/// to be worth waiting for. The two behaviours this separates are milliseconds
/// and five minutes, so anything in between would do.
const LONG_ENOUGH: Duration = Duration::from_secs(3);

/// A temporary world: state, runtime, and configuration, none of them shared
/// with the machine.
struct Alone {
    dir: tempfile::TempDir,
}

impl Alone {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        for sub in ["state", "run", "config", "bin"] {
            std::fs::create_dir_all(dir.path().join(sub)).unwrap();
        }
        #[cfg(unix)]
        an_inert_launcher(&dir.path().join("bin"));
        Self { dir }
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Where this world's sessions land.
    fn sessions(&self) -> PathBuf {
        self.path().join("state/slipcase-open/sessions")
    }

    /// The program, aimed at this world and at no bus.
    fn run(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_slipcase-open"));
        command
            .args(args)
            .env("HOME", self.path())
            .env("XDG_STATE_HOME", self.path().join("state"))
            .env("XDG_RUNTIME_DIR", self.path().join("run"))
            .env("XDG_CONFIG_HOME", self.path().join("config"))
            // Windows reads none of the three above. `session::default_root`
            // takes `%LOCALAPPDATA%`, so without this the program under test
            // works in the real one: the world would not be alone, and the
            // suite would leave sessions in the developer's own state
            // directory. Found by running this suite on Windows for the first
            // time, where `sessions` answered from a directory no test wrote.
            .env("LOCALAPPDATA", self.path().join("state"))
            // No session bus, so `Desktop::connect` fails and the terminal
            // takes over. A test that reached the developer's own notification
            // service would put its fixtures on their screen.
            .env("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nonexistent/no-bus")
            // And no desktop: the launcher is resolved through `PATH`, and
            // the inert one in this world's `bin` comes first.
            .env("PATH", with_this_world_first(&self.path().join("bin")))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn container(&self, name: &str, content_bytes: &[u8]) -> PathBuf {
        let doc: slpc::toml_edit::DocumentMut =
            format!("slipcase_version = \"1.1\"\n\n[content]\nfile = \"{name}\"\n")
                .parse()
                .unwrap();
        let path = self.path().join(format!("{name}.slpc"));
        slpc::pack_reader(
            name,
            content_bytes,
            doc,
            std::fs::File::create(&path).unwrap(),
        )
        .unwrap();
        path
    }

    /// What a process that died mid-session leaves behind: a session on disk,
    /// an edit that never reached the container, and nobody holding it.
    ///
    /// Its container has not moved, so DESIGN §6.3 puts the edit
    /// back rather than asking about it.
    fn a_crashed_session(&self, container: &Path, name: &str, edit: &[u8]) {
        let mut left = session::create(&self.sessions(), container, name).unwrap();
        extract::extract(&mut slpc::Container::open(container).unwrap(), &mut left).unwrap();
        std::fs::write(left.content_path(), edit).unwrap();
    }

    /// The same, and then somebody else repacks the container behind its back,
    /// which is the only shape that still raises DESIGN §6.3's question.
    fn a_diverged_session(&self, container: &Path, name: &str, edit: &[u8]) {
        self.a_crashed_session(container, name, edit);
        self.container(name, b"what somebody else put there in the meantime");
    }
}

/// An `xdg-open` (or `open`) that opens nothing.
///
/// The crash-recovery test below gets as far as launching, and the program
/// under test launches through the platform's launcher, which would open
/// `report.txt` on the developer's desktop once per run. The stub goes first on
/// `PATH`, which is how the launcher is resolved, so the product is unchanged.
///
/// Unix only. On Windows the launcher is `ShellExecuteEx`, which resolves the
/// handler through the registry and not `PATH`, so the suite there still opens
/// the content file in whatever is registered for it.
#[cfg(unix)]
fn an_inert_launcher(bin: &Path) {
    script(&bin.join("xdg-open"), "exit 0");
}

/// Put a copy of `from` at `to` that can be run at once.
///
/// Copied by another process. A file this one had open for writing is held open
/// by whatever a neighbouring test forks at that moment, and Linux will not run
/// a file somebody can still write to: `Text file busy`, one run in several.
#[cfg(unix)]
fn install(from: &Path, to: &Path) {
    let copied = std::process::Command::new("install")
        .args(["-m", "755"])
        .args([from, to])
        .status()
        .unwrap();
    assert!(copied.success());
}

#[cfg(unix)]
fn script(at: &Path, body: &str) {
    let written = at.with_extension("source");
    std::fs::write(&written, format!("#!/bin/sh\n{body}\n")).unwrap();
    install(&written, at);
}

/// `PATH` with `bin` ahead of everything the machine has.
fn with_this_world_first(bin: &Path) -> std::ffi::OsString {
    let rest = std::env::var_os("PATH").unwrap_or_default();
    std::env::join_paths(std::iter::once(bin.to_path_buf()).chain(std::env::split_paths(&rest)))
        .unwrap()
}

/// Whether it has finished within `within`.
fn finished(child: &mut Child, within: Duration) -> bool {
    let deadline = Instant::now() + within;
    while Instant::now() < deadline {
        if child.try_wait().unwrap().is_some() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    false
}

#[test]
fn a_refusal_that_raised_a_question_stays_to_be_answered() {
    // DESIGN §8: an open on a container with a session left behind refuses and
    // asks what to do about the leftover. The refusal is not the end of the
    // invocation, because the question's buttons have nothing to reach if the
    // process goes — and it would go without withdrawing them.
    let world = Alone::new();
    let c = world.container("report.txt", b"first");
    world.a_diverged_session(&c, "report.txt", b"an edit that never landed");

    let mut child = world.run(&["open", c.to_str().unwrap()]).spawn().unwrap();
    let left_early = finished(&mut child, LONG_ENOUGH);
    let _ = child.kill();
    let done = child.wait_with_output().unwrap();

    assert!(
        !left_early,
        "it returned on the refusal, leaving the question with nobody behind it: {}",
        String::from_utf8_lossy(&done.stderr)
    );
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(said.contains("left behind"), "{said}");
    // And the question itself was put, which on this channel is the two
    // commands that answer it.
    assert!(said.contains("--write-back"), "{said}");
}

#[test]
fn a_refusal_that_raised_nothing_returns() {
    // The other half, and the reason the test above is not satisfied by a
    // program that never exits. A content file the built-in set does not
    // permit is refused with nothing held, so there is no front door worth
    // keeping.
    let world = Alone::new();
    let c = world.container("inner.zip", b"not a document");

    let mut child = world.run(&["open", c.to_str().unwrap()]).spawn().unwrap();
    assert!(
        finished(&mut child, Duration::from_secs(30)),
        "a refusal holding nothing should return at once"
    );
    let done = child.wait_with_output().unwrap();
    assert!(!done.status.success());
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(said.contains("not in the allowed set"), "{said}");
    assert!(
        session::scan(&world.sessions()).map_or(true, |s| s.is_empty()),
        "a refused open should leave no session"
    );
}

#[test]
fn asking_what_is_open_with_nobody_running_reads_the_state_directory() {
    let world = Alone::new();
    let done = world.run(&["sessions"]).output().unwrap();
    assert!(done.status.success());
    assert!(String::from_utf8_lossy(&done.stdout).contains("No sessions."));

    let c = world.container("report.txt", b"first");
    world.a_crashed_session(&c, "report.txt", b"edited");
    let done = world.run(&["sessions"]).output().unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(said.contains("report.txt"), "{said}");
    assert!(said.contains("--write-back"), "{said}");
}

/// Catches a leftover taken for an open session because of what its content
/// file is called.
#[test]
fn recover_tells_an_open_session_from_a_leftover_whatever_it_is_called() {
    let world = Alone::new();
    let gone = world.container("open, plan.txt", b"first");
    world.a_crashed_session(&gone, "open, plan.txt", b"edited");
    let leftover = session::scan(&world.sessions()).unwrap()[0].id();
    std::fs::remove_file(&gone).unwrap();

    let c = world.container("report.txt", b"first");
    let mut instance = world.run(&["open", c.to_str().unwrap()]).spawn().unwrap();
    let deadline = Instant::now() + LONG_ENOUGH;
    let open = loop {
        let found = session::scan(&world.sessions()).unwrap();
        if let Some(s) = found.iter().find(|s| s.id() != leftover) {
            break s.id();
        }
        assert!(Instant::now() < deadline, "nothing was opened");
        std::thread::sleep(Duration::from_millis(25));
    };
    let of_leftover = world.run(&["recover", &leftover]).output().unwrap();
    let of_open = world.run(&["recover", &open]).output().unwrap();
    let _ = instance.kill();
    let _ = instance.wait();

    let said = String::from_utf8_lossy(&of_leftover.stderr);
    assert!(of_leftover.status.success(), "{said}");
    let said = String::from_utf8_lossy(&of_open.stderr);
    assert!(!of_open.status.success(), "an open session was offered");
    assert!(said.contains("is open, not left behind"), "{said}");
}

#[test]
fn an_edit_left_by_a_crash_goes_back_when_the_container_is_opened() {
    // DESIGN §6.3, through the whole program rather than the engine:
    // the session below is what a crash leaves, and opening the container it
    // belongs to puts the edit back. The container on disk is the assertion.
    let world = Alone::new();
    let c = world.container("report.txt", b"first");
    world.a_crashed_session(&c, "report.txt", b"the edit that never landed");

    let mut child = world.run(&["open", c.to_str().unwrap()]).spawn().unwrap();
    let returned = finished(&mut child, LONG_ENOUGH);
    let _ = child.kill();
    let done = child.wait_with_output().unwrap();
    let said = String::from_utf8_lossy(&done.stderr);

    assert!(
        !said.contains("left behind"),
        "the person was asked about their own save: {said}"
    );
    // It stays, because it opened something: DESIGN §8 keeps the instance for
    // the session it just started, and there is no terminal-driven exit here.
    assert!(!returned || said.contains("is open"), "{said}");

    let mut held = slpc::Container::open(&c).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut held.content().unwrap(), &mut bytes).unwrap();
    assert_eq!(
        bytes, b"the edit that never landed",
        "the edit did not reach the container"
    );
}

// Unix, because every path it names is one: `/etc/slipcase/open.toml`, the XDG
// configuration file, and the socket under `$XDG_RUNTIME_DIR`. DESIGN §10 gives
// Windows a registry subtree instead of the first two and DESIGN §8 gives it a
// named pipe instead of the third, so the counterpart is a different test rather
// than this one widened: `Files::for_this_platform` reads nothing there and
// this would be asserting Linux's answers against Windows.
#[cfg(unix)]
#[test]
fn the_settings_verb_names_the_files_this_world_would_read() {
    // What the verb is for. The paths come out of `XDG_CONFIG_HOME` and
    // `XDG_STATE_HOME`, so the answer is a property of the environment and not
    // of the build, and this world's spellings are what should come back.
    //
    // Nothing is asserted about the resolved lists. `/etc/slipcase/open.toml`
    // is the one layer no environment variable moves — deliberately, since a
    // machine policy that could be redirected is not one — so a machine with a
    // real policy applied would fail an assertion about what is permitted, and
    // that assertion would be measuring the machine rather than the code.
    let world = Alone::new();
    let done = world.run(&["policy"]).output().unwrap();
    let said = String::from_utf8_lossy(&done.stdout);
    assert!(done.status.success(), "{said}");

    assert!(said.contains("/etc/slipcase/open.toml"), "{said}");
    assert!(
        said.contains(
            world
                .path()
                .join("config/slipcase-open/policy.toml")
                .to_str()
                .unwrap()
        ),
        "{said}"
    );
    assert!(said.contains(world.sessions().to_str().unwrap()), "{said}");
    assert!(
        said.contains(
            world
                .path()
                .join("run/slipcase-open/front-door")
                .to_str()
                .unwrap()
        ),
        "{said}"
    );
    // The user's own file is not there, and saying so is the point: somebody
    // asking where their settings live is usually asking where to put them.
    assert!(said.contains("not there"), "{said}");
}

// Unix, for the reason above: the file it breaks on is the XDG one, and Windows
// keeps its layers in the registry rather than in a file.
#[cfg(unix)]
#[test]
fn a_settings_file_that_will_not_parse_is_named_before_it_is_refused() {
    // The reason the locations are printed before anything is resolved. A
    // person runs this verb *because* something is wrong, and a resolution that
    // refuses to guess past a broken layer would otherwise print nothing at all
    // — leaving them with a complaint about a file and no list of the files
    // there are.
    let world = Alone::new();
    let config = world.path().join("config/slipcase-open");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("policy.toml"), "denied = [\"exe\"\n").unwrap();

    let done = world.run(&["policy"]).output().unwrap();
    let printed = String::from_utf8_lossy(&done.stdout);
    let complained = String::from_utf8_lossy(&done.stderr);

    assert!(!done.status.success(), "{printed}{complained}");
    assert!(
        printed.contains(config.join("policy.toml").to_str().unwrap()),
        "the broken file was not named in the listing: {printed}"
    );
    assert!(printed.contains("cannot be read"), "{printed}");
    // And the refusal says what is wrong with it, which the listing does not.
    assert!(complained.contains("unclosed array"), "{complained}");
}

#[test]
fn a_lone_path_is_an_open() {
    // DESIGN §4's double-click. On Windows a packaged handler is launched with
    // the container path and nothing else, and a manifest has nowhere to put a
    // verb in front of it the way the desktop entry does, so the verb has to be
    // implied. What is asserted is the implication rather than the platform,
    // which is why this runs everywhere.
    //
    // The content file is one the built-in set refuses, so both invocations stop
    // before the launcher and no application is handed anything. Comparing the
    // two against each other rather than against a fixed string is the point:
    // it says they are the same command, whatever that command says.
    let world = Alone::new();
    let c = world.container("inner.zip", b"not a document");

    let bare = world.run(&[c.to_str().unwrap()]).output().unwrap();
    let spelled = world.run(&["open", c.to_str().unwrap()]).output().unwrap();

    let said = String::from_utf8_lossy(&bare.stderr).to_string();
    assert!(!bare.status.success(), "{said}");
    assert!(said.contains("not in the allowed set"), "{said}");
    assert_eq!(bare.status.code(), spelled.status.code());
    assert_eq!(said, String::from_utf8_lossy(&spelled.stderr));
}

/// The one line a reported open writes, read the way the window reads it.
fn reported(child: &mut Child) -> String {
    use std::io::BufRead as _;
    let mut line = String::new();
    std::io::BufReader::new(child.stdout.take().unwrap())
        .read_line(&mut line)
        .unwrap();
    line
}

#[test]
fn a_reported_open_says_ok_and_keeps_watching() {
    let world = Alone::new();
    let c = world.container("report.txt", b"first");

    let mut child = world
        .run(&["open", "--report", c.to_str().unwrap()])
        .spawn()
        .unwrap();
    let said = reported(&mut child);
    let left = finished(&mut child, Duration::from_millis(500));
    let _ = child.kill();
    let _ = child.wait();

    assert_eq!(said, "ok\n");
    assert!(!left, "nothing is left to write the edits back");
}

#[test]
fn a_reported_refusal_is_one_line_with_the_reason() {
    let world = Alone::new();
    let c = world.container("inner.zip", b"not a document");
    let missing = world.path().join("missing.slpc");

    for (path, reason) in [(&c, "not in the allowed set"), (&missing, "missing.slpc")] {
        let mut child = world
            .run(&["open", "--report", path.to_str().unwrap()])
            .spawn()
            .unwrap();
        let ended = finished(&mut child, Duration::from_secs(30));
        let _ = child.kill();
        let done = child.wait_with_output().unwrap();
        let said = String::from_utf8_lossy(&done.stdout);
        assert!(ended, "a refusal holding nothing should return");
        assert!(!done.status.success());
        assert!(said.starts_with("err ") && said.contains(reason), "{said}");
        assert_eq!(said.lines().count(), 1, "{said}");
    }
}

#[test]
fn a_reported_open_reaches_a_running_instance() {
    let world = Alone::new();
    let first = world.container("one.txt", b"first");
    let second = world.container("two.txt", b"second");

    let mut instance = world
        .run(&["open", "--report", first.to_str().unwrap()])
        .spawn()
        .unwrap();
    let up = reported(&mut instance);
    let handed = world
        .run(&["open", "--report", second.to_str().unwrap()])
        .output()
        .unwrap();
    let open = session::scan(&world.sessions()).unwrap().len();
    let _ = instance.kill();
    let _ = instance.wait();

    assert_eq!(up, "ok\n");
    assert_eq!(String::from_utf8_lossy(&handed.stdout), "ok\n");
    assert_eq!(open, 2);
}

/// The program with a stand-in for the window beside it, which writes down the
/// arguments it was given, each ended by a NUL.
#[cfg(unix)]
struct Paired {
    world: Alone,
}

#[cfg(unix)]
impl Paired {
    fn new() -> Self {
        let world = Alone::new();
        let beside = world.path().join("installed");
        std::fs::create_dir(&beside).unwrap();
        install(
            Path::new(env!("CARGO_BIN_EXE_slipcase-open")),
            &beside.join("slipcase-open"),
        );
        let shown = world.path().join("shown");
        script(
            &beside.join("slipcase-desktop"),
            &format!(
                "printf '%s\\0' \"$@\" > '{0}.part'\nmv '{0}.part' '{0}'",
                shown.display()
            ),
        );
        Self { world }
    }

    fn settings(&self, text: &str) {
        let dir = self.world.path().join("config/slipcase-open");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("policy.toml"), text).unwrap();
    }

    fn command(&self) -> Command {
        let borrowed = self.world.run(&[]);
        let mut command = Command::new(self.world.path().join("installed/slipcase-open"));
        command
            .envs(borrowed.get_envs().filter_map(|(k, v)| Some((k, v?))))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// What a package upgrade does: the new file is renamed over the old one,
    /// which goes on running.
    #[cfg(target_os = "linux")]
    fn upgrade(&self) {
        let installed = self.world.path().join("installed/slipcase-open");
        let new = installed.with_extension("new");
        install(Path::new(env!("CARGO_BIN_EXE_slipcase-open")), &new);
        std::fs::rename(new, installed).unwrap();
    }

    /// Run with these arguments until it ends or settles down to watch, and
    /// say what it wrote to its error stream.
    fn run(&self, args: &[&std::ffi::OsStr]) -> String {
        let mut child = self.command().args(args).spawn().unwrap();
        finished(&mut child, Duration::from_secs(1));
        let _ = child.kill();
        let done = child.wait_with_output().unwrap();
        String::from_utf8_lossy(&done.stderr).into_owned()
    }

    /// What the window was asked to show, once it has been.
    fn shown(&self) -> Option<Vec<u8>> {
        let deadline = Instant::now() + Duration::from_secs(1);
        while Instant::now() < deadline {
            if let Ok(args) = std::fs::read(self.world.path().join("shown")) {
                return Some(args);
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        None
    }

    fn opened(&self) -> bool {
        session::scan(&self.world.sessions()).is_ok_and(|s| !s.is_empty())
    }
}

#[cfg(unix)]
fn ended(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt as _;
    let mut bytes = path.as_os_str().as_bytes().to_vec();
    bytes.push(0);
    bytes
}

#[test]
#[cfg(unix)]
fn a_lone_path_opens_the_window_when_asked_to() {
    let p = Paired::new();
    let c = p.world.container("report.txt", b"first");
    p.settings("double_click = \"flyleaf\"\n");
    p.run(&[c.as_os_str()]);
    assert_eq!(p.shown(), Some(ended(&c)));
    assert!(!p.opened(), "both were opened");
}

#[test]
#[cfg(unix)]
fn a_lone_path_opens_the_content_file_otherwise() {
    let p = Paired::new();
    let c = p.world.container("report.txt", b"first");
    p.run(&[c.as_os_str()]);
    assert!(p.opened());
    assert_eq!(p.shown(), None);
}

#[test]
#[cfg(unix)]
fn the_open_verb_ignores_the_setting() {
    let p = Paired::new();
    let c = p.world.container("report.txt", b"first");
    p.settings("double_click = \"flyleaf\"\n");
    p.run(&["open".as_ref(), c.as_os_str()]);
    assert!(p.opened());
    assert_eq!(p.shown(), None);
}

#[test]
#[cfg(unix)]
fn a_damaged_container_goes_to_the_window() {
    // The window has a state for every way a container can be wrong. A
    // notification has a sentence.
    let p = Paired::new();
    let c = p.world.path().join("damaged.slpc");
    std::fs::write(&c, b"not a container").unwrap();
    p.run(&[c.as_os_str()]);
    assert_eq!(p.shown(), Some(ended(&c)));
}

#[test]
#[cfg(unix)]
fn a_path_with_nothing_at_it_does_not_raise_the_window() {
    let p = Paired::new();
    let said = p.run(&[p.world.path().join("gone.slpc").as_os_str()]);
    assert!(said.contains("gone.slpc"), "{said}");
    assert_eq!(p.shown(), None);
}

#[test]
#[cfg(unix)]
fn a_settings_file_that_will_not_parse_opens_nothing_and_says_so() {
    let p = Paired::new();
    let c = p.world.container("report.txt", b"first");
    p.settings("double_click = \n");
    let said = p.run(&[c.as_os_str()]);
    assert!(said.contains("policy.toml"), "{said}");
    assert!(!p.opened());
    assert_eq!(p.shown(), None);
}

#[test]
#[cfg(unix)]
fn a_missing_window_leaves_the_content_file_opening() {
    let p = Paired::new();
    let c = p.world.container("report.txt", b"first");
    p.settings("double_click = \"flyleaf\"\n");
    std::fs::remove_file(p.world.path().join("installed/slipcase-desktop")).unwrap();
    p.run(&[c.as_os_str()]);
    assert!(p.opened(), "a double-click did nothing");
}

#[test]
#[cfg(unix)]
fn view_passes_the_path_unchanged() {
    use std::os::unix::ffi::OsStrExt as _;
    for name in [&b"my  report.slpc"[..], b"r\xe9port.slpc"] {
        let p = Paired::new();
        let c = p.world.path().join(std::ffi::OsStr::from_bytes(name));
        p.run(&["view".as_ref(), c.as_os_str()]);
        assert_eq!(p.shown(), Some(ended(&c)));
    }
}

/// The defect this catches is an upgrade that does nothing until logout: the
/// instance started before it goes on answering every double-click. The other
/// half is what taking over from it must not lose: a document still open in an
/// editor keeps its directory, and its next save still reaches the container.
#[test]
#[cfg(target_os = "linux")]
fn an_open_after_an_upgrade_takes_over_from_the_instance_before_it() {
    let p = Paired::new();
    let first = p.world.container("one.txt", b"first");
    let second = p.world.container("two.txt", b"second");
    let open = |c: &Path| {
        let mut child = p
            .command()
            .args(["open", "--report"])
            .arg(c)
            .spawn()
            .unwrap();
        assert_eq!(reported(&mut child), "ok\n");
        child
    };

    let mut old = open(&first);
    let held = session::scan(&p.world.sessions()).unwrap().remove(0);
    p.upgrade();
    let mut new = open(&second);

    let stepped_down = finished(&mut old, Duration::from_secs(1));
    let kept = held.content_path().exists();
    let mut landed = false;
    if kept {
        std::fs::write(held.content_path(), b"saved after the upgrade").unwrap();
        let deadline = Instant::now() + LONG_ENOUGH;
        while !landed && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(50));
            landed = content_of(&first) == b"saved after the upgrade";
        }
    }
    let mut again = open(&first);
    let handed_over = finished(&mut again, LONG_ENOUGH);
    let sessions = session::scan(&p.world.sessions()).unwrap().len();
    for child in [&mut old, &mut new, &mut again] {
        let _ = child.kill();
        let _ = child.wait();
    }

    assert!(stepped_down, "the old instance is still answering");
    assert!(kept, "the document was removed from under its editor");
    assert!(
        landed,
        "a save after the upgrade did not reach its container"
    );
    assert!(handed_over, "the new instance was not reached");
    assert_eq!(sessions, 2, "a container was opened twice");
}

#[cfg(target_os = "linux")]
fn content_of(container: &Path) -> Vec<u8> {
    let mut container = slpc::Container::open(container).unwrap();
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(&mut container.content().unwrap(), &mut bytes).unwrap();
    bytes
}
