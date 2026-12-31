use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use domain::StoreError;
use rusqlite::{Connection, OpenFlags, Row, params};

use crate::upgrade;

pub(crate) const TOKEN_KEY: &str = "portflow_token";

/// The database of the dashboard. It holds student data and the Portflow token, so only the user
/// may read the file.
pub struct Database(Mutex<Connection>);

impl Database {
    /// Opens the database, makes it if needed, and brings an older one up to date.
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        private_file(path, OpenOptions::new().create(true).truncate(false))?;
        let mut connection = Connection::open(path)?;
        connection.pragma_update(None, "foreign_keys", true)?;
        upgrade::run(&mut connection)?;
        Ok(Self(Mutex::new(connection)))
    }

    /// Copies a database without its token. The original is only read, and an existing file at
    /// `target` is never replaced.
    pub fn copy(original: &Path, target: &Path) -> Result<(), StoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let source = Connection::open_with_flags(original, flags)?;
        if let Some(folder) = target.parent() {
            fs::create_dir_all(folder)?;
        }
        private_file(target, OpenOptions::new().create_new(true))?;
        let copied = copy_into(&source, target);
        if copied.is_err() {
            fs::remove_file(target)?;
        }
        copied
    }

    pub(crate) fn connection(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Every row of a query without parameters.
pub(crate) fn all<T>(
    db: &Connection,
    sql: &str,
    read: impl FnMut(&Row) -> rusqlite::Result<T>,
) -> rusqlite::Result<Vec<T>> {
    db.prepare(sql)?.query_map([], read)?.collect()
}

fn copy_into(source: &Connection, target: &Path) -> Result<(), StoreError> {
    let path = target
        .to_str()
        .ok_or("the path of the copy is not valid text")?;
    source.execute("VACUUM INTO ?1", params![path])?;
    let copy = Connection::open(target)?;
    // Without this the token stays in the file, in a part that is no longer used.
    copy.pragma_update(None, "secure_delete", true)?;
    copy.execute("DELETE FROM settings WHERE key = ?1", params![TOKEN_KEY])?;
    Ok(())
}

#[cfg(unix)]
fn private_file(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let file = options.write(true).mode(0o600).open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

/// Windows has no such permissions; there the folder of the user protects the file.
#[cfg(not(unix))]
fn private_file(path: &Path, options: &mut OpenOptions) -> io::Result<File> {
    options.write(true).open(path)
}
