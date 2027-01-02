//! Hiding the names of students in everything that the window reads (spec 033). A connection of its
//! own has a view over each table that replaces the names, so a new query takes part by itself.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};

use domain::{NameReplacements, Replacer, Settings, ShownNames, StoreError, restore_names};
use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, OpenFlags};

use crate::ai::known_people;
use crate::database::{Database, all};

pub(crate) struct Hiding {
    /// Only for reading.
    shown: Mutex<Connection>,
    replacer: Arc<RwLock<Replacer>>,
    /// None while the names are shown.
    numbers: Mutex<Option<NameReplacements>>,
}

impl Hiding {
    pub(crate) fn new(path: &Path) -> Result<Self, StoreError> {
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let shown = Connection::open_with_flags(path, flags)?;
        let replacer = Arc::new(RwLock::new(Replacer::default()));
        let names = replacer.clone();
        let flags = FunctionFlags::SQLITE_UTF8;
        shown.create_scalar_function("hide_names", 1, flags, move |context| {
            let text: Option<String> = context.get(0)?;
            let names = names.read().unwrap_or_else(PoisonError::into_inner);
            Ok(text.map(|text| names.replace(&text)))
        })?;
        hide_in_tables(&shown)?;
        Ok(Self {
            shown: Mutex::new(shown),
            replacer,
            numbers: Mutex::new(None),
        })
    }

    fn numbers(&self) -> MutexGuard<'_, Option<NameReplacements>> {
        self.numbers.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn replace(&self, numbers: &NameReplacements) {
        let mut names = numbers.clone();
        // The Python app stores lists of names with "\\u00eb" for "ë".
        names.extend(numbers.iter().filter_map(|(name, number)| {
            let escaped = escaped(name);
            (escaped != *name).then(|| (escaped, number.clone()))
        }));
        let mut replacer = self
            .replacer
            .write()
            .unwrap_or_else(PoisonError::into_inner);
        *replacer = Replacer::new(&names);
    }
}

/// The views are temporary: they are only in this connection, and go before the tables.
fn hide_in_tables(db: &Connection) -> rusqlite::Result<()> {
    // The window shows nothing of the search index.
    let tables = "SELECT name FROM main.sqlite_master
                  WHERE type = 'table' AND name NOT LIKE 'sqlite%' AND name NOT LIKE 'index%'
                      AND name != 'settings'";
    for table in all(db, tables, |row| row.get::<_, String>(0))? {
        let columns = format!("SELECT name, type FROM pragma_table_info('{table}')");
        let columns = all(db, &columns, |row| {
            let (name, kind): (String, String) = (row.get(0)?, row.get(1)?);
            Ok(match name.as_str() {
                // Made from a name, and compared with what is made from the hidden one.
                "name_key" => "lower(hide_names(name_key)) AS name_key".into(),
                _ if kind == "TEXT" => format!("hide_names({name}) AS {name}"),
                _ => name,
            })
        })?;
        let columns = columns.join(", ");
        db.execute_batch(&format!(
            "CREATE TEMP VIEW {table} AS SELECT {columns} FROM main.{table}"
        ))?;
    }
    Ok(())
}

fn escaped(name: &str) -> String {
    let mut units = [0; 2];
    let mut escaped = String::new();
    for letter in name.chars() {
        if letter.is_ascii() {
            escaped.push(letter);
        } else {
            let units = letter.encode_utf16(&mut units);
            escaped.extend(units.iter().map(|unit| format!("\\u{unit:04x}")));
        }
    }
    escaped
}

impl Database {
    /// For reading what the window shows.
    pub(crate) fn shown_connection(&self) -> MutexGuard<'_, Connection> {
        let Some(hiding) = &self.hiding else {
            return self.connection();
        };
        let mut numbers = hiding.numbers();
        let Some(numbers) = numbers.as_mut() else {
            return self.connection();
        };
        // Someone new may be there since the last time.
        let count = numbers.len();
        if self.number_new_ones(numbers).is_ok() && numbers.len() > count {
            hiding.replace(numbers);
        }
        hiding.shown.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn number_new_ones(&self, numbers: &mut NameReplacements) -> rusqlite::Result<()> {
        let user = self.setting("portflow_user_name");
        known_people(&self.connection(), user)?.number_new_ones(numbers);
        Ok(())
    }
}

impl ShownNames for Database {
    fn are_hidden(&self) -> bool {
        let hiding = self.hiding.as_ref();
        hiding.is_some_and(|hiding| hiding.numbers().is_some())
    }

    fn hide(&self, on: bool) -> Result<(), StoreError> {
        let hiding = self.hiding.as_ref().ok_or("only for the window")?;
        let numbers = if on {
            let mut numbers = NameReplacements::new();
            self.number_new_ones(&mut numbers)?;
            hiding.replace(&numbers);
            Some(numbers)
        } else {
            None
        };
        *hiding.numbers() = numbers;
        Ok(())
    }

    fn shown(&self, text: &str) -> String {
        match &self.hiding {
            Some(hiding) if self.are_hidden() => {
                let replacer = hiding.replacer.read();
                replacer
                    .unwrap_or_else(PoisonError::into_inner)
                    .replace(text)
            }
            _ => text.into(),
        }
    }

    fn real(&self, text: &str) -> String {
        let numbers = self.hiding.as_ref().map(Hiding::numbers);
        match numbers.as_deref() {
            Some(Some(numbers)) => restore_names(text, numbers),
            _ => text.into(),
        }
    }
}
