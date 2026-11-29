//! File access and interprocess locks for trusted local directories.
use crate::Result;
use std::{
    fs::{self, File, OpenOptions, TryLockError},
    io::Read,
    path::Path,
};

pub fn plain(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Windows junctions and other reparse points can redirect filesystem access.
        metadata.file_attributes() & 0x400 == 0
    }
    #[cfg(not(windows))]
    {
        !metadata.file_type().is_symlink()
    }
}

pub fn regular(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true);
    open(path, options)
}

fn open(path: &Path, options: OpenOptions) -> Result<File> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.is_file() || !plain(&metadata) => {
            return Err(format!("not a regular file: {}", path.display()).into())
        }
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error.into()),
        _ => {}
    }
    #[cfg(unix)]
    let options = {
        use std::os::unix::fs::OpenOptionsExt;
        let mut options = options;
        options
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .mode(0o600);
        options
    };
    #[cfg(windows)]
    let options = {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let mut options = options;
        options.custom_flags(FILE_FLAG_OPEN_REPARSE_POINT);
        options
    };
    let file = options.open(path)?;
    let metadata = file.metadata()?;
    if !metadata.is_file() || !plain(&metadata) {
        return Err(format!("not a regular file: {}", path.display()).into());
    }
    Ok(file)
}

pub fn bounded(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let file = regular(path)?;
    if file.metadata()?.len() > limit {
        return Err(format!("file exceeds {limit} bytes: {}", path.display()).into());
    }
    let mut bytes = Vec::new();
    file.take(limit + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(format!("file exceeds {limit} bytes: {}", path.display()).into());
    }
    Ok(bytes)
}

pub fn lock(path: &Path, shared: bool) -> Result<File> {
    let mut options = OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    let file = open(path, options)?;
    let result = if shared {
        file.try_lock_shared()
    } else {
        file.try_lock()
    };
    match result {
        Ok(()) => Ok(file),
        Err(TryLockError::WouldBlock) => Err(format!(
            "another EnvForge operation holds {}; retry after it finishes",
            path.display()
        )
        .into()),
        Err(TryLockError::Error(error)) => {
            Err(format!("cannot lock {}: {error}", path.display()).into())
        }
    }
}
