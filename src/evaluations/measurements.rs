//! Freeze exact observations with a judgment. Never charge an entire session to a trial.
use std::collections::HashSet;

use anyhow::Result;
use clap::{Args, ValueEnum};
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Home, db, fail, require, sessions, string, telemetry};

#[derive(Args, Default)]
pub(super) struct Sources {
    /// Terminal managed execution, including its owners and all retries. Repeatable.
    #[arg(long)]
    run: Vec<String>,
    /// Exact native execution turn, SESSION_ID/EVENT_ID. Repeatable.
    #[arg(long)]
    turn: Vec<String>,
    /// Native owner turn already included in the execution total by this option.
    #[arg(long)]
    coordination_turn: Vec<String>,
    /// Native judging turn, charged separately.
    #[arg(long)]
    evaluation_turn: Vec<String>,
    /// A separate managed evaluator and its entire graph.
    #[arg(long)]
    evaluation_run: Vec<String>,
    /// Shape actually used, including any work outside the managed run.
    #[arg(long, value_enum)]
    strategy: Option<Strategy>,
    /// Measured time from task start to delivery, excluding evaluation.
    #[arg(long, allow_negative_numbers = true)]
    elapsed_ms: Option<f64>,
    /// Native retry count, in addition to managed retry decisions.
    #[arg(long)]
    retries: Option<u32>,
    /// Native corrections, in addition to managed revisions.
    #[arg(long)]
    corrections: Option<u32>,
    /// Some work was outside measurement coverage.
    #[arg(long)]
    partial: bool,
}

#[derive(Clone, Copy, ValueEnum, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub(super) enum Strategy {
    Direct,
    Delegated,
    Graph,
}

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub(super) enum Role {
    Execution,
    Coordination,
    Evaluation,
}

#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(super) enum Origin {
    Managed {
        run: String,
        attempt: String,
        participant: String,
        parent: Option<String>,
        session: Option<String>,
    },
    Native {
        session: String,
        event: String,
    },
}

#[derive(Serialize, Deserialize)]
pub(super) struct Sample {
    pub origin: Origin,
    pub role: Role,
    pub host: String,
    pub model: Option<String>,
    pub effort: Option<String>,
    pub outcome: String,
    pub duration_ms: Option<f64>,
    pub usage: Value,
}

#[derive(Default, Serialize, Deserialize)]
pub(super) struct Snapshot {
    pub strategy: Option<Strategy>,
    pub elapsed_ms: Option<f64>,
    pub retries: Option<u64>,
    pub corrections: Option<u64>,
    pub partial: bool,
    pub observations: Vec<Sample>,
}

#[derive(Default)]
pub(super) struct References<'a> {
    runs: HashSet<&'a str>,
    managed_sessions: HashSet<&'a str>,
    turns: HashSet<(&'a str, &'a str)>,
}

impl References<'_> {
    // A managed attempt has no native event ID to distinguish overlapping work.
    // Two native observations in one session still have distinct event IDs.
    pub fn is_disjoint(&self, other: &Self) -> bool {
        let separate =
            |a: &Self, b: &Self| a.turns.iter().all(|(s, _)| !b.managed_sessions.contains(s));
        self.runs.is_disjoint(&other.runs)
            && self.turns.is_disjoint(&other.turns)
            && separate(self, other)
            && separate(other, self)
    }
}

impl Snapshot {
    pub fn references(&self) -> References<'_> {
        let mut refs = References::default();
        for sample in &self.observations {
            match &sample.origin {
                Origin::Managed { run, session, .. } => {
                    refs.runs.insert(run);
                    refs.managed_sessions.extend(session.as_deref());
                }
                Origin::Native { session, event } => {
                    refs.turns.insert((session, event));
                }
            }
        }
        refs
    }

    pub fn incomplete(&self) -> bool {
        let observed = |role| self.observations.iter().any(|sample| sample.role == role);
        self.partial
            || !observed(Role::Execution)
            || (matches!(self.strategy, Some(Strategy::Delegated | Strategy::Graph))
                && !observed(Role::Coordination))
    }
}

struct Scope<'a> {
    db: &'a Connection,
    env: &'a str,
    work: Option<&'a str>,
}

impl Scope<'_> {
    fn native(&self, key: &str, role: Role) -> Result<Sample> {
        let (session, event) = key
            .split_once('/')
            .filter(|(s, e)| telemetry::is_identifier(s) && telemetry::is_identifier(e))
            .ok_or_else(|| {
                fail(
                    "invalid_event",
                    "Specify one native turn as SESSION_ID/EVENT_ID.",
                )
            })?;
        sessions::lookup(self.db, session, self.env, self.work)?;
        let row = telemetry::turn(self.db, session, event)?;
        Ok(Sample {
            origin: Origin::Native {
                session: session.into(),
                event: event.into(),
            },
            role,
            host: string(&row, "host").to_owned(),
            model: row["model"].as_str().map(str::to_owned),
            effort: row["effort"].as_str().map(str::to_owned),
            outcome: string(&row, "outcome").to_owned(),
            duration_ms: row["duration_ms"]
                .as_f64()
                .filter(|v| telemetry::measured(*v)),
            usage: telemetry::usage_fields(&row),
        })
    }

    fn managed(&self, id: &str, evaluation: bool, snapshot: &mut Snapshot) -> Result<()> {
        let run = db::find(
            self.db,
            "SELECT kind,state,created FROM runs WHERE id=?1 AND environment=?2
             AND (?3 IS NULL OR work=?3)",
            params![id, self.env, self.work],
        )?
        .ok_or_else(|| fail("not_found", "Run not found in this evaluation scope."))?;
        require(
            matches!(
                string(&run, "state"),
                "accepted" | "failed" | "cancelled" | "expired"
            ),
            "invalid_state",
            "Finish or stop the execution before recording its measurements.",
        )?;
        let attempts = db::rows(
            self.db,
            "SELECT a.id,a.state,a.started,a.ended,a.usage_json,a.participant_id,
                    p.role,p.parent_id,p.profile_json,l.session_id,
                    EXISTS(SELECT 1 FROM participants c WHERE c.parent_id=p.id) AS owns_children
             FROM attempts a JOIN participants p ON p.id=a.participant_id
             LEFT JOIN session_attempts l ON l.attempt_id=a.id
             WHERE a.run_id=? ORDER BY a.created,a.id",
            [id],
        )?;
        require(
            !attempts.is_empty()
                && attempts.iter().all(|a| {
                    a["ended"].is_number()
                        && matches!(string(a, "state"), "complete" | "failed" | "interrupted")
                }),
            "invalid_state",
            "Choose an execution with settled attempts.",
        )?;
        let mut shape = if run["kind"] == "task" {
            Strategy::Direct
        } else {
            Strategy::Graph
        };
        for a in attempts {
            let profile = db::field(&a, "profile_json")?;
            // A task entry doing all work itself still measures as direct execution.
            let nested_lead = a["role"] == "lead" && a["parent_id"].is_string();
            let owner = a["owns_children"] == 1
                || nested_lead
                || matches!(string(&a, "role"), "coordinator" | "integration");
            if nested_lead || profile["inputs"].as_object().is_some_and(|m| !m.is_empty()) {
                shape = Strategy::Graph;
            } else if a["parent_id"].is_string() && matches!(shape, Strategy::Direct) {
                shape = Strategy::Delegated;
            }
            let role = if evaluation {
                Role::Evaluation
            } else if owner {
                Role::Coordination
            } else {
                Role::Execution
            };
            let duration_ms = a["started"]
                .as_f64()
                .zip(a["ended"].as_f64())
                .map(|(start, end)| (end - start) * 1000.)
                .filter(|n| telemetry::measured(*n));
            snapshot.observations.push(Sample {
                origin: Origin::Managed {
                    run: id.into(),
                    attempt: string(&a, "id").into(),
                    participant: string(&a, "participant_id").into(),
                    parent: a["parent_id"].as_str().map(str::to_owned),
                    session: a["session_id"].as_str().map(str::to_owned),
                },
                role,
                host: string(&profile, "provider").into(),
                model: profile["model"].as_str().map(str::to_owned),
                effort: profile["effort"].as_str().map(str::to_owned),
                outcome: string(&a, "state").into(),
                duration_ms,
                usage: telemetry::usage_fields(&db::field(&a, "usage_json").unwrap_or_default()),
            });
        }
        if evaluation {
            return Ok(());
        }
        let (retries, corrections, decision): (u64, u64, Option<f64>) = self.db.query_row(
            "SELECT COUNT(*) FILTER (WHERE event='retry'),
                    COUNT(*) FILTER (WHERE event IN ('revise','request_changes')),
                    MAX(created) FILTER (WHERE event=?2)
             FROM decisions WHERE run_id=?1",
            params![
                id,
                if run["state"] == "accepted" {
                    "accept"
                } else {
                    "fail"
                }
            ],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        *snapshot.retries.get_or_insert(0) += retries;
        *snapshot.corrections.get_or_insert(0) += corrections;
        snapshot.strategy = Some(shape);
        // Creation to the terminal decision includes waits. Module acceptances alone
        // are insufficient for a cancelled, expired or otherwise interrupted graph.
        if matches!(string(&run, "state"), "accepted" | "failed") {
            snapshot.elapsed_ms = decision
                .zip(run["created"].as_f64())
                .map(|(end, start)| (end - start) * 1000.)
                .filter(|n| telemetry::measured(*n));
        }
        Ok(())
    }
}

impl Sources {
    pub fn freeze(self, home: &Home, env: &str, work: Option<&str>) -> Result<Option<Snapshot>> {
        let native = self.turn.len() + self.coordination_turn.len();
        let executions = self.run.len() + native;
        if executions == 0
            && self.evaluation_run.is_empty()
            && self.evaluation_turn.is_empty()
            && self.elapsed_ms.is_none()
            && self.strategy.is_none()
            && !self.partial
            && self.retries.is_none()
            && self.corrections.is_none()
        {
            return Ok(None);
        }
        require(
            self.elapsed_ms.is_none_or(telemetry::measured),
            "invalid_event",
            "Elapsed time must be a finite, nonnegative measurement.",
        )?;
        let conn = db::connect(home)?;
        let tx = conn.unchecked_transaction()?;
        let scope = Scope { db: &tx, env, work };
        let mut snapshot = Snapshot {
            partial: self.partial,
            ..Snapshot::default()
        };
        let mut runs = HashSet::new();
        for (ids, evaluation) in [(&self.run, false), (&self.evaluation_run, true)] {
            for id in ids {
                require(
                    runs.insert(id),
                    "conflict",
                    "A managed execution can be counted only once.",
                )?;
                scope.managed(id, evaluation, &mut snapshot)?;
            }
        }
        let managed_sessions: HashSet<_> = snapshot
            .observations
            .iter()
            .filter_map(|sample| match &sample.origin {
                Origin::Managed { session, .. } => session.clone(),
                _ => None,
            })
            .collect();
        let mut turns = HashSet::new();
        for (keys, role) in [
            (&self.turn, Role::Execution),
            (&self.coordination_turn, Role::Coordination),
            (&self.evaluation_turn, Role::Evaluation),
        ] {
            for key in keys {
                require(
                    turns.insert(key),
                    "conflict",
                    "A native turn can be counted only once.",
                )?;
                let sample = scope.native(key, role)?;
                if let Origin::Native { session, .. } = &sample.origin {
                    require(
                        !managed_sessions.contains(session),
                        "conflict",
                        "This native session is already represented by a managed run.",
                    )?;
                }
                if role != Role::Evaluation {
                    snapshot.elapsed_ms = sample.duration_ms;
                }
                snapshot.observations.push(sample);
            }
        }
        tx.commit()?;
        if executions != 1 {
            snapshot.strategy = None;
        }
        if let Some(strategy) = self.strategy {
            snapshot.strategy = Some(strategy);
        }
        snapshot.partial = snapshot.incomplete();
        if executions != 1 || snapshot.partial {
            snapshot.elapsed_ms = None;
        }
        snapshot.elapsed_ms = self.elapsed_ms.or(snapshot.elapsed_ms);
        // Native decision counts are unknown unless supplied, including a measured zero.
        let add_native = |managed: Option<u64>, observed: Option<u32>| match observed {
            Some(n) => Some(managed.unwrap_or_default() + u64::from(n)),
            None if native > 0 => None,
            None => managed,
        };
        snapshot.retries = add_native(snapshot.retries, self.retries);
        snapshot.corrections = add_native(snapshot.corrections, self.corrections);
        Ok(Some(snapshot))
    }
}
