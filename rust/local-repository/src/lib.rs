//! The SQLite database: tables, upgrades of older versions and all queries.

mod ai;
mod asking;
mod assessment;
mod connection;
mod database;
mod evidence;
mod feedback;
mod files;
mod hidden_names;
mod management;
mod merge;
mod overview;
mod own_columns;
mod requests;
mod search_index;
mod searching;
mod staff;
mod student_details;
mod students;
mod themes;
mod upgrade;

pub use database::Database;
pub use files::FileFolder;
pub use searching::SearchDatabase;
