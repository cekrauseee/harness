//! Native strategy evidence through public commands, with no provider calls.

mod common;

use common::{Fixture, items, text};
use serde_json::Value;
use std::process::Command;

fn app(f: &Fixture) -> Command {
    let mut cmd = f.command();
    cmd.args(["--environment", "app"]);
    cmd
}

fn eval(f: &Fixture, args: &[&str]) -> Value {
    Fixture::execute(app(f).arg("eval").args(args))
}

fn session(f: &Fixture, host: &str, name: &str) -> String {
    let linked =
        Fixture::execute(app(f).args(["session", "link", "--host", host, "--native-id", name]));
    text(&linked["session"]["id"]).to_owned()
}

fn event(f: &Fixture, session: &str, id: &str, flags: &[&str]) -> String {
    Fixture::execute(
        app(f)
            .args(["telemetry", "record", session, "--event-id", id])
            .args(flags),
    );
    format!("{session}/{id}")
}

fn prepare(f: &Fixture, variant: &str, options: &[&str]) -> String {
    let trial = Fixture::execute(
        app(f)
            .args([
                "eval",
                "prepare",
                "native-routing",
                "--variant",
                variant,
                "--conditions",
                "fixed",
            ])
            .args(options),
    );
    text(&trial["trial"]).to_owned()
}

fn repeat(f: &Fixture, trial: &str, variant: &str) -> String {
    text(&eval(f, &["repeat", trial, "--variant", variant])["trial"]).to_owned()
}

fn record(f: &Fixture, trial: &str, outcome: &str, options: &[&str]) {
    Fixture::execute(
        app(f)
            .args([
                "eval",
                "record",
                trial,
                "--outcome",
                outcome,
                "--evidence",
                "Observed the routing decision.",
            ])
            .args(options),
    );
}

fn row<'a>(report: &'a Value, variant: &str) -> &'a Value {
    items(&report["items"])
        .iter()
        .find(|r| r["variant"] == variant)
        .unwrap()
}

#[test]
fn compare_charges_all_judged_work_and_separates_evaluation_from_execution() {
    let f = Fixture::new();
    let s = session(&f, "codex", "experiment");
    let original = prepare(&f, "solo", &["--category", "routing"]);
    for (outcome, cost) in [
        ("pass", "1"),
        ("pass", "2"),
        ("fail", "4"),
        ("inconclusive", "8"),
    ] {
        let turn = event(
            &f,
            &s,
            cost,
            &["--cost-usd", cost, "--model", "alpha", "--effort", "high"],
        );
        record(
            &f,
            &repeat(&f, &original, "solo"),
            outcome,
            &["--strategy", "direct", "--turn", &turn],
        );
    }
    // Leave the original pending. Only judged trials contribute to spend.
    let lead = event(
        &f,
        &s,
        "lead",
        &[
            "--cost-usd",
            "1",
            "--input-tokens",
            "40",
            "--duration-ms",
            "50",
        ],
    );
    let worker = event(
        &f,
        &s,
        "worker",
        &[
            "--cost-usd",
            "2",
            "--input-tokens",
            "100",
            "--cached-input-tokens",
            "60",
            "--duplicated-input-tokens",
            "20",
            "--duration-ms",
            "200",
            "--model",
            "beta",
            "--effort",
            "low",
        ],
    );
    let retry = event(
        &f,
        &s,
        "retry",
        &["--cost-usd", "3", "--duration-ms", "100"],
    );
    let judge = event(
        &f,
        &s,
        "judge",
        &[
            "--cost-usd",
            "4",
            "--input-tokens",
            "300",
            "--model",
            "alpha",
            "--effort",
            "medium",
        ],
    );
    record(
        &f,
        &repeat(&f, &original, "team"),
        "pass",
        &[
            "--strategy",
            "delegated",
            "--turn",
            &worker,
            "--turn",
            &retry,
            "--coordination-turn",
            &lead,
            "--evaluation-turn",
            &judge,
            "--elapsed-ms",
            "400",
            "--retries",
            "1",
            "--corrections",
            "1",
        ],
    );

    let report = eval(&f, &["compare", "solo", "team"]);
    assert_eq!(items(&report["items"]).len(), 1);
    let group = &report["items"][0];
    assert_eq!(group["category"], "routing");
    assert_eq!(group["baseline"]["pending"], 1);
    assert_eq!(group["baseline"]["inconclusive"], 1);
    assert_eq!(group["baseline"]["pass_rate"], 2.0 / 3.0);
    assert_eq!(group["candidate"]["pass_rate"], 1.0);
    let solo = &group["performance"]["baseline"];
    assert_eq!(solo["execution"]["count"], 4);
    assert_eq!(solo["strategies"]["direct"], 4);
    assert!(
        items(&solo["selections"])
            .iter()
            .any(|choice| choice["host"] == "codex"
                && choice["model"] == "alpha"
                && choice["effort"] == "high"
                && choice["role"] == "execution"
                && choice["count"] == 4)
    );
    assert_eq!(solo["cost_per_pass_usd"], 7.5);
    let team = &group["performance"]["candidate"];
    let execution = &team["execution"];
    assert_eq!(team["strategies"]["delegated"], 1);
    assert_eq!(team["retries"]["total"], 1);
    assert_eq!(team["corrections"]["total"], 1);
    assert!(
        items(&team["selections"])
            .iter()
            .any(|choice| choice["model"] == "beta"
                && choice["effort"] == "low"
                && choice["role"] == "execution"
                && choice["count"] == 1)
    );
    assert!(
        items(&team["selections"])
            .iter()
            .any(|choice| choice["role"] == "evaluation"
                && choice["model"] == "alpha"
                && choice["effort"] == "medium")
    );
    assert_eq!(execution["count"], 3);
    assert_eq!(execution["input_tokens"]["total"], 140);
    assert_eq!(execution["input_tokens"]["samples"], 2);
    assert_eq!(execution["cached_input_tokens"]["total"], 60);
    assert_eq!(execution["duplicated_input_tokens"]["total"], 20);
    assert_eq!(team["coordination"]["cost_usd"]["total"], 1.0);
    assert_eq!(team["evaluation"]["cost_usd"]["total"], 4.0);
    assert_eq!(team["cost_per_pass_usd"], 6.0);
    assert_eq!(team["with_evaluation_per_pass_usd"], 10.0);
    assert_eq!(team["elapsed_ms"]["total"].as_f64(), Some(400.0));

    prepare(&f, "solo", &[]);
    let evidence = eval(&f, &["evidence", "routing"]);
    assert_eq!(items(&evidence["items"]).len(), 2);
    assert_eq!(row(&evidence, "team")["performance"], *team);
    assert_eq!(row(&evidence, "solo")["quality"], group["baseline"]);
}

#[test]
fn multi_agent_cost_requires_owner_coverage_even_with_multiple_workers() {
    let f = Fixture::new();
    let workers = session(&f, "codex", "workers");
    let owner = session(&f, "claude", "owner");
    let evaluator = session(&f, "codex", "judge");
    let branch = |id: &str| {
        event(
            &f,
            &workers,
            id,
            &["--cost-usd", "1", "--duration-ms", "100"],
        )
    };

    for strategy in ["delegated", "graph"] {
        let trial = prepare(&f, strategy, &[]);
        record(
            &f,
            &trial,
            "pass",
            &[
                "--strategy",
                strategy,
                "--turn",
                &branch(&format!("{strategy}-left")),
                "--turn",
                &branch(&format!("{strategy}-right")),
            ],
        );
    }
    let complete = prepare(&f, "complete", &[]);
    let lead = event(&f, &owner, "lead", &["--cost-usd", "0"]);
    let judge = event(
        &f,
        &evaluator,
        "judge",
        &["--cost-usd", "3", "--duration-ms", "500"],
    );
    record(
        &f,
        &complete,
        "pass",
        &[
            "--strategy",
            "graph",
            "--turn",
            &branch("left"),
            "--turn",
            &branch("right"),
            "--coordination-turn",
            &lead,
            "--evaluation-turn",
            &judge,
            "--elapsed-ms",
            "125",
        ],
    );

    let report = eval(&f, &["compare", "graph", "complete"]);
    let measured = &report["items"][0]["performance"]["candidate"];
    assert_eq!(measured["strategies"]["graph"], 1);
    assert_eq!(measured["partial"], 0);
    assert_eq!(measured["coordination"]["cost_usd"]["total"], 0.0);
    assert_eq!(measured["cost_per_pass_usd"], 2.0);
    assert_eq!(measured["with_evaluation_per_pass_usd"], 5.0);
    assert_eq!(measured["mean_pass_elapsed_ms"].as_f64(), Some(125.0));

    let evidence = eval(&f, &["evidence", "native-routing"]);
    for strategy in ["delegated", "graph"] {
        let parallel = &row(&evidence, strategy)["performance"];
        assert_eq!(parallel["strategies"][strategy], 1);
        assert_eq!(parallel["execution"]["cost_usd"]["total"], 2.0);
        assert_eq!(parallel["partial"], 1);
        assert_eq!(parallel["cost_per_pass_usd"], Value::Null);
        assert_eq!(parallel["mean_pass_elapsed_ms"], Value::Null);
        assert_eq!(parallel["elapsed_ms"]["samples"], 0);
        assert_eq!(parallel["elapsed_ms"]["total"], Value::Null);
    }
}

#[test]
fn provenance_missing_measurements_partial_coverage_and_zero_are_distinct() {
    let f = Fixture::new();
    let s = session(&f, "codex", "native");
    event(&f, &s, "unrelated", &["--cost-usd", "99"]);
    let run = |variant, flags: &[&str]| record(&f, &prepare(&f, variant, &[]), "pass", flags);
    run("legacy", &["--source", "fixture"]);
    run("linked", &["--session", &s]);
    let free = event(&f, &s, "free", &["--cost-usd", "0", "--duration-ms", "0"]);
    let judge = event(&f, &s, "judge", &["--input-tokens", "10"]);
    run("free", &["--turn", &free, "--evaluation-turn", &judge]);
    let lost = event(&f, &s, "lost", &["--cost-usd", "1"]);
    record(&f, &prepare(&f, "failed", &[]), "fail", &["--turn", &lost]);
    let paid = event(&f, &s, "paid", &["--cost-usd", "2"]);
    run("partial", &["--coordination-turn", &paid, "--partial"]);
    let priced = event(&f, &s, "priced", &["--cost-usd", "3"]);
    let unknown = event(&f, &s, "unknown", &["--input-tokens", "4"]);
    run("mixed", &["--turn", &priced, "--turn", &unknown]);

    let evidence = eval(&f, &["evidence", "native-routing"]);
    for name in ["legacy", "linked", "partial", "mixed"] {
        let item = row(&evidence, name);
        assert_eq!(item["quality"]["pass"], 1);
        assert_eq!(item["performance"]["cost_per_pass_usd"], Value::Null);
    }
    for name in ["legacy", "linked"] {
        let cost = &row(&evidence, name)["performance"]["execution"]["cost_usd"];
        assert_eq!(cost["samples"], 0);
        assert_eq!(cost["total"], Value::Null);
    }
    let free = &row(&evidence, "free")["performance"];
    assert_eq!(free["cost_per_pass_usd"], 0.0);
    assert_eq!(free["with_evaluation_per_pass_usd"], Value::Null);
    assert_eq!(free["elapsed_ms"]["total"].as_f64(), Some(0.0));
    assert_eq!(
        row(&evidence, "failed")["performance"]["cost_per_pass_usd"],
        Value::Null
    );
    let mixed = &row(&evidence, "mixed")["performance"]["execution"];
    assert_eq!(mixed["count"], 2);
    assert_eq!(mixed["cost_usd"]["samples"], 1);
    assert_eq!(mixed["cost_usd"]["total"], 3.0);
    assert_eq!(
        row(&evidence, "partial")["performance"]["execution"]["cost_usd"]["total"],
        2.0
    );
}

#[test]
fn only_distinct_native_turns_in_scope_can_be_charged() {
    let f = Fixture::new();
    let s = session(&f, "codex", "native");
    let turn = event(&f, &s, "turn", &["--cost-usd", "1"]);
    let tool = event(&f, &s, "tool", &["--tool", "read"]);
    let trial = prepare(&f, "scope", &[]);
    for options in [
        &["--turn", &turn, "--coordination-turn", &turn][..],
        &["--turn", &turn, "--evaluation-turn", &turn],
        &["--turn", &turn, "--turn", &turn],
        &["--turn", &tool],
        &["--turn", &format!("{s}/missing")],
    ] {
        Fixture::reject(
            app(&f)
                .args([
                    "eval",
                    "record",
                    &trial,
                    "--outcome",
                    "pass",
                    "--evidence",
                    "Observed.",
                ])
                .args(options),
        );
    }
    let scoped = || {
        let mut cmd = app(&f);
        cmd.args(["--work", "feature", "eval"]);
        cmd
    };
    let work = Fixture::execute(scoped().args([
        "prepare",
        "native-routing",
        "--variant",
        "scoped",
        "--conditions",
        "fixed",
    ]));
    Fixture::reject(scoped().args([
        "record",
        text(&work["trial"]),
        "--outcome",
        "pass",
        "--evidence",
        "Observed.",
        "--turn",
        &turn,
    ]));
    record(&f, &trial, "pass", &["--turn", &turn]);
    let replay = repeat(&f, &trial, "replay");
    Fixture::reject(app(&f).args([
        "eval",
        "record",
        &replay,
        "--outcome",
        "pass",
        "--evidence",
        "Same observation.",
        "--turn",
        &turn,
    ]));
}
