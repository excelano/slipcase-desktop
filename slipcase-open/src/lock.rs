//! One writer to a container at a time.
//
// Author: David M. Anderson
// Built with AI assistance (Claude, Anthropic)
//
//! The window and the resident instance both read a container, rebuild it and
//! rename the result over it. Each rereads before it writes, so writes one
//! after another are safe and overlapping ones lose the first. The lock is held
//! from the reread to the rename.
//!
//! The lock is on a file of its own, under the state directory both programs
//! share. A lock on the container would be on an inode the rename replaces.
//! Lock files stay: removing one another process has open would let a third
//! process lock a new file of the same name while the second holds the old.

use std::fs::{File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::session::create_private_dir_all;

/// How long a writer waits for another to finish.
pub const WAIT: Duration = Duration::from_secs(3);

/// How often a waiting writer asks again.
const POLL: Duration = Duration::from_millis(50);

/// The right to write one container, given up on drop.
#[derive(Debug)]
pub struct ContainerLock {
    _file: File,
}

/// Where the locks are kept: beside the sessions.
#[must_use]
pub fn dir(sessions_root: &Path) -> PathBuf {
    sessions_root.with_file_name("locks")
}

/// One spelling for a container, whichever way it was named.
#[cfg(not(windows))]
fn resolved(container: &Path) -> io::Result<PathBuf> {
    container.canonicalize()
}

/// One spelling for a container, found without opening it. Windows refuses to
/// rename over a file anybody has open, and resolving the container's own path
/// opens it, so a writer asking for the lock would stop the one that has it. A
/// symbolic link to a container is therefore a container of its own here.
#[cfg(windows)]
fn resolved(container: &Path) -> io::Result<PathBuf> {
    let absolute = std::path::absolute(container)?;
    let (Some(folder), Some(name)) = (absolute.parent(), absolute.file_name()) else {
        return Err(io::ErrorKind::InvalidInput.into());
    };
    Ok(folder.canonicalize()?.join(name.to_ascii_lowercase()))
}

/// Take the right to write `container`, waiting up to `wait` for it. `None` is
/// another writer still at work when the wait ran out.
///
/// Two containers whose names collide share a lock, which costs a wait and
/// nothing else.
///
/// # Errors
///
/// Where the container cannot be reached, or the lock file cannot be made.
pub fn acquire(dir: &Path, container: &Path, wait: Duration) -> io::Result<Option<ContainerLock>> {
    let container = resolved(container)?;
    create_private_dir_all(dir)?;
    let name = crc32fast::hash(container.as_os_str().as_encoded_bytes());
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!("{name:08x}.lock")))?;

    let deadline = Instant::now() + wait;
    loop {
        match file.try_lock() {
            Ok(()) => return Ok(Some(ContainerLock { _file: file })),
            Err(TryLockError::WouldBlock) if Instant::now() < deadline => {
                std::thread::sleep(POLL);
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(e)) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{acquire, WAIT};
    use std::fs;
    use std::time::Duration;

    const BRIEFLY: Duration = Duration::from_millis(100);

    #[test]
    fn a_second_holder_waits_and_gives_up() {
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path().join("a.slpc");
        fs::write(&c, b"x").unwrap();
        let held = acquire(tmp.path(), &c, WAIT).unwrap();
        assert!(held.is_some());
        assert!(acquire(tmp.path(), &c, BRIEFLY).unwrap().is_none());
    }

    #[test]
    fn dropping_it_lets_the_next_one_in() {
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path().join("a.slpc");
        fs::write(&c, b"x").unwrap();
        drop(acquire(tmp.path(), &c, WAIT).unwrap());
        assert!(acquire(tmp.path(), &c, BRIEFLY).unwrap().is_some());
    }

    #[test]
    fn two_containers_do_not_block_each_other() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, b) = (tmp.path().join("a.slpc"), tmp.path().join("b.slpc"));
        fs::write(&a, b"x").unwrap();
        fs::write(&b, b"x").unwrap();
        let _held = acquire(tmp.path(), &a, WAIT).unwrap().unwrap();
        assert!(acquire(tmp.path(), &b, BRIEFLY).unwrap().is_some());
    }

    /// Catches a writer asking for the lock opening the container itself, which
    /// makes Windows refuse the rename of the writer that has it.
    #[test]
    #[cfg(windows)]
    fn asking_does_not_stop_the_holder_from_replacing_the_container() {
        use std::sync::atomic::{AtomicBool, Ordering};
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path().join("a.slpc");
        fs::write(&c, b"x").unwrap();
        let locks = tmp.path().join("locks");
        let _held = acquire(&locks, &c, WAIT).unwrap().unwrap();
        let done = AtomicBool::new(false);
        let refused = std::thread::scope(|s| {
            s.spawn(|| {
                while !done.load(Ordering::Relaxed) {
                    assert!(acquire(&locks, &c, Duration::ZERO).unwrap().is_none());
                }
            });
            let refused = (0..300)
                .filter(|_| {
                    let new = tempfile::NamedTempFile::new_in(tmp.path()).unwrap();
                    new.persist(&c).is_err()
                })
                .count();
            done.store(true, Ordering::Relaxed);
            refused
        });
        assert_eq!(refused, 0);
    }

    #[test]
    #[cfg(windows)]
    fn two_spellings_of_a_name_are_one_container() {
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path().join("a.slpc");
        fs::write(&c, b"x").unwrap();
        let locks = tmp.path().join("locks");
        let _held = acquire(&locks, &c, WAIT).unwrap().unwrap();
        let other = tmp.path().join("A.SLPC");
        assert!(acquire(&locks, &other, BRIEFLY).unwrap().is_none());
    }

    #[test]
    #[cfg(unix)]
    fn a_symlink_and_its_target_are_one_container() {
        let tmp = tempfile::tempdir().unwrap();
        let (a, link) = (tmp.path().join("a.slpc"), tmp.path().join("link.slpc"));
        fs::write(&a, b"x").unwrap();
        std::os::unix::fs::symlink(&a, &link).unwrap();
        let _held = acquire(tmp.path(), &a, WAIT).unwrap().unwrap();
        assert!(acquire(tmp.path(), &link, BRIEFLY).unwrap().is_none());
    }

    #[test]
    #[cfg(unix)]
    fn the_lock_directory_is_the_owners_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let tmp = tempfile::tempdir().unwrap();
        let c = tmp.path().join("a.slpc");
        fs::write(&c, b"x").unwrap();
        let dir = super::dir(&tmp.path().join("state").join("sessions"));
        assert_eq!(dir, tmp.path().join("state").join("locks"));
        drop(acquire(&dir, &c, WAIT).unwrap());
        let mode = fs::metadata(&dir).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}
