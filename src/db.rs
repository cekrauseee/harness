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
    if !exists(
        &db,
        "SELECT 1 FROM sqlite_master WHERE type='table' AND name='pending_wakes'",
        [],
    )? {
        let tx = transaction(&db)?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS pending_wakes (
                recipient TEXT NOT NULL REFERENCES participants(id),
                message_id TEXT PRIMARY KEY REFERENCES messages(id)
            );
            CREATE INDEX IF NOT EXISTS pending_wakes_recipient ON pending_wakes(recipient);",
        )?;
        tx.commit()?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pending_wakes_upgrade_preserves_v1_messages_without_replaying_them() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let home = Home::new(Some(tmp.path().to_owned()), None, None)?;
        let old = Connection::open(tmp.path().join("state.sqlite"))?;
        old.execute_batch(include_str!("schema.sql"))?;
        old.execute_batch(
            "INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
             VALUES('r-test','test','task','waiting',1,2,'{}','{}','test');
             INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
             VALUES('r-test.task.worker','r-test','task','worker','{}','[]','.','waiting','test','test');
             INSERT INTO messages(id,run_id,sender,recipient,body,created)
             VALUES('m-old','r-test','operator','r-test.task.worker','old message',1);",
        )?;
        drop(old);

        let upgraded = connect(&home)?;
        assert!(!exists(&upgraded, "SELECT 1 FROM pending_wakes", [])?);
        assert!(exists(
            &upgraded,
            "SELECT 1 FROM messages WHERE id='m-old'",
            []
        )?);
        upgraded.execute_batch(
            "INSERT INTO messages(id,run_id,sender,recipient,body,created)
             VALUES('m-new','r-test','operator','r-test.task.worker','new message',2);
             INSERT INTO pending_wakes(recipient,message_id) VALUES('r-test.task.worker','m-new');",
        )?;
        drop(upgraded);

        let reopened = connect(&home)?;
        assert_eq!(
            reopened.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))?,
            1
        );
        assert_eq!(
            rows(&reopened, "SELECT * FROM pending_wakes", [])?,
            vec![json!({"recipient":"r-test.task.worker","message_id":"m-new"})],
        );
        Ok(())
    }
}
