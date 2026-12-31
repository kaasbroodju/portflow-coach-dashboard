//! The settings and the token (tests/test_portflow.py), and the copy of the Python database (spec 085, F4).

use std::fs;
use std::path::Path;

use domain::{ConnectionStore, Settings, Token};
use local_repository::Database;
use rusqlite::Connection;
use tempfile::TempDir;

const SECRET: &str = "geheim.nep.token";

fn people(path: &Path) -> Vec<(String, String, bool)> {
    let db = Connection::open(path).unwrap();
    let mut query = db
        .prepare("SELECT first_name, last_name, is_coach FROM staff ORDER BY name")
        .unwrap();
    let rows = query
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap();
    rows.map(Result::unwrap).collect()
}

#[cfg(unix)]
fn assert_only_for_the_user(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}

#[cfg(not(unix))]
fn assert_only_for_the_user(_: &Path) {}

#[test]
fn stores_and_deletes_the_token() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("data/dashboard.sqlite3");
    let database = Database::open(&path).unwrap();
    assert_only_for_the_user(&path);
    assert_eq!(database.setting("other"), None);
    database.set_setting("other", "1").unwrap();
    assert_eq!(database.token(), None);
    database.save_token(&Token::new("abc.def.ghi")).unwrap();
    database.save_token(&Token::new(SECRET)).unwrap();
    assert_eq!(
        Database::open(&path).unwrap().token(),
        Some(Token::new(SECRET))
    );
    database.delete_token().unwrap();
    assert_eq!(database.token(), None);
    assert_eq!(database.setting("other").as_deref(), Some("1"));
}

#[test]
fn an_existing_database_becomes_readable_for_the_user_only() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("dashboard.sqlite3");
    drop(Connection::open(&path).unwrap());
    Database::open(&path).unwrap();
    assert_only_for_the_user(&path);
}

#[test]
fn the_user_becomes_coach_only_once() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("dashboard.sqlite3");
    let database = Database::open(&path).unwrap();
    database.add_user_as_coach("Anna van der Berg").unwrap();
    let anna = ("Anna".to_string(), "van der Berg".to_string(), true);
    assert_eq!(people(&path), [anna]);
    Connection::open(&path)
        .unwrap()
        .execute("DELETE FROM staff", [])
        .unwrap();
    database.add_user_as_coach("Anna van der Berg").unwrap();
    assert_eq!(people(&path), []);
}

#[test]
fn an_existing_guild_master_also_becomes_coach() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("dashboard.sqlite3");
    let database = Database::open(&path).unwrap();
    let insert = "INSERT INTO staff (name, is_guild_master) VALUES ('Bo Smit', 1)";
    Connection::open(&path)
        .unwrap()
        .execute(insert, [])
        .unwrap();
    database.add_user_as_coach("Bo Smit").unwrap();
    assert_eq!(
        people(&path),
        [("Bo".to_string(), "Smit".to_string(), true)]
    );
}

#[test]
fn the_copy_has_the_data_without_the_token_and_leaves_the_original_alone() {
    let folder = TempDir::new().unwrap();
    let (python, copy) = (
        folder.path().join("python.sqlite3"),
        folder.path().join("rust/copy.sqlite3"),
    );
    let original = Database::open(&python).unwrap();
    original.add_user_as_coach("Anna Bakker").unwrap();
    original.save_token(&Token::new(SECRET)).unwrap();
    drop(original);
    let before = fs::read(&python).unwrap();

    Database::copy(&python, &copy).unwrap();
    assert_only_for_the_user(&copy);
    let bytes = fs::read(&copy).unwrap();
    let secret = SECRET.as_bytes();
    assert!(
        !bytes.windows(secret.len()).any(|part| part == secret),
        "the token is in the file"
    );
    let database = Database::open(&copy).unwrap();
    assert_eq!(database.token(), None);
    assert_eq!(people(&copy).len(), 1);
    database.set_setting("other", "1").unwrap();
    assert_eq!(fs::read(&python).unwrap(), before);
}

#[test]
fn a_copy_never_replaces_a_database() {
    let folder = TempDir::new().unwrap();
    let (python, copy) = (
        folder.path().join("python.sqlite3"),
        folder.path().join("copy.sqlite3"),
    );
    Database::open(&python).unwrap();
    Database::open(&copy)
        .unwrap()
        .set_setting("mine", "1")
        .unwrap();
    assert!(Database::copy(&python, &copy).is_err());
    assert_eq!(
        Database::open(&copy).unwrap().setting("mine").as_deref(),
        Some("1")
    );
}

#[test]
fn a_copy_of_nothing_leaves_nothing_behind() {
    let folder = TempDir::new().unwrap();
    let copy = folder.path().join("copy.sqlite3");
    assert!(Database::copy(&folder.path().join("missing.sqlite3"), &copy).is_err());
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 0);
}
