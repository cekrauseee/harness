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
    Record(Record),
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
            record.insert(&db, "manual")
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

fn measured(n: f64) -> bool {
    (0.0..=MAX_MEASUREMENT as f64).contains(&n)
}

impl Record {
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
        let usage =
            self.input_tokens.is_some() || self.output_tokens.is_some() || self.cost_usd.is_some();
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
        if !created && source == "manual" {
            // A replay must match the original measurement, excluding its receipt timestamp.
            require(
                db::exists(
                    db,
                    "SELECT 1 FROM session_events WHERE session_id=? AND event_id=? AND source=?
                 AND tool IS ? AND outcome=? AND duration_ms IS ? AND input_tokens IS ?
                 AND output_tokens IS ? AND cost_usd IS ? AND model IS ? AND effort IS ?",
                    &values[..values.len() - 1],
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
struct Metric<T> {
    total: Option<T>,
    samples: usize,
}

impl<T: Copy + std::ops::Add<Output = T>> Metric<T> {
    fn add(&mut self, value: Option<T>) {
        if let Some(n) = value {
            self.total = Some(self.total.map_or(n, |v| v + n));
            self.samples += 1;
        }
    }
}

#[derive(Default)]
struct Stats {
    count: usize,
    failures: usize,
    linked: usize,
    interrupted: usize,
    unknown: usize,
    duration_ms: Metric<f64>,
    input_tokens: Metric<u128>,
    output_tokens: Metric<u128>,
    cost_usd: Metric<f64>,
}

impl Stats {
    fn add(&mut self, row: &Value, usage: &Value) {
        self.count += 1;
        self.failures += usize::from(row["outcome"] == "failure" || row["state"] == "failed");
        self.interrupted += usize::from(row["state"] == "interrupted");
        self.linked += usize::from(row["linked_session"].is_string());
        self.unknown += usize::from(row["outcome"] == "unknown");
        let tokens = |key: &str| {
            usage[key]
                .as_u64()
                .filter(|v| *v <= MAX_MEASUREMENT as u64)
                .map(u128::from)
        };
        self.duration_ms
            .add(row["duration_ms"].as_f64().filter(|v| measured(*v)));
        self.cost_usd
            .add(usage["cost_usd"].as_f64().filter(|v| measured(*v)));
        self.input_tokens.add(tokens("input_tokens"));
        self.output_tokens.add(tokens("output_tokens"));
    }

    fn report(&self, managed: bool) -> Result<Value> {
        let mut response = json!({
            "count": self.count, "failures": self.failures,
            "input_tokens": serde_json::to_value(&self.input_tokens)?,
            "output_tokens": serde_json::to_value(&self.output_tokens)?,
            "duration_ms": self.duration_ms, "cost_usd": self.cost_usd
        });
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
    let mut query = db.prepare(&format!("SELECT s.host,e.* {events} AND e.tool IS NULL"))?;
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
