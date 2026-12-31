//! Scoped references to host-owned history, including delegation provenance.

use std::env;

use anyhow::Result;
use clap::Subcommand;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::{Actor, Home, db, fail, providers, require, string, telemetry};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS sessions (
 id TEXT PRIMARY KEY, environment TEXT NOT NULL, work TEXT,
 host TEXT NOT NULL, machine TEXT NOT NULL, native_id TEXT NOT NULL,
 created REAL NOT NULL, UNIQUE(host, machine, native_id)
);
CREATE INDEX IF NOT EXISTS sessions_scope ON sessions(environment, work, created);
CREATE TABLE IF NOT EXISTS session_attempts (
 attempt_id TEXT PRIMARY KEY REFERENCES attempts(id),
 session_id TEXT NOT NULL REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS session_attempts_session ON session_attempts(session_id);
CREATE TABLE IF NOT EXISTS session_parents (
 child TEXT PRIMARY KEY REFERENCES sessions(id), parent TEXT NOT NULL REFERENCES sessions(id)
);
CREATE INDEX IF NOT EXISTS session_children ON session_parents(parent);
CREATE TABLE IF NOT EXISTS session_events (
 session_id TEXT NOT NULL REFERENCES sessions(id), event_id TEXT NOT NULL, created REAL NOT NULL,
 source TEXT NOT NULL, tool TEXT, outcome TEXT NOT NULL, duration_ms REAL,
 input_tokens INTEGER, output_tokens INTEGER, cost_usd REAL, model TEXT, effort TEXT,
 PRIMARY KEY (session_id, event_id)
);
CREATE TABLE IF NOT EXISTS session_turn_usage (
 session_id TEXT NOT NULL, event_id TEXT NOT NULL,
 cached_input_tokens INTEGER, cache_read_input_tokens INTEGER,
 cache_creation_input_tokens INTEGER, reasoning_output_tokens INTEGER,
 duplicated_input_tokens INTEGER,
 PRIMARY KEY (session_id, event_id),
 FOREIGN KEY (session_id, event_id) REFERENCES session_events(session_id, event_id)
);
";

#[derive(Subcommand)]
pub enum Command {
    /// Associate a host's session with this scope.
    Link {
        /// Runtime identifier, e.g. claude or codex.
        #[arg(long)]
        host: String,
        #[arg(long)]
        machine: Option<String>,
        #[arg(long)]
        native_id: String,
        /// Session reference of the direct delegating owner.
        #[arg(long)]
        parent: Option<String>,
    },
    /// List recent native session references.
    List {
        #[arg(long, default_value_t = 20, allow_negative_numbers = true)]
        limit: i64,
        #[arg(long, default_value_t = 0, allow_negative_numbers = true)]
        offset: i64,
    },
    /// Inspect a reference, its owner, children and managed attempts.
    Show { id: String },
}

fn machine_alias() -> String {
    env::var("HARNESS_MACHINE").unwrap_or_else(|_| "local".into())
}

pub fn lookup(db: &Connection, id: &str, env: &str, work: Option<&str>) -> Result<Value> {
    db::find(
        db,
        "SELECT * FROM sessions WHERE id=?1 AND environment=?2 AND (?3 IS NULL OR work=?3)",
        params![id, env, work],
    )?
    .ok_or_else(|| fail("not_found", "Session not found in the selected scope."))
}

struct Native<'a> {
    host: &'a str,
    machine: &'a str,
    id: &'a str,
}

impl Native<'_> {
    fn valid(&self) -> bool {
        [self.host, self.machine, self.id]
            .into_iter()
            .all(telemetry::is_identifier)
    }

    fn find(&self, db: &Connection) -> Result<Option<Value>> {
        db::find(
            db,
            "SELECT * FROM sessions WHERE host=? AND machine=? AND native_id=?",
            params![self.host, self.machine, self.id],
        )
    }

    fn link(&self, db: &Connection, env: &str, work: Option<&str>) -> Result<(Value, bool)> {
        require(
            self.valid(),
            "invalid_session",
            "Use a host, machine alias and native ID of up to 256 identifier characters each.",
        )?;
        if let Some(row) = self.find(db)? {
            require(
                row["environment"] == env && row["work"].as_str() == work,
                "conflict",
                "This session belongs to another scope.",
            )?;
            return Ok((row, false));
        }
        let id = db::id("s-");
        db.execute(
            "INSERT INTO sessions(id,environment,work,host,machine,native_id,created) VALUES(?,?,?,?,?,?,?)",
            params![id, env, work, self.host, self.machine, self.id, db::now()],
        )?;
        Ok((lookup(db, &id, env, work)?, true))
    }

    fn attach(&self, db: &Connection, attempt: &str) -> Result<Option<Value>> {
        if let Some(row) = db::find(
            db,
            "SELECT s.* FROM sessions s JOIN session_attempts l ON l.session_id=s.id WHERE l.attempt_id=?",
            [attempt],
        )? {
            let same = row["host"] == self.host
                && row["machine"] == self.machine
                && row["native_id"] == self.id;
            return Ok(same.then_some(row));
        }
        let Some((env, work)) = db.query_row(
            "SELECT r.environment,r.work FROM attempts a JOIN runs r ON a.run_id=r.id WHERE a.id=?",
            [attempt], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?)),
        ).optional()? else { return Ok(None) };
        let (row, _) = self.link(db, &env, work.as_deref())?;
        let id = string(&row, "id");
        db.execute(
            "INSERT INTO session_attempts(attempt_id,session_id) VALUES(?,?)",
            [attempt, id],
        )?;
        // Only the most recent owner turn that yielded before this launch is eligible.
        let owner: Option<String> = db.query_row(
            "SELECT l.session_id FROM attempts child JOIN participants p ON p.id=child.participant_id
             JOIN attempts a ON a.participant_id=p.parent_id
             LEFT JOIN session_attempts l ON l.attempt_id=a.id
             WHERE child.id=? AND a.ended<=child.created ORDER BY a.created DESC LIMIT 1",
            [attempt], |row| row.get(0),
        ).optional()?.flatten();
        if let Some(owner) = owner {
            relate(db, id, &owner, &env, work.as_deref())?;
        }
        Ok(Some(row))
    }
}

fn parent_of(db: &Connection, child: &str) -> Result<Option<String>> {
    Ok(db
        .query_row(
            "SELECT parent FROM session_parents WHERE child=?",
            [child],
            |r| r.get(0),
        )
        .optional()?)
}

fn relate(db: &Connection, child: &str, parent: &str, env: &str, work: Option<&str>) -> Result<()> {
    let owner = lookup(db, parent, env, work)?;
    require(
        owner["work"].as_str() == work,
        "not_found",
        "Choose a parent in the same work scope.",
    )?;
    if let Some(prior) = parent_of(db, child)? {
        return require(
            prior == parent,
            "conflict",
            "This session already has an owner.",
        );
    }
    let cycle = db::exists(
        db,
        "WITH RECURSIVE ancestors(id) AS (
            SELECT ? UNION SELECT p.parent FROM session_parents p JOIN ancestors a ON a.id=p.child
         ) SELECT 1 FROM ancestors WHERE id=?",
        [parent, child],
    )?;
    require(
        !cycle,
        "invalid_parent",
        "A session cannot own itself or an ancestor.",
    )?;
    db.execute(
        "INSERT INTO session_parents(child,parent) VALUES(?,?)",
        [child, parent],
    )?;
    Ok(())
}

pub fn execute(home: &Home, command: Command) -> Result<Value> {
    let env = home.environment()?;
    let work = home.work(env)?;
    let db = db::connect(home)?;
    match command {
        Command::Link {
            host,
            machine,
            native_id,
            parent,
        } => {
            let machine = machine.unwrap_or_else(machine_alias);
            let native = Native {
                host: &host,
                machine: &machine,
                id: &native_id,
            };
            let tx = db::transaction(&db)?;
            let (row, created) = native.link(&tx, env, work)?;
            if let Some(parent) = parent {
                relate(&tx, string(&row, "id"), &parent, env, work)?;
            }
            tx.commit()?;
            Ok(json!({"session": row, "created": created}))
        }
        Command::Show { id } => {
            let row = lookup(&db, &id, env, work)?;
            let attempts = db::rows(
                &db,
                "SELECT a.id,a.run_id,a.participant_id,a.state FROM attempts a
                 JOIN session_attempts s ON s.attempt_id=a.id WHERE s.session_id=?
                 ORDER BY a.created DESC LIMIT 100",
                [&id],
            )?;
            let parent = parent_of(&db, &id)?;
            let mut children = db
                .prepare(
                    "SELECT child FROM session_parents WHERE parent=? ORDER BY child LIMIT 101",
                )?
                .query_map([&id], |r| r.get(0))?
                .collect::<rusqlite::Result<Vec<String>>>()?;
            let truncated = children.len() > 100;
            children.truncate(100);
            Ok(
                json!({"session":row, "attempts":attempts, "parent":parent, "children":children, "children_truncated": truncated}),
            )
        }
        Command::List { limit, offset } => {
            require(
                (1..=100).contains(&limit) && offset >= 0,
                "invalid_page",
                "Invalid session page.",
            )?;
            let mut items = db::rows(
                &db,
                "SELECT * FROM sessions WHERE environment=?1 AND (?2 IS NULL OR work=?2)
                 ORDER BY created DESC,id LIMIT ?3 OFFSET ?4",
                params![env, work, limit + 1, offset],
            )?;
            let next = (items.len() > limit as usize).then(|| offset + limit);
            items.truncate(limit as usize);
            Ok(json!({"items":items, "next_offset":next}))
        }
    }
}

/// Attach provider metadata without rolling back the supervisor's attempt state.
pub fn attach_attempt(
    db: &Connection,
    attempt_id: &str,
    provider: &str,
    native_id: &str,
) -> Result<()> {
    let machine = machine_alias();
    let native = Native {
        host: provider,
        machine: &machine,
        id: native_id,
    };
    if native.valid() {
        db.execute_batch("SAVEPOINT observation")?;
        if native.attach(db, attempt_id).is_err() {
            db.execute_batch("ROLLBACK TO observation")?;
        }
        db.execute_batch("RELEASE observation")?;
    }
    Ok(())
}

/// Observe only an explicit scope, a running participant or an exact existing reference.
pub fn observe_hook(
    home: &Home,
    actor: Option<&Actor>,
    host: Option<&str>,
    payload: &Value,
) -> Result<Option<String>> {
    let configured = env::var("HARNESS_HOST").ok();
    let (Some(host), Some(id)) = (
        host.or(configured.as_deref()),
        payload["session_id"].as_str(),
    ) else {
        return Ok(None);
    };
    let machine = machine_alias();
    let native = Native {
        host,
        machine: &machine,
        id,
    };
    if !native.valid() || !home.root.join("state.sqlite").exists() {
        return Ok(None);
    }
    let db = db::connect(home)?;
    let start = payload["hook_event_name"] == "SessionStart";
    let row = if let Some(actor) = actor {
        let profile = db::field(&actor.participant, "profile_json")?;
        if !providers::persistent(&actor.run)?
            || profile["provider"] != host
            || !payload["agent_id"].is_null()
            || !payload["parent_session_id"].is_null()
        {
            return Ok(None);
        }
        let Ok(attempt) = env::var("HARNESS_ATTEMPT") else {
            return Ok(None);
        };
        let tx = db::transaction(&db)?;
        let running = db::exists(
            &tx,
            "SELECT 1 FROM attempts WHERE id=? AND participant_id=? AND state='running'",
            params![attempt, actor.id],
        )?;
        if !running {
            return Ok(None);
        }
        let row = native.attach(&tx, &attempt)?;
        tx.commit()?;
        row
    } else if let Some(row) = native.find(&db)? {
        let env = string(&row, "environment");
        let work = row["work"].as_str();
        if home.environment.as_deref().is_some_and(|e| e != env)
            || (home.work.is_some() && home.work.as_deref() != work)
        {
            return Ok(None);
        }
        let scope = home.scoped(env, work);
        scope.work(scope.environment()?)?;
        Some(row)
    } else if home.environment.is_some() {
        let env = home.environment()?;
        let work = home.work(env)?;
        let tx = db::transaction(&db)?;
        let (row, _) = native.link(&tx, env, work)?;
        tx.commit()?;
        Some(row)
    } else {
        return Ok(start.then(|| format!(
            "Native session available. With the selected environment, use session link --host {host} --native-id {id} to reference it."
        )));
    };
    if let Some(row) = row {
        let key = string(&row, "id");
        if start && actor.is_none() {
            let env = string(&row, "environment");
            return Ok(Some(format!("Harness session {key} in environment {env}.")));
        }
        if !start {
            telemetry::observe_tool(&db, key, payload)?;
        }
    }
    Ok(None)
}
