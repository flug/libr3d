//! Leaving root at startup.
//!
//! Container platforms usually start the server as root, with a library
//! folder that belongs to a regular user (such as `nobody:users`, 99:100, on
//! many NAS systems). Started as root, libr3d switches to the owner of the
//! library folder, or to the user given by the `PUID` and `PGID` environment
//! variables, before it touches any file: it can then write to the folder,
//! and the files it creates belong to that user. It stays root only when the
//! folder belongs to root and no other user is asked for.

use std::io;
use std::path::Path;

/// A user id and a group id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ids {
    pub uid: u32,
    pub gid: u32,
}

/// What [`leave_root`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The process was not started as root.
    NotRoot,
    /// The process now runs as this user.
    Switched(Ids),
    /// The process stays root: the library folder belongs to root.
    StaysRoot,
}

/// Picks the user to run as, given the owner of the library folder and the
/// `PUID` and `PGID` variables. `None` means staying root.
pub fn target(owner: Option<Ids>, puid: Option<u32>, pgid: Option<u32>) -> Option<Ids> {
    let uid = puid.or(owner.map(|ids| ids.uid))?;
    let gid = pgid.or(owner.map(|ids| ids.gid)).unwrap_or(uid);
    (uid != 0).then_some(Ids { uid, gid })
}

/// Switches from root to the user that should own the library. Must run
/// before any other thread is started.
#[cfg(unix)]
pub fn leave_root(library: &Path) -> io::Result<Outcome> {
    use std::os::unix::fs::MetadataExt;

    // SAFETY: geteuid has no preconditions and cannot fail.
    if unsafe { libc::geteuid() } != 0 {
        return Ok(Outcome::NotRoot);
    }
    let owner = std::fs::metadata(library).ok().map(|meta| Ids {
        uid: meta.uid(),
        gid: meta.gid(),
    });
    let Some(ids) = target(owner, env_id("PUID")?, env_id("PGID")?) else {
        return Ok(Outcome::StaysRoot);
    };
    // SAFETY: plain system calls without pointers to Rust data; the process
    // is still single threaded, so every thread changes user.
    unsafe {
        check(libc::setgroups(0, std::ptr::null()), "setgroups")?;
        check(libc::setgid(ids.gid), "setgid")?;
        check(libc::setuid(ids.uid), "setuid")?;
    }
    Ok(Outcome::Switched(ids))
}

#[cfg(not(unix))]
pub fn leave_root(_library: &Path) -> io::Result<Outcome> {
    Ok(Outcome::NotRoot)
}

#[cfg(unix)]
fn check(result: libc::c_int, call: &str) -> io::Result<()> {
    if result == 0 {
        Ok(())
    } else {
        let err = io::Error::last_os_error();
        Err(io::Error::new(
            err.kind(),
            format!("cannot leave root ({call}): {err}"),
        ))
    }
}

#[cfg(unix)]
fn env_id(name: &str) -> io::Result<Option<u32>> {
    match std::env::var(name) {
        Ok(value) if !value.trim().is_empty() => value.trim().parse().map(Some).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{name} must be a numeric id, not {value:?}"),
            )
        }),
        _ => Ok(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: Ids = Ids { uid: 99, gid: 100 };

    #[test]
    fn runs_as_the_owner_of_the_library() {
        assert_eq!(target(Some(OWNER), None, None), Some(OWNER));
    }

    #[test]
    fn stays_root_for_a_folder_of_root() {
        assert_eq!(target(Some(Ids { uid: 0, gid: 0 }), None, None), None);
        assert_eq!(target(None, None, None), None);
    }

    #[test]
    fn puid_and_pgid_win() {
        assert_eq!(
            target(Some(OWNER), Some(1000), Some(1001)),
            Some(Ids { uid: 1000, gid: 1001 })
        );
        assert_eq!(
            target(Some(OWNER), None, Some(1001)),
            Some(Ids { uid: 99, gid: 1001 })
        );
        assert_eq!(target(None, Some(1000), None), Some(Ids { uid: 1000, gid: 1000 }));
        assert_eq!(target(Some(OWNER), Some(0), None), None);
    }
}
