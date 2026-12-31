//! The SQLite database: tables, upgrades of older versions and all queries.

mod assessment;
mod connection;
mod database;
mod evidence;
mod files;
mod management;
mod overview;
mod own_columns;
mod requests;
mod staff;
mod student_details;
mod students;
mod upgrade;

pub use database::Database;
pub use files::FileFolder;
