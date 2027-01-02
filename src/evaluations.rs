//! Freeze inputs for isolated observation. A person or agent supplies each judgment.

mod measurements;
mod report;

use std::collections::BTreeMap;
use std::path::PathBuf;

use anyhow::Result;
use chrono::Utc;
use clap::{Subcommand, ValueEnum};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Home, Input, Page, context, db, fail, files, require, sessions};
use measurements::{Snapshot, Sources};

// Ship the same Markdown scenarios in the standalone binary and the plugin.
const BUNDLED: &[(&str, &str)] = &[
    (
        "deadline",
        include_str!("../skills/evaluate/cases/deadline.md"),
    ),
    (
        "harness-continuity",
        include_str!("../skills/evaluate/cases/harness-continuity.md"),
    ),
    (
        "harness-contradiction",
        include_str!("../skills/evaluate/cases/harness-contradiction.md"),
    ),
    (
        "harness-coordination-cost",
        include_str!("../skills/evaluate/cases/harness-coordination-cost.md"),
    ),
    (
        "harness-delegated-choices",
        include_str!("../skills/evaluate/cases/harness-delegated-choices.md"),
    ),
    (
        "harness-delivery-tail",
        include_str!("../skills/evaluate/cases/harness-delivery-tail.md"),
    ),
    (
        "harness-invoice-count",
        include_str!("../skills/evaluate/cases/harness-invoice-count.md"),
    ),
    (
        "harness-invoice-delay",
        include_str!("../skills/evaluate/cases/harness-invoice-delay.md"),
    ),
    (
        "harness-invoice-options",
        include_str!("../skills/evaluate/cases/harness-invoice-options.md"),
    ),
    (
        "harness-lead-context",
        include_str!("../skills/evaluate/cases/harness-lead-context.md"),
    ),
    (
        "harness-lead-delivery",
        include_str!("../skills/evaluate/cases/harness-lead-delivery.md"),
    ),
    (
        "harness-live-replay",
        include_str!("../skills/evaluate/cases/harness-live-replay.md"),
    ),
    (
        "harness-live-steering",
        include_str!("../skills/evaluate/cases/harness-live-steering.md"),
    ),
    (
        "harness-partial-review",
        include_str!("../skills/evaluate/cases/harness-partial-review.md"),
    ),
    (
        "harness-partner-agreement",
        include_str!("../skills/evaluate/cases/harness-partner-agreement.md"),
    ),
    (
        "harness-partner-objection",
        include_str!("../skills/evaluate/cases/harness-partner-objection.md"),
    ),
    (
        "harness-receipt-lead",
        include_str!("../skills/evaluate/cases/harness-receipt-lead.md"),
    ),
    (
        "harness-receipt-worker",
        include_str!("../skills/evaluate/cases/harness-receipt-worker.md"),
    ),
    (
        "harness-resumed-fix",
        include_str!("../skills/evaluate/cases/harness-resumed-fix.md"),
    ),
    (
        "harness-small-edit",
        include_str!("../skills/evaluate/cases/harness-small-edit.md"),
    ),
    (
        "isolated-analysis",
        include_str!("../skills/evaluate/cases/isolated-analysis.md"),
    ),
    (
        "lead-ownership",
        include_str!("../skills/evaluate/cases/lead-ownership.md"),
    ),
    (
        "native-routing",
        include_str!("../skills/evaluate/cases/native-routing.md"),
    ),
    (
        "permission",
        include_str!("../skills/evaluate/cases/permission.md"),
    ),
    (
        "shipping-threshold",
        include_str!("../skills/evaluate/cases/shipping-threshold.md"),
    ),
    (
        "strategy-cost",
        include_str!("../skills/evaluate/cases/strategy-cost.md"),
    ),
];

#[derive(Subcommand)]
pub enum Command {
    /// Find bundled and scoped scenarios.
    Cases(Page),
    /// Freeze a case and return only its scenario for replay.
    Prepare {
        case: String,
        /// Reusable task category. Defaults to the case identifier.
        #[arg(long)]
        category: Option<String>,
        /// Version or change under test.
        #[arg(long)]
        variant: String,
        /// Fixed host, model, effort and fixture.
        #[arg(long)]
        conditions: String,
    },
    /// Reuse a frozen case and its original conditions.
    Repeat {
        trial: String,
        #[arg(long)]
        variant: Option<String>,
    },
    /// Inspect the frozen scenario, rubric and recorded evidence.
    Show { trial: String },
    /// Record one judgment after observing a trial.
    Record(Box<Record>),
    /// Recall comparable outcomes and costs for a task category.
    Evidence {
        category: String,
        /// Show the decision summary without full token breakdowns.
        #[arg(long)]
        brief: bool,
        #[command(flatten)]
        page: Page,
    },
    /// Save a proposed lesson with frozen trial references for later consolidation.
    Capture {
        category: String,
        #[arg(long, required = true)]
        trial: Vec<String>,
        #[command(flatten)]
        input: Input,
    },
    /// Find trials, including those awaiting judgment.
    List {
        #[arg(long)]
        variant: Option<String>,
        #[command(flatten)]
        page: Page,
    },
    /// Group two variants by identical cases, revisions and conditions.
    Compare {
        baseline: String,
        candidate: String,
        /// Omit detailed token breakdowns.
        #[arg(long)]
        brief: bool,
        #[command(flatten)]
        page: Page,
    },
}

#[derive(clap::Args)]
pub struct Record {
    trial: String,
    #[arg(long, value_enum)]
    outcome: Outcome,
    /// Observed behavior and basis for the judgment.
    #[arg(long)]
    evidence: String,
    /// Observation reference. Exact execution sources can also supply provenance.
    #[arg(long, required_unless_present_any = ["session","run","turn","coordination_turn"], conflicts_with = "session")]
    source: Option<String>,
    /// Session provenance only. Use --turn for exact measurements.
    #[arg(long)]
    session: Option<String>,
    #[command(flatten)]
    sources: Sources,
}

#[derive(Clone, Copy, ValueEnum, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Pass,
    Fail,
    Inconclusive,
}

#[derive(Deserialize, Serialize)]
struct Judgment {
    outcome: Outcome,
    evidence: String,
    recorded: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    session: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    measurements: Option<Snapshot>,
}

#[derive(Deserialize, Serialize)]
struct Inputs {
    case: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    category: Option<String>,
    revision: String,
    source: String,
    scenario: String,
    criteria: String,
    variant: String,
    conditions: String,
}

impl Inputs {
    fn category(&self) -> &str {
        self.category.as_deref().unwrap_or(&self.case)
    }
}

#[derive(Deserialize, Serialize)]
struct Trial {
    trial: String,
    created: f64,
    #[serde(flatten)]
    inputs: Inputs,
    #[serde(skip_serializing_if = "Option::is_none")]
    repeated_from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Judgment>,
}

fn text(input: &str, limit: usize) -> Result<String> {
    let value = input.trim();
    require(
        !value.is_empty() && value.chars().count() <= limit && !value.contains('\0'),
        "invalid_evaluation",
        format!("Provide nonempty evaluation text up to {limit} characters."),
    )?;
    Ok(value.to_owned())
}

fn catalog(home: &Home, directory: &str, page: Page) -> Result<Value> {
    page.validate()?;
    let mut entries = BTreeMap::new();
    for path in context::children(&files::inside(&home.root, &format!("{directory}/cases"))?)? {
        if path.is_file()
            && path.extension().is_some_and(|ext| ext == "md")
            && let Some(name) = path.file_stem().and_then(|s| s.to_str())
        {
            entries.insert(name.to_owned(), false);
        }
    }
    for &(name, _) in BUNDLED {
        entries.insert(name.to_owned(), true);
    }
    let rows = entries
        .into_iter()
        .map(|(case, bundled)| json!({"case": case, "bundled": bundled}))
        .collect();
    Ok(context::paginate(&page, rows))
}

fn prepare(
    home: &Home,
    directory: &str,
    case: String,
    category: Option<String>,
    variant: String,
    conditions: String,
) -> Result<Inputs> {
    files::identifier(&case)?;
    if let Some(name) = &category {
        files::identifier(name)?;
    }
    let (content, revision) =
        if let Some((_, text)) = BUNDLED.iter().find(|(name, _)| *name == case) {
            ((*text).to_owned(), files::revision(text.as_bytes()))
        } else {
            let path = format!("{directory}/cases/{case}.md");
            let record = context::read_record(home, &path, None, 0, 40000)?;
            require(
                record["next_offset"].is_null(),
                "invalid_case",
                "Limit cases to 40000 characters.",
            )?;
            (
                crate::string(&record, "content").to_owned(),
                crate::string(&record, "revision").to_owned(),
            )
        };
    let normalized = content.replace("\r\n", "\n");
    let mut sections = BTreeMap::new();
    let mut count = 0;
    for part in normalized.split("\n## ").skip(1) {
        let (heading, body) = part.split_once('\n').unwrap_or((part, ""));
        sections.insert(heading.trim(), body.trim());
        count += 1;
    }
    require(
        count == 3
            && ["Source", "Scenario", "Criteria"]
                .iter()
                .all(|key| sections.get(key).is_some_and(|s| !s.is_empty())),
        "invalid_case",
        "Use one nonempty section each for ## Source, ## Scenario and ## Criteria.",
    )?;
    Ok(Inputs {
        case,
        category,
        revision,
        source: sections["Source"].to_owned(),
        scenario: sections["Scenario"].to_owned(),
        criteria: sections["Criteria"].to_owned(),
        variant: text(&variant, 160)?,
        conditions: text(&conditions, 2000)?,
    })
}

fn trial_path(home: &Home, directory: &str, trial: &str) -> Result<PathBuf> {
    files::identifier(trial)?;
    files::inside(&home.root, &format!("{directory}/{trial}.json"))
}

fn read(home: &Home, directory: &str, id: &str) -> Result<Trial> {
    let path = trial_path(home, directory, id)?;
    require(
        path.is_file(),
        "not_found",
        "Trial not found in this scope.",
    )?;
    let trial: Trial = serde_json::from_value(files::read_json(&path)?)
        .map_err(|_| fail("invalid_evaluation", "Invalid trial record."))?;
    require(
        trial.trial == id,
        "invalid_evaluation",
        "Invalid trial record.",
    )?;
    Ok(trial)
}

fn start(
    home: &Home,
    directory: &str,
    inputs: Inputs,
    repeated_from: Option<String>,
) -> Result<Value> {
    let stamp = Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let data = Trial {
        trial: format!("{stamp}-{}", &db::id("")[..12]),
        created: db::now(),
        inputs,
        repeated_from,
        result: None,
    };
    let path = trial_path(home, directory, &data.trial)?;
    files::write_json(&path, &serde_json::to_value(&data)?)?;
    // Nothing from the rubric, provenance or variant goes to the subject.
    Ok(json!({"trial": data.trial, "scenario": data.inputs.scenario}))
}

fn trials(home: &Home, directory: &str) -> Result<impl Iterator<Item = Result<Trial>>> {
    let paths = context::children(&files::inside(&home.root, directory)?)?;
    Ok(paths
        .into_iter()
        .rev()
        .filter(|path| path.extension().is_some_and(|ext| ext == "json"))
        .map(move |path| {
            read(
                home,
                directory,
                path.file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default(),
            )
        }))
}

// Serialize comparison-set updates so two concurrent judgments cannot count the
// same measured run or turn as independent evidence.
fn ensure_fresh(home: &Home, path: &str, inputs: &Inputs, snapshot: &Snapshot) -> Result<()> {
    if snapshot.observations.is_empty() {
        return Ok(());
    }
    let refs = snapshot.references();
    for data in trials(home, path)? {
        let prior = data?;
        if prior.inputs.case == inputs.case
            && prior.inputs.revision == inputs.revision
            && prior.inputs.conditions == inputs.conditions
            && prior.inputs.category() == inputs.category()
            && let Some(other) = prior.result.and_then(|r| r.measurements)
        {
            require(
                other.references().is_disjoint(&refs),
                "conflict",
                "This measurement was already used for this case and conditions. Observe a fresh repetition.",
            )?;
        }
    }
    Ok(())
}

pub fn execute(home: &Home, command: Command) -> Result<Value> {
    let env = home.environment()?;
    let work = home.work(env)?;
    let directory = match work {
        Some(id) => format!("environments/{env}/work/{id}/evaluations"),
        None => format!("environments/{env}/evaluations"),
    };
    let path = format!("{directory}/trials");
    match command {
        Command::Cases(page) => catalog(home, &directory, page),
        Command::Prepare {
            case,
            category,
            variant,
            conditions,
        } => start(
            home,
            &path,
            prepare(home, &directory, case, category, variant, conditions)?,
            None,
        ),
        Command::Repeat { trial, variant } => {
            let mut inputs = read(home, &path, &trial)?.inputs;
            if let Some(variant) = variant {
                inputs.variant = text(&variant, 160)?;
            }
            start(home, &path, inputs, Some(trial))
        }
        Command::Show { trial } => Ok(serde_json::to_value(read(home, &path, &trial)?)?),
        Command::Record(args) => {
            let Record {
                trial,
                outcome,
                evidence,
                source,
                session,
                sources,
            } = *args;
            let result = Judgment {
                outcome,
                evidence: text(&evidence, 4000)?,
                recorded: db::now(),
                source: source.map(|s| text(&s, 1024)).transpose()?,
                session,
                measurements: sources.freeze(home, env, work)?,
            };
            if let Some(id) = &result.session {
                sessions::lookup(&db::connect(home)?, id, env, work)?;
            }
            let target = trial_path(home, &path, &trial)?;
            let _guard = files::lock(&home.root, &path)?;
            let mut data = read(home, &path, &trial)?;
            require(
                data.result.is_none(),
                "conflict",
                "This trial already has a judgment.",
            )?;
            if let Some(snapshot) = &result.measurements {
                ensure_fresh(home, &path, &data.inputs, snapshot)?;
            }
            data.result = Some(result);
            files::write_json(&target, &serde_json::to_value(&data)?)?;
            let mut result = serde_json::to_value(&data.result)?;
            // Detailed source observations remain available through eval show.
            if let Some(snapshot) = result
                .as_object_mut()
                .and_then(|obj| obj.remove("measurements"))
            {
                result["observation_count"] =
                    json!(snapshot["observations"].as_array().map(Vec::len));
            }
            Ok(json!({"trial": trial, "result": result}))
        }
        Command::List { variant, page } => {
            page.validate()?;
            let mut rows = Vec::new();
            for data in trials(home, &path)? {
                let data = data?;
                if variant.as_ref().is_some_and(|v| *v != data.inputs.variant) {
                    continue;
                }
                let outcome = data
                    .result
                    .map_or_else(|| json!("pending"), |j| json!(j.outcome));
                rows.push(json!({
                    "trial": data.trial, "case": data.inputs.case, "revision": data.inputs.revision,
                    "category": data.inputs.category(),
                    "conditions": data.inputs.conditions, "variant": data.inputs.variant, "created": data.created,
                    "outcome": outcome,
                }));
                if rows.len() > page.offset + page.limit {
                    break;
                }
            }
            Ok(context::paginate(&page, rows))
        }
        Command::Compare {
            baseline,
            candidate,
            brief,
            page,
        } => report::compare(home, &path, baseline, candidate, brief, page),
        Command::Evidence {
            category,
            brief,
            page,
        } => report::evidence(home, &path, category, brief, page),
        Command::Capture {
            category,
            trial,
            input,
        } => report::capture(home, &path, category, trial, input),
    }
}
