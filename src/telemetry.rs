//! Local observations and coverage. Keep tool calls, native turns and managed attempts separate.

use std::collections::BTreeMap;

use anyhow::Result;
use clap::{Args, Subcommand};
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{Home, db, require, sessions};

#[derive(Subcommand)]
pub enum Command {
    /// Add one measured native turn or tool call.
    Record(Box<Record>),
    /// Inspect totals and measurement coverage in the selected scope.
    Summary {
        #[arg(long)]
        session: Option<String>,
    },
}

#[derive(Args, Default)]
pub struct Record {
    session: String,
    /// Stable event ID within this session for safe replays.
    #[arg(long)]
    event_id: Option<String>,
    /// Tool name only. Omit for a turn measurement.
    #[arg(long)]
    tool: Option<String>,
    #[arg(long, default_value = "unknown", value_parser = ["success", "failure", "unknown"])]
    outcome: String,
    #[arg(long, allow_negative_numbers = true)]
    duration_ms: Option<f64>,
    #[arg(long, allow_negative_numbers = true)]
    input_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    output_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    cached_input_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    cache_read_input_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    cache_creation_input_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    reasoning_output_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    duplicated_input_tokens: Option<i64>,
    #[arg(long, allow_negative_numbers = true)]
    cost_usd: Option<f64>,
    /// Observed native model for this turn.
    #[arg(long)]
    model: Option<String>,
    /// Observed reasoning effort for this turn.
    #[arg(long)]
    effort: Option<String>,
}

pub fn execute(home: &Home, command: Command) -> Result<Value> {
    let env = home.environment()?;
    let work = home.work(env)?;
    let db = db::connect(home)?;
    match command {
        Command::Record(record) => {
            sessions::lookup(&db, &record.session, env, work)?;
            record.validate()?;
            let tx = db::transaction(&db)?;
            let result = record.insert(&tx, "manual")?;
            tx.commit()?;
            Ok(result)
        }
        Command::Summary { session } => {
            let tx = db.unchecked_transaction()?;
            if let Some(id) = &session {
                sessions::lookup(&tx, id, env, work)?;
            }
            let result = summary(&tx, env, work, session.as_deref())?;
            tx.commit()?;
            Ok(result)
        }
    }
}

pub fn is_identifier(s: &str) -> bool {
    (1..=256).contains(&s.len())
        && (s.as_bytes()[0].is_ascii_alphanumeric() || s.starts_with('_'))
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:+-".contains(&b))
}

fn model_identifier(s: &str) -> bool {
    (1..=128).contains(&s.len())
        && s.as_bytes()[0].is_ascii_alphanumeric()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/-".contains(&b))
}

const MAX_MEASUREMENT: i64 = (1 << 53) - 1;

pub(crate) fn measured(n: f64) -> bool {
    (0.0..=MAX_MEASUREMENT as f64).contains(&n)
}

const TOKEN_FIELDS: [&str; 7] = [
    "input_tokens",
    "output_tokens",
    "cached_input_tokens",
    "cache_read_input_tokens",
    "cache_creation_input_tokens",
    "reasoning_output_tokens",
    "duplicated_input_tokens",
];

fn token_count(value: &Value) -> Option<u64> {
    value.as_u64().filter(|v| *v <= MAX_MEASUREMENT as u64)
}

/// Only measured usage. Preserve each provider's counters independently.
pub fn usage_fields(usage: &Value) -> Value {
    let mut result = json!({});
    for key in TOKEN_FIELDS {
        if let Some(n) = token_count(&usage[key]) {
            result[key] = json!(n);
        }
    }
    if usage["cost_usd"].as_f64().is_some_and(measured) {
        result["cost_usd"] = usage["cost_usd"].clone();
    }
    result
}

const TURNS: &str = "SELECT s.host,e.model,e.effort,e.duration_ms,e.outcome,
    e.input_tokens,e.output_tokens,e.cost_usd,u.cached_input_tokens,u.cache_read_input_tokens,
    u.cache_creation_input_tokens,u.reasoning_output_tokens,u.duplicated_input_tokens
    FROM session_events e JOIN sessions s ON e.session_id=s.id
    LEFT JOIN session_turn_usage u USING(session_id,event_id) WHERE e.tool IS NULL";

/// Callers must check session scope before reading a turn.
pub fn turn(db: &Connection, session: &str, event: &str) -> Result<Value> {
    db::find(
        db,
        &format!("{TURNS} AND e.session_id=? AND e.event_id=?"),
        [session, event],
    )?
    .ok_or_else(|| crate::fail("not_found", "Native turn not found."))
}

impl Record {
    fn counters(&self) -> [Option<i64>; 5] {
        [
            self.cached_input_tokens,
            self.cache_read_input_tokens,
            self.cache_creation_input_tokens,
            self.reasoning_output_tokens,
            self.duplicated_input_tokens,
        ]
    }

    fn validate(&self) -> Result<()> {
        require(
            self.event_id.as_deref().is_none_or(is_identifier)
                && self.tool.as_deref().is_none_or(is_identifier),
            "invalid_event",
            "Use only a tool name and event identifier. Omit arguments and output.",
        )?;
        require(
            self.duration_ms.is_none_or(measured)
                && self.cost_usd.is_none_or(measured)
                && [self.input_tokens, self.output_tokens]
                    .into_iter()
                    .chain(self.counters())
                    .flatten()
                    .all(|n| (0..=MAX_MEASUREMENT).contains(&n)),
            "invalid_event",
            "Measurements must be finite, nonnegative and within the supported numeric range.",
        )?;
        require(
            self.model.as_deref().is_none_or(model_identifier)
                && self.effort.as_deref().is_none_or(model_identifier),
            "invalid_event",
            "Record model and effort identifiers only.",
        )?;
        let usage = self.input_tokens.is_some()
            || self.output_tokens.is_some()
            || self.cost_usd.is_some()
            || self.counters().iter().any(Option::is_some);
        if self.tool.is_some() {
            require(
                !usage && self.model.is_none() && self.effort.is_none(),
                "invalid_event",
                "Record usage per turn, separately from tool calls.",
            )
        } else {
            require(
                usage || self.duration_ms.is_some() || self.outcome != "unknown",
                "invalid_event",
                "Provide a tool or a turn measurement.",
            )
        }
    }

    fn insert(&self, db: &Connection, source: &str) -> Result<Value> {
        let id = self
            .event_id
            .clone()
            .unwrap_or_else(|| uuid::Uuid::new_v4().simple().to_string());
        let values = params![
            self.session,
            id,
            source,
            self.tool,
            self.outcome,
            self.duration_ms,
            self.input_tokens,
            self.output_tokens,
            self.cost_usd,
            self.model,
            self.effort,
            db::now()
        ];
        let created = db.execute(
            "INSERT INTO session_events(session_id,event_id,source,tool,outcome,duration_ms,
             input_tokens,output_tokens,cost_usd,model,effort,created) VALUES(?,?,?,?,?,?,?,?,?,?,?,?)
             ON CONFLICT(session_id,event_id) DO NOTHING",
            values,
        )? > 0;
        let counters = params![
            self.session,
            id,
            self.cached_input_tokens,
            self.cache_read_input_tokens,
            self.cache_creation_input_tokens,
            self.reasoning_output_tokens,
            self.duplicated_input_tokens
        ];
        if created && self.counters().iter().any(Option::is_some) {
            db.execute(
                "INSERT INTO session_turn_usage(session_id,event_id,cached_input_tokens,
                 cache_read_input_tokens,cache_creation_input_tokens,reasoning_output_tokens,
                 duplicated_input_tokens) VALUES(?,?,?,?,?,?,?)",
                counters,
            )?;
        } else if !created && source == "manual" {
            // A replay must match the original measurement, excluding its receipt timestamp.
            require(
                db::exists(
                    db,
                    "SELECT 1 FROM session_events WHERE session_id=? AND event_id=? AND source=?
                 AND tool IS ? AND outcome=? AND duration_ms IS ? AND input_tokens IS ?
                 AND output_tokens IS ? AND cost_usd IS ? AND model IS ? AND effort IS ?",
                    &values[..values.len() - 1],
                )? && db::exists(
                    db,
                    "SELECT 1 FROM session_events LEFT JOIN session_turn_usage USING(session_id,event_id)
                     WHERE session_id=? AND event_id=? AND cached_input_tokens IS ?
                     AND cache_read_input_tokens IS ? AND cache_creation_input_tokens IS ?
                     AND reasoning_output_tokens IS ? AND duplicated_input_tokens IS ?",
                    counters,
                )?,
                "conflict",
                "This event ID identifies another observation.",
            )?;
        } else if !created && self.outcome == "failure" {
            // A specific failure can arrive after a generic completion for the same call.
            db.execute(
                "UPDATE session_events SET outcome='failure',duration_ms=COALESCE(duration_ms,?)
                 WHERE session_id=? AND event_id=? AND source='hook' AND tool=?",
                params![self.duration_ms, self.session, id, self.tool],
            )?;
        }
        Ok(json!({"session":self.session,"event_id":id,"created":created}))
    }
}

pub fn observe_tool(db: &Connection, session: &str, payload: &Value) -> Result<()> {
    let (Some(tool), Some(id)) = (
        payload["tool_name"].as_str(),
        payload["tool_use_id"].as_str(),
    ) else {
        return Ok(());
    };
    if !is_identifier(tool) || !is_identifier(id) {
        return Ok(());
    }
    let response = &payload["tool_response"];
    let failure = response
        .get("isError")
        .or_else(|| response.get("is_error"))
        .and_then(Value::as_bool);
    let outcome = match failure {
        _ if payload["hook_event_name"] == "PostToolUseFailure" => "failure",
        Some(true) => "failure",
        Some(false) => "success",
        None => "unknown",
    };
    Record {
        session: session.into(),
        event_id: Some(id.into()),
        tool: Some(tool.into()),
        outcome: outcome.into(),
        duration_ms: payload["duration_ms"].as_f64().filter(|v| measured(*v)),
        ..Record::default()
    }
    .insert(db, "hook")?;
    Ok(())
}

#[derive(Default, Serialize)]
pub(crate) struct Metric<T> {
    pub(crate) total: Option<T>,
    pub(crate) samples: usize,
}

impl<T: Copy + std::ops::Add<Output = T>> Metric<T> {
    pub(crate) fn add(&mut self, value: Option<T>) {
        if let Some(n) = value {
            self.total = Some(self.total.map_or(n, |v| v + n));
            self.samples += 1;
        }
    }
}

#[derive(Default)]
pub(crate) struct Stats {
    count: usize,
    failures: usize,
    linked: usize,
    interrupted: usize,
    unknown: usize,
    duration_ms: Metric<f64>,
    tokens: [Metric<u128>; TOKEN_FIELDS.len()],
    cost_usd: Metric<f64>,
}

impl Stats {
    pub(crate) fn add(&mut self, row: &Value, usage: &Value) {
        self.count += 1;
        self.failures += usize::from(row["outcome"] == "failure" || row["state"] == "failed");
        self.interrupted += usize::from(row["state"] == "interrupted");
        self.linked += usize::from(row["linked_session"].is_string());
        self.unknown += usize::from(row["outcome"] == "unknown");
        self.duration_ms
            .add(row["duration_ms"].as_f64().filter(|v| measured(*v)));
        self.cost_usd
            .add(usage["cost_usd"].as_f64().filter(|v| measured(*v)));
        for (key, metric) in TOKEN_FIELDS.into_iter().zip(&mut self.tokens) {
            metric.add(token_count(&usage[key]).map(u128::from));
        }
    }

    pub(crate) fn report_usage(&self) -> Result<Value> {
        let mut response = json!({"count":self.count, "cost_usd":self.cost_usd});
        for (key, metric) in TOKEN_FIELDS.into_iter().zip(&self.tokens) {
            response[key] = serde_json::to_value(metric)?;
        }
        Ok(response)
    }

    pub(crate) fn report(&self, managed: bool) -> Result<Value> {
        let mut response = self.report_usage()?;
        response["failures"] = json!(self.failures);
        response["duration_ms"] = json!(self.duration_ms);
        if managed {
            response["linked"] = json!(self.linked);
            response["interrupted"] = json!(self.interrupted);
        } else {
            response["unknown_outcomes"] = json!(self.unknown);
        }
        Ok(response)
    }
}

type Choice = [Option<String>; 3];

#[derive(Default)]
struct Population {
    all: Stats,
    by_choice: BTreeMap<Choice, Stats>,
}

impl Population {
    fn add(&mut self, choice: Choice, row: &Value, usage: &Value) {
        self.all.add(row, usage);
        self.by_choice.entry(choice).or_default().add(row, usage);
    }

    fn ranked(&self, managed: bool) -> Result<Vec<Value>> {
        let mut items: Vec<_> = self.by_choice.iter().collect();
        items.sort_by_key(|(_, stats)| std::cmp::Reverse(stats.count));
        items
            .into_iter()
            .take(100)
            .map(|([host, model, effort], stats)| {
                let mut row = stats.report(managed)?;
                row[if managed { "provider" } else { "host" }] = json!(host);
                row["model"] = json!(model);
                row["effort"] = json!(effort);
                Ok(row)
            })
            .collect()
    }
}

fn summary(db: &Connection, env: &str, work: Option<&str>, session: Option<&str>) -> Result<Value> {
    let args = params![env, work, session];
    let scope = "s.environment=?1 AND (?2 IS NULL OR s.work=?2) AND (?3 IS NULL OR s.id=?3)";
    let count: u64 = db.query_row(
        &format!("SELECT COUNT(*) FROM sessions s WHERE {scope}"),
        args,
        |r| r.get(0),
    )?;
    let mut attempts = Population::default();
    let mut query = db.prepare(
        "SELECT a.state,(a.ended-a.started)*1000 AS duration_ms,a.usage_json,
         l.session_id AS linked_session,p.profile_json FROM attempts a
         JOIN participants p ON p.id=a.participant_id JOIN runs r ON r.id=a.run_id
         LEFT JOIN session_attempts l ON l.attempt_id=a.id
         WHERE r.environment=?1 AND (?2 IS NULL OR r.work=?2) AND (?3 IS NULL OR l.session_id=?3)",
    )?;
    for row in query.query_map(args, db::row)? {
        let row = row?;
        let profile = db::field(&row, "profile_json")?;
        let usage = db::field(&row, "usage_json").unwrap_or_default();
        let choice =
            ["provider", "model", "effort"].map(|key| profile[key].as_str().map(str::to_owned));
        attempts.add(choice, &row, &usage);
    }
    let events =
        format!("FROM session_events e JOIN sessions s ON e.session_id=s.id WHERE {scope}");
    let mut turns = Population::default();
    let mut query = db.prepare(&format!("{TURNS} AND {scope}"))?;
    for row in query.query_map(args, db::row)? {
        let row = row?;
        let choice = ["host", "model", "effort"].map(|key| row[key].as_str().map(str::to_owned));
        turns.add(choice, &row, &row);
    }
    let mut tools = db::rows(
        db,
        &format!(
            "SELECT e.tool,COUNT(*) AS calls,SUM(e.outcome='failure') AS failures,
         SUM(e.outcome='unknown') AS unknown_outcomes, COUNT(e.duration_ms) AS timed_calls,
         SUM(e.duration_ms) AS total_ms,MAX(e.duration_ms) AS max_ms {events}
         AND e.tool IS NOT NULL GROUP BY e.tool ORDER BY total_ms DESC,calls DESC,e.tool LIMIT 101"
        ),
        args,
    )?;
    let truncated = tools.len() > 100;
    tools.truncate(100);
    Ok(json!({
        "sessions": count, "attempts": attempts.all.report(true)?,
        "selections": attempts.ranked(true)?, "selections_truncated": attempts.by_choice.len() > 100,
        "turns": turns.all.report(false)?, "turn_selections": turns.ranked(false)?,
        "turn_selections_truncated": turns.by_choice.len() > 100,
        "tools": tools, "tools_truncated": truncated,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_only_includes_supported_measurements() {
        assert_eq!(usage_fields(&Value::Null), json!({}));
        assert_eq!(
            usage_fields(&json!({
                "cached_input_tokens":0, "cost_usd":0.01, "input_tokens":-2,
                "output_tokens":2.5, "reasoning_output_tokens":9007199254740992_u64,
                "duplicated_input_tokens":4,"cache_read_input_tokens":"5", "notes":"private"
            })),
            json!({"cached_input_tokens":0,"cost_usd":0.01,"duplicated_input_tokens":4})
        );
    }

    #[test]
    fn native_turn_lookup_excludes_tools_and_keeps_nulls() -> Result<()> {
        let db = Connection::open_in_memory()?;
        db.execute_batch(sessions::SCHEMA)?;
        db.execute_batch("INSERT INTO sessions VALUES('s','app',NULL,'codex','local','thread',0)")?;
        let mut record = Record {
            session: "s".into(),
            event_id: Some("a".into()),
            outcome: "success".into(),
            cached_input_tokens: Some(0),
            ..Record::default()
        };
        record.insert(&db, "manual")?;
        assert_eq!(
            turn(&db, "s", "a")?,
            json!({
                "host":"codex","model":null,"effort":null,"duration_ms":null,"outcome":"success",
                "cost_usd":null,"input_tokens":null,"output_tokens":null,"cached_input_tokens":0,
                "cache_read_input_tokens":null,"cache_creation_input_tokens":null,
                "reasoning_output_tokens":null,"duplicated_input_tokens":null
            })
        );
        record.event_id = Some("b".into());
        record.cached_input_tokens = None;
        record.tool = Some("read".into());
        record.insert(&db, "manual")?;
        assert!(turn(&db, "s", "b").is_err());
        assert!(turn(&db, "other", "a").is_err());
        Ok(())
    }
}
