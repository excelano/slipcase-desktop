//! Taking over from an instance an upgrade has replaced.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! A package upgrade on Linux renames a new program over the old one, and the
//! instance already running goes on running the old one. It holds the front
//! door for as long as it holds a session, which can be until logout, so
//! without this an upgrade changes nothing a person can see.
//!
//! The newcomer does all of it, and asks only what every released version
//! answers, so it takes over from versions that know nothing about this.
//! Windows has no such instance: a program there cannot be replaced while it
//! runs.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use rustix::net::sockopt::socket_peercred;
use rustix::process::{getuid, kill_process, Pid, Signal};

use crate::ipc::{self, Request, Response};

/// How long a replaced instance is given to go.
const GOING: Duration = Duration::from_secs(2);

const POLL: Duration = Duration::from_millis(10);

/// Stop the instance behind `door` where its program has been replaced, and
/// say which sessions it was holding.
///
/// Nothing where there is no such instance, or where it would not go: the
/// request is then handed to it, as to any other.
#[must_use]
pub fn take_over(door: &Path) -> Vec<String> {
    let Some(old) = replaced_instance(door) else {
        return Vec::new();
    };
    let Ok(Some(Response::Ok(lines))) = ipc::hand_over(door, &Request::List) else {
        return Vec::new();
    };
    // The same end as logging out, which every session survives on disk.
    if kill_process(old, Signal::TERM).is_err() {
        return Vec::new();
    }
    let deadline = Instant::now() + GOING;
    while runs_a_replaced_program(old) {
        if Instant::now() > deadline {
            return Vec::new();
        }
        std::thread::sleep(POLL);
    }
    lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .map(ToOwned::to_owned)
        .collect()
}

fn replaced_instance(door: &Path) -> Option<Pid> {
    let peer = socket_peercred(crate::endpoint::connect(door).ok()?).ok()?;
    (peer.uid == getuid() && runs_a_replaced_program(peer.pid)).then_some(peer.pid)
}

/// Whether another file is now where this process's program was.
fn runs_a_replaced_program(pid: Pid) -> bool {
    std::fs::read_link(format!("/proc/{}/exe", pid.as_raw_nonzero()))
        .ok()
        .and_then(|program| replaced_path(&program))
        .is_some_and(|path| path.exists())
}

/// Where a program was, from the way the kernel names one no longer there.
fn replaced_path(program: &Path) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt as _;
    let path = program.as_os_str().as_bytes().strip_suffix(b" (deleted)")?;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(path)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The defect this catches is an instance stopped for having been
    /// uninstalled, or for nothing at all.
    #[test]
    fn only_a_program_the_kernel_calls_deleted_was_replaced() {
        assert_eq!(replaced_path(Path::new("/usr/bin/slipcase-open")), None);
        assert_eq!(
            replaced_path(Path::new("/usr/bin/slipcase-open (deleted)")),
            Some(PathBuf::from("/usr/bin/slipcase-open"))
        );
        assert!(!runs_a_replaced_program(rustix::process::getpid()));
    }
}
