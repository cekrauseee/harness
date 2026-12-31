//! SQLite owns operational state, delivery receipts and references.
use crate::{Home, fail, require, sessions};
use anyhow::Result;
use rusqlite::{
    Connection, OptionalExtension, Params, Transaction, TransactionBehavior, types::ValueRef,
};
use serde_json::{Value, json};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
pub fn now() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
}
pub fn id(prefix: &str) -> String {
    format!(
        "{}{}",
        prefix,
        &uuid::Uuid::new_v4().simple().to_string()[..16]
    )
}
pub fn connect(home: &Home) -> Result<Connection> {
    home.ensure()?;
    let db = Connection::open(home.root.join("state.sqlite"))?;
    db.busy_timeout(Duration::from_secs(15))?;
    db.execute_batch("PRAGMA foreign_keys=ON;")?;
    let version: i64 = db.query_row("PRAGMA user_version", [], |r| r.get(0))?;
    require(
        (0..=1).contains(&version),
        "unsupported_version",
        "Unsupported operational database version.",
    )?;
    if version == 0 {
        db.execute_batch("PRAGMA journal_mode=WAL;")?;
        db.execute_batch(include_str!("schema.sql"))?;
    }
    if !exists(
        &db,
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name='session_turn_usage'",
        [],
    )? {
        db.execute_batch(sessions::SCHEMA)?;
    }
    Ok(db)
}
pub fn transaction(db: &Connection) -> Result<Transaction<'_>> {
    Ok(Transaction::new_unchecked(
        db,
        TransactionBehavior::Immediate,
    )?)
}
pub fn row(r: &rusqlite::Row<'_>) -> rusqlite::Result<Value> {
    let mut obj = serde_json::Map::new();
    for (i, name) in r.as_ref().column_names().iter().enumerate() {
        let value = match r.get_ref(i)? {
            ValueRef::Null => Value::Null,
            ValueRef::Integer(n) => json!(n),
            ValueRef::Real(n) => json!(n),
            ValueRef::Text(_) => Value::String(r.get::<_, String>(i)?),
            ValueRef::Blob(_) => {
                return Err(rusqlite::Error::InvalidColumnType(
                    i,
                    name.to_string(),
                    rusqlite::types::Type::Blob,
                ));
            }
        };
        obj.insert(name.to_string(), value);
    }
    Ok(Value::Object(obj))
}
pub fn rows(db: &Connection, sql: &str, params: impl Params) -> Result<Vec<Value>> {
    Ok(db
        .prepare(sql)?
        .query_map(params, row)?
        .collect::<rusqlite::Result<Vec<_>>>()?)
}
pub fn find(db: &Connection, sql: &str, params: impl Params) -> Result<Option<Value>> {
    Ok(db.query_row(sql, params, row).optional()?)
}
pub fn exists(db: &Connection, sql: &str, params: impl Params) -> Result<bool> {
    Ok(db.prepare(sql)?.exists(params)?)
}
pub fn run(db: &Connection, id: &str) -> Result<Value> {
    find(db, "SELECT * FROM runs WHERE id=?", [id])?
        .ok_or_else(|| fail("not_found", "Execution not found."))
}
pub fn participant(db: &Connection, run: &str, id: &str) -> Result<Value> {
    find(
        db,
        "SELECT * FROM participants WHERE run_id=? AND id=?",
        [run, id],
    )?
    .ok_or_else(|| fail("not_found", "Participant not found."))
}
pub fn field(row: &Value, key: &str) -> Result<Value> {
    Ok(serde_json::from_str(row[key].as_str().ok_or_else(
        || fail("invalid_state", format!("Missing {key}.")),
    )?)?)
}
