use rusqlite::{Connection, Result};

const INIT_SQL: &str = include_str!("migrations/001_init.sql");

/// Ініціалізація локальної бази SQLite у режимі WAL.
pub fn open_local_db(path: &str) -> Result<Connection> {
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA journal_mode = WAL; PRAGMA foreign_keys = ON;")?;
    conn.execute_batch(INIT_SQL)?;
    Ok(conn)
}
