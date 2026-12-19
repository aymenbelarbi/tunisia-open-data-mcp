//! Who may touch the cache directory, and what an entry file must look like to be read (#320).
//!
//! # The control
//!
//! ADR-0009 decision 6: a private directory is the control, not a hash. A writer who can
//! plant a file can rewrite a stored hash as well, and a keyed MAC would need a key that has
//! to be stored somewhere. So the directory must belong to the user running the server and
//! must not be writable by anyone else, and every entry file is held to the same standard
//! before it is read.
//!
//! - A directory the server creates is made `0700`.
//! - A directory that exists is refused when it belongs to another user or is writable by its
//!   group or by everyone ([`CacheError::UnsafeDirectory`]). One that is merely readable by
//!   others is used, with a warning: it was made under a default umask before this check
//!   existed, and the entries are public portal data.
//! - An entry file is skipped, with a warning and without being deleted, when it is not a
//!   regular file, belongs to another user, is writable by group or others, or is larger
//!   than [`MAX_ENTRY_BYTES`].
//!
//! On a platform without Unix permissions only the size and file-type checks apply.

use std::path::Path;

use crate::error::CacheError;

/// The largest entry file read back. Entries are parsed catalogues and tables; the cap keeps a
/// planted or runaway file from being read whole into memory.
pub(crate) const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;

/// Who this process is, as the owner of files it creates. `0` where there is no such notion.
pub(crate) type Owner = u32;

/// Create `dir` and its missing parents, owner-only where the platform has modes.
pub(crate) fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt as _;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
    }
    #[cfg(not(unix))]
    {
        std::fs::create_dir_all(dir)
    }
}

/// The user this process runs as, learned by creating a file and reading who owns it. The
/// workspace forbids `unsafe`, so `geteuid` is not called.
#[cfg(unix)]
fn own_uid(dir: &Path) -> std::io::Result<Owner> {
    use std::os::unix::fs::MetadataExt as _;
    static PROBES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let probe = dir.join(format!(
        ".owner.probe-{}-{}",
        std::process::id(),
        PROBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)?;
    let uid = std::fs::metadata(&probe).map(|m| m.uid());
    let _ = std::fs::remove_file(&probe);
    uid
}

/// Refuse a directory that is not ours alone to write. Returns who owns files we create.
#[cfg(unix)]
pub(crate) fn check_dir(dir: &Path) -> Result<Owner, CacheError> {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
    let io = |source| CacheError::Io {
        path: dir.to_path_buf(),
        source,
    };
    let unsafe_dir = |reason: String| CacheError::UnsafeDirectory {
        dir: dir.to_path_buf(),
        reason,
    };
    let meta = std::fs::metadata(dir).map_err(io)?;
    if !meta.is_dir() {
        return Err(unsafe_dir("it is not a directory".to_owned()));
    }
    let me = own_uid(dir).map_err(io)?;
    if meta.uid() != me {
        return Err(unsafe_dir(format!(
            "it belongs to user {}, not to the user running the server ({me}); \
             use a directory of your own",
            meta.uid()
        )));
    }
    let mode = meta.permissions().mode() & 0o777;
    if mode & 0o022 != 0 {
        return Err(unsafe_dir(format!(
            "its mode is {mode:03o}, which lets other users write to it, and so plant \
             entries the server would serve as portal data; run `chmod 700` on it"
        )));
    }
    if mode & 0o077 != 0 {
        tracing::warn!(
            dir = %dir.display(),
            mode = format_args!("{mode:03o}"),
            "cache directory is readable by other users; `chmod 700` it"
        );
    }
    Ok(me)
}

#[cfg(not(unix))]
pub(crate) fn check_dir(_dir: &Path) -> Result<Owner, CacheError> {
    Ok(0)
}

/// Why an entry file must not be read, or `None` if it may be.
pub(crate) fn refuse_entry(path: &Path, owner: Owner) -> Option<String> {
    let meta = match std::fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) => return Some(format!("cannot be inspected: {}", e.kind())),
    };
    if !meta.file_type().is_file() {
        return Some("is not a regular file".to_owned());
    }
    if meta.len() > MAX_ENTRY_BYTES {
        return Some(format!(
            "is {} bytes, over the {MAX_ENTRY_BYTES} byte limit",
            meta.len()
        ));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
        if meta.uid() != owner {
            return Some(format!(
                "belongs to user {}, not to the user running the server",
                meta.uid()
            ));
        }
        let mode = meta.permissions().mode() & 0o777;
        if mode & 0o022 != 0 {
            return Some(format!("has mode {mode:03o}, writable by other users"));
        }
    }
    #[cfg(not(unix))]
    let _ = owner;
    None
}

/// When the file was last written, in epoch seconds, if the platform says.
pub(crate) fn modified_unix(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| d.as_secs())
}
