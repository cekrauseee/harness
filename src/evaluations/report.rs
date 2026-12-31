//! Matched comparisons. Report evidence and its gaps without selecting a winner.
use std::collections::{BTreeMap, HashSet};

use anyhow::Result;
use serde_json::{Value, json};

use super::{
    Inputs, Outcome, Trial,
    measurements::{Role, Strategy},
    read, text, trials,
};
use crate::{
    Home, Input, Page, context, files, require,
    telemetry::{Metric, Stats},
};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Case {
    category: String,
    case: String,
    revision: String,
    conditions: String,
}

impl From<&Inputs> for Case {
    fn from(i: &Inputs) -> Self {
        Self {
            category: i.category().to_owned(),
            case: i.case.clone(),
            revision: i.revision.clone(),
            conditions: i.conditions.clone(),
        }
    }
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Choice {
    role: Role,
    host: String,
    model: Option<String>,
    effort: Option<String>,
}

#[derive(Default)]
struct Group {
    pass: usize,
    fail: usize,
    inconclusive: usize,
    pending: usize,
    fully_costed: usize,
    evaluator_costed: usize,
    partial: usize,
    elapsed_ms: Metric<f64>,
    pass_ms: Metric<f64>,
    retries: Metric<u64>,
    corrections: Metric<u64>,
    execution: Stats,
    coordination: Stats,
    evaluation: Stats,
    selections: BTreeMap<Choice, Stats>,
    strategies: BTreeMap<Strategy, usize>,
    recent_trials: Vec<String>,
}

impl Group {
    fn add(&mut self, trial: Trial) {
        let Some(result) = trial.result else {
            self.pending += 1;
            return;
        };
        if self.recent_trials.len() < 5 {
            self.recent_trials.push(trial.trial);
        }
        match result.outcome {
            Outcome::Pass => self.pass += 1,
            Outcome::Fail => self.fail += 1,
            Outcome::Inconclusive => self.inconclusive += 1,
        }
        let Some(snapshot) = result.measurements else {
            return;
        };
        if let Some(strategy) = snapshot.strategy {
            *self.strategies.entry(strategy).or_default() += 1;
        }
        let partial = snapshot.incomplete();
        self.partial += usize::from(partial);
        self.retries.add(snapshot.retries);
        self.corrections.add(snapshot.corrections);
        self.elapsed_ms.add(snapshot.elapsed_ms);
        if matches!(result.outcome, Outcome::Pass) {
            self.pass_ms.add(snapshot.elapsed_ms);
        }

        let mut execution = false;
        let mut evaluation = false;
        let mut priced = !partial;
        let mut evaluator_priced = !partial;
        for s in snapshot.observations {
            let row = json!({"duration_ms":s.duration_ms, "state":s.outcome, "outcome":s.outcome});
            let known = s.usage["cost_usd"].is_number();
            if s.role == Role::Evaluation {
                evaluation = true;
                evaluator_priced &= known;
                self.evaluation.add(&row, &s.usage);
            } else {
                execution = true;
                priced &= known;
                self.execution.add(&row, &s.usage);
                if s.role == Role::Coordination {
                    self.coordination.add(&row, &s.usage);
                }
            }
            let key = Choice {
                role: s.role,
                host: s.host,
                model: s.model,
                effort: s.effort,
            };
            self.selections.entry(key).or_default().add(&row, &s.usage);
        }
        self.fully_costed += usize::from(execution && priced);
        self.evaluator_costed += usize::from(evaluation && evaluator_priced);
    }

    fn quality(&self) -> Value {
        let decided = self.pass + self.fail;
        let rate = if decided == 0 {
            None
        } else {
            Some(self.pass as f64 / decided as f64)
        };
        json!({"pass": self.pass, "fail": self.fail, "inconclusive": self.inconclusive,
               "pending": self.pending, "pass_rate": rate})
    }

    fn performance(&self, brief: bool) -> Result<Value> {
        let execution = self.execution.report(false)?;
        let evaluation = self.evaluation.report(false)?;
        let judged = self.pass + self.fail + self.inconclusive;
        // Failed and inconclusive work consumes real budget. A missing amount
        // invalidates the complete-cost ratio, never the measured subtotal.
        let cost = if self.pass > 0 && self.fully_costed == judged {
            execution["cost_usd"]["total"]
                .as_f64()
                .map(|v| v / self.pass as f64)
        } else {
            None
        };
        let inclusive = if self.evaluator_costed == judged {
            cost.zip(evaluation["cost_usd"]["total"].as_f64())
                .map(|(base, extra)| base + extra / self.pass as f64)
        } else {
            None
        };
        let mean = if self.pass > 0 && self.pass_ms.samples == self.pass {
            self.pass_ms.total.map(|v| v / self.pass as f64)
        } else {
            None
        };

        let limit = if brief { 8 } else { 100 };
        let mut selections = vec![];
        for (choice, stats) in self.selections.iter().take(limit) {
            let totals = stats.report(false)?;
            let mut row = json!({"host":choice.host,"model":choice.model,"effort":choice.effort,
                               "role":choice.role,"count": totals["count"]});
            if !brief {
                row["usage"] = totals;
            }
            selections.push(row);
        }
        let mut report = json!({
            "judged":judged,"fully_costed":self.fully_costed,"evaluator_costed":self.evaluator_costed,
            "partial":self.partial,"strategies":self.strategies,
            "cost_per_pass_usd":cost, "with_evaluation_per_pass_usd":inclusive,
            "mean_pass_elapsed_ms":mean,"timed_passes":self.pass_ms.samples,
            "retries":self.retries,"corrections":self.corrections,
            "selections":selections,"selections_truncated":self.selections.len()>limit,
        });
        if !brief {
            report["execution"] = execution;
            report["coordination"] = self.coordination.report(false)?;
            report["evaluation"] = evaluation;
            report["elapsed_ms"] = json!(self.elapsed_ms);
        }
        Ok(report)
    }
}

// Materialize only the requested window of potentially large token reports.
fn page_rows<T>(
    groups: impl IntoIterator<Item = T>,
    page: &Page,
    render: impl FnMut(T) -> Result<Value>,
) -> Result<Value> {
    let mut iter = groups.into_iter().skip(page.offset);
    let items = iter
        .by_ref()
        .take(page.limit)
        .map(render)
        .collect::<Result<Vec<_>>>()?;
    let next = iter.next().map(|_| page.offset + page.limit);
    Ok(json!({"items":items,"next_offset":next}))
}

fn change(before: &Value, after: &Value, metric: &str) -> Option<f64> {
    let (a, b) = (before[metric].as_f64()?, after[metric].as_f64()?);
    Some(b - a)
}

pub(super) fn compare(
    home: &Home,
    directory: &str,
    baseline: String,
    candidate: String,
    brief: bool,
    page: Page,
) -> Result<Value> {
    page.validate()?;
    let baseline = text(&baseline, 160)?;
    let candidate = text(&candidate, 160)?;
    require(
        baseline != candidate,
        "invalid_evaluation",
        "Choose two distinct variants.",
    )?;
    let mut groups: BTreeMap<Case, [Group; 2]> = BTreeMap::new();
    for trial in trials(home, directory)? {
        let trial = trial?;
        if trial.inputs.variant == baseline || trial.inputs.variant == candidate {
            let i = usize::from(trial.inputs.variant == candidate);
            groups.entry(Case::from(&trial.inputs)).or_default()[i].add(trial);
        }
    }
    let mut output = page_rows(groups, &page, |(case, [old, new])| {
        let (a, b) = (old.quality(), new.quality());
        let (first, second) = (old.performance(brief)?, new.performance(brief)?);
        let quality = change(&a, &b, "pass_rate");
        Ok(json!({
            "category":case.category, "case":case.case, "revision":case.revision, "conditions":case.conditions,
            "baseline":a,"candidate":b,"comparable":quality.is_some(),
            "performance":{"baseline":first, "candidate":second},
            "delta":{
                "pass_rate":quality, "observed_regression":quality.map(|d|d<0.),
                "cost_per_pass_usd":change(&first,&second,"cost_per_pass_usd"),
                "with_evaluation_per_pass_usd":change(&first,&second,"with_evaluation_per_pass_usd"),
                "mean_pass_elapsed_ms":change(&first,&second,"mean_pass_elapsed_ms")
            }
        }))
    })?;
    output["baseline"] = json!(baseline);
    output["candidate"] = json!(candidate);
    Ok(output)
}

fn tag(category: &str) -> String {
    format!("strategy[{category}]")
}

pub(super) fn evidence(
    home: &Home,
    directory: &str,
    category: String,
    brief: bool,
    page: Page,
) -> Result<Value> {
    files::identifier(&category)?;
    page.validate()?;
    let mut groups: BTreeMap<(Case, String), Group> = BTreeMap::new();
    for trial in trials(home, directory)? {
        let trial = trial?;
        if trial.inputs.category() == category {
            groups
                .entry((Case::from(&trial.inputs), trial.inputs.variant.clone()))
                .or_default()
                .add(trial);
        }
    }
    let mut output = page_rows(groups, &page, |((case, variant), group)| {
        Ok(json!({
            "case":case.case,"revision":case.revision,"conditions":case.conditions,"variant":variant,
            "quality":group.quality(),"performance":group.performance(brief)?,"recent_trials":group.recent_trials
        }))
    })?;
    output["knowledge"] = context::search(
        home,
        None,
        &format!("environments/{}/memory/knowledge", home.environment()?),
        &tag(&category),
        Page {
            limit: 5,
            offset: 0,
        },
    )?;
    output["category"] = json!(category);
    Ok(output)
}

pub(super) fn capture(
    home: &Home,
    directory: &str,
    category: String,
    ids: Vec<String>,
    input: Input,
) -> Result<Value> {
    files::identifier(&category)?;
    let mut unique = HashSet::new();
    let mut references = Vec::new();
    for id in ids {
        let trial = read(home, directory, &id)?;
        require(
            trial.inputs.category() == category
                && trial.result.is_some()
                && unique.insert(id.clone()),
            "invalid_evaluation",
            "Choose distinct judged trials in the requested category.",
        )?;
        references.push(format!("- {directory}/{id}.json"));
    }
    let note = text(&input.read()?, 4000)?;
    context::memory(
        home,
        None,
        context::Memory::Capture {
            title: format!("{} Evaluation finding", tag(&category)),
            source: references.join("\n"),
            global: false,
            input: Input {
                text: Some(note),
                file: None,
            },
        },
    )
}
