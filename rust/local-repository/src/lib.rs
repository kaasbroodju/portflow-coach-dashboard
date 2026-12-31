//! The SQLite database: tables, upgrades of older versions and all queries.

mod connection;
mod database;
mod management;
mod overview;
mod students;
mod upgrade;

pub use database::Database;
