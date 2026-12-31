//! The settings and the token, for the Portflow connection.

use domain::{ConnectionStore, Settings, StoreError, Token};
use rusqlite::{Connection, OptionalExtension, params};

use crate::Database;
use crate::database::TOKEN_KEY;

const USER_ADDED_AS_COACH: &str = "user_added_as_coach";

fn setting(db: &Connection, key: &str) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT value FROM settings WHERE key = ?1";
    Ok(db
        .query_row(sql, params![key], |row| row.get(0))
        .optional()?
        .flatten())
}

fn set_setting(db: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    db.execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

impl Settings for Database {
    fn setting(&self, key: &str) -> Option<String> {
        setting(&self.connection(), key).ok().flatten()
    }

    fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        Ok(set_setting(&self.connection(), key, value)?)
    }
}

impl ConnectionStore for Database {
    fn token(&self) -> Option<Token> {
        self.setting(TOKEN_KEY)
            .filter(|token| !token.is_empty())
            .map(Token::new)
    }

    fn save_token(&self, token: &Token) -> Result<(), StoreError> {
        self.set_setting(TOKEN_KEY, token.expose())
    }

    fn delete_token(&self) -> Result<(), StoreError> {
        let sql = "DELETE FROM settings WHERE key = ?1";
        self.connection().execute(sql, params![TOKEN_KEY])?;
        Ok(())
    }

    fn add_user_as_coach(&self, name: &str) -> Result<(), StoreError> {
        let mut connection = self.connection();
        let db = connection.transaction()?;
        if setting(&db, USER_ADDED_AS_COACH)?.as_deref() == Some("1") {
            return Ok(());
        }
        let known = "UPDATE staff SET is_coach = 1 WHERE name = ?1 AND is_demo = 0";
        if db.execute(known, params![name])? == 0 {
            let new = "INSERT INTO staff (name, is_coach, is_demo) VALUES (?1, 1, 0)";
            db.execute(new, params![name])?;
        }
        set_setting(&db, USER_ADDED_AS_COACH, "1")?;
        Ok(db.commit()?)
    }
}
