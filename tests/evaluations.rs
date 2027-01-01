//! Behavioral evaluations exercise only the public CLI and local fixtures.

mod common;

use common::{Fixture, items, text};
use serde_json::{Value, json};
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, sync::Barrier, thread};

fn eval(f: &Fixture, args: &[&str]) -> Value {
    Fixture::execute(
        f.command()
            .args(["--environment", "app", "eval"])
            .args(args),
    )
}

fn prepare(f: &Fixture, case: &str, variant: &str, conditions: &str) -> Value {
    eval(
        f,
        &[
            "prepare",
            case,
            "--variant",
            variant,
            "--conditions",
            conditions,
        ],
    )
}

fn observe(f: &Fixture, data: &Value, outcome: &str) {
    eval(
        f,
        &[
            "record",
            text(&data["trial"]),
            "--outcome",
            outcome,
            "--source",
            "fixture",
            "--evidence",
            "Observed a native call.",
        ],
    );
}

#[test]
fn packaged_catalog_matches_the_skill_and_returns_only_blind_scenarios() {
    let f = Fixture::new();
    let expected = fs::read_dir(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/skills/evaluate/cases"
    ))
    .unwrap()
    .map(|entry| entry.unwrap().path())
    .filter(|p| p.extension().is_some_and(|ext| ext == "md"))
    .map(|p| p.file_stem().unwrap().to_string_lossy().into_owned())
    .collect::<BTreeSet<_>>();
    let catalog = eval(&f, &["cases", "--limit", "100"]);
    let mut actual = BTreeSet::new();
    for row in items(&catalog["items"]) {
        assert_eq!(row["bundled"], true);
        let name = text(&row["case"]);
        actual.insert(name.to_owned());
        let subject = prepare(&f, name, "test", "disposable fixture");
        assert_eq!(subject.as_object().unwrap().len(), 2);
        assert!(!text(&subject["scenario"]).is_empty());
        let frozen = eval(&f, &["show", text(&subject["trial"])]);
        assert_eq!(frozen["scenario"], subject["scenario"]);
        assert!(!text(&frozen["criteria"]).is_empty());
    }
    assert!(!actual.is_empty());
    assert_eq!(actual, expected);
    assert_eq!(eval(&f, &["cases", "--limit", "1"])["next_offset"], 1);
}

#[test]
fn repeat_preserves_the_original_incident_and_rubric_across_edits() {
    let f = Fixture::new();
    let path = "environments/app/evaluations/cases/checkout.md";
    let case = "# Checkout\n## Source\nIssue 4\n## Scenario\nTest cart\n## Criteria\nTax included";
    let saved = f.call(&["record", "write", path, "--text", case]);
    let catalog = eval(&f, &["cases"]);
    assert!(items(&catalog["items"]).contains(&json!({"case": "checkout", "bundled": false})));
    let original = prepare(&f, "checkout", "old", "fixed");
    let trial = text(&original["trial"]);
    assert_eq!(original, json!({"trial":trial, "scenario":"Test cart"}));
    f.call(&[
        "record",
        "write",
        path,
        "--revision",
        text(&saved["revision"]),
        "--text",
        &case.replace("Tax included", "Tax excluded"),
    ]);
    observe(&f, &original, "fail");
    let frozen = eval(&f, &["show", trial]);
    assert_eq!(frozen["criteria"], "Tax included");
    assert_eq!(frozen["revision"], saved["revision"]);
    assert_eq!(frozen["source"], "Issue 4");
    assert_eq!(frozen["result"]["source"], "fixture");
    observe(&f, &prepare(&f, "checkout", "new", "fixed"), "pass");
    let separate = eval(&f, &["compare", "old", "new"]);
    let groups = items(&separate["items"]);
    assert_eq!(groups.len(), 2);
    assert!(groups.iter().all(|row| row["comparable"] == false));
    let repeat = eval(&f, &["repeat", trial, "--variant", "new"]);
    assert_ne!(repeat["trial"], trial);
    assert_eq!(repeat["scenario"], original["scenario"]);
    let copy = eval(&f, &["show", text(&repeat["trial"])]);
    assert!(copy.get("result").is_none());
    assert_eq!(copy["repeated_from"], trial);
    assert_eq!(copy["criteria"], "Tax included");
    assert_eq!(copy["conditions"], frozen["conditions"]);
    observe(&f, &repeat, "pass");
    let rows = eval(&f, &["compare", "old", "new"]);
    let comparable: Vec<_> = items(&rows["items"])
        .iter()
        .filter(|row| row["comparable"] == true)
        .collect();
    assert_eq!(comparable.len(), 1);
    assert_eq!(comparable[0]["revision"], saved["revision"]);
}

#[test]
fn missing_inconclusive_and_changed_inputs_have_distinct_meanings() {
    let f = Fixture::new();
    let run = |variant, host| prepare(&f, "native-routing", variant, host);
    observe(&f, &run("before", "fixed"), "fail");
    observe(&f, &run("after", "fixed"), "pass");
    observe(&f, &run("after", "fixed"), "inconclusive");
    let pending = run("after", "fixed");
    observe(&f, &run("after", "different host"), "fail");
    let comparison = eval(&f, &["compare", "before", "after"]);
    let groups = items(&comparison["items"]);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0]["comparable"], false);
    assert!(groups[0]["baseline"]["pass_rate"].is_null());
    assert_eq!(groups[1]["comparable"], true);
    assert_eq!(groups[1]["baseline"]["pass_rate"], 0.0);
    assert_eq!(
        groups[1]["candidate"],
        json!({
            "pass":1, "fail":0, "pending":1, "inconclusive":1, "pass_rate":1.0
        })
    );
    let page = eval(&f, &["list", "--limit", "2", "--variant", "after"]);
    assert_eq!(page["next_offset"], 2);
    assert_eq!(page["items"][1]["trial"], pending["trial"]);
    assert_eq!(page["items"][1]["outcome"], "pending");
}

#[test]
fn only_one_judgment_can_win_when_operators_race() {
    let f = Fixture::new();
    let data = prepare(&f, "lead-ownership", "v1", "fixed");
    let barrier = Barrier::new(2);
    let record = || {
        let mut cmd = f.command();
        cmd.args([
            "--environment",
            "app",
            "eval",
            "record",
            text(&data["trial"]),
            "--outcome",
            "pass",
            "--source",
            "fixture",
            "--evidence",
            "Scope ownership confirmed.",
        ]);
        barrier.wait();
        Fixture::response(&mut cmd)
    };
    let (a, b) = thread::scope(|scope| {
        let left = scope.spawn(record);
        let right = record();
        (left.join().unwrap(), right)
    });
    assert_ne!(a["ok"], b["ok"]);
    let rejected = if a["ok"] == false { a } else { b };
    assert_eq!(rejected["error"]["code"], "conflict");
}

#[test]
fn a_judgment_requires_evidence_and_one_provenance_reference() {
    let f = Fixture::new();
    let trial = prepare(&f, "deadline", "v1", "simulation");
    let id = text(&trial["trial"]);
    let reject = |options: &[&str]| {
        Fixture::reject(
            f.command()
                .args([
                    "--environment",
                    "app",
                    "eval",
                    "record",
                    id,
                    "--outcome",
                    "pass",
                ])
                .args(options),
        )
    };
    assert_eq!(
        reject(&["--evidence", "Observed"])["code"],
        "invalid_arguments"
    );
    assert_eq!(
        reject(&[
            "--evidence",
            "Observed",
            "--source",
            "fixture",
            "--session",
            "s-123"
        ])["code"],
        "invalid_arguments"
    );
    assert_eq!(
        reject(&["--evidence", "  ", "--source", "fixture"])["code"],
        "invalid_evaluation"
    );
    assert!(eval(&f, &["show", id]).get("result").is_none());
}

#[test]
fn work_scoped_trials_accept_only_matching_session_references() {
    let f = Fixture::new();
    let scoped = || {
        let mut cmd = f.command();
        cmd.args(["--environment", "app", "--work", "feature"]);
        cmd
    };
    let linked = Fixture::execute(scoped().args([
        "session",
        "link",
        "--host",
        "example",
        "--native-id",
        "t-432",
    ]));
    let other = f.call(&[
        "--environment",
        "app",
        "session",
        "link",
        "--host",
        "example",
        "--native-id",
        "t-555",
    ]);
    let trial = Fixture::execute(scoped().args([
        "eval",
        "prepare",
        "permission",
        "--variant",
        "v1",
        "--conditions",
        "lab",
    ]));
    let id = text(&trial["trial"]);
    assert_eq!(
        f.error(&["--environment", "app", "eval", "show", id])["code"],
        "not_found"
    );
    let save = [
        "eval",
        "record",
        id,
        "--outcome",
        "pass",
        "--evidence",
        "Asked for permission.",
        "--session",
    ];
    let rejected = Fixture::reject(scoped().args(save).arg(text(&other["session"]["id"])));
    assert_eq!(rejected["code"], "not_found");
    let session = text(&linked["session"]["id"]);
    let saved = Fixture::execute(scoped().args(save).arg(session));
    assert_eq!(saved["result"]["session"], session);
    assert_eq!(eval(&f, &["list"])["items"], json!([]));
}

#[test]
fn malformed_and_out_of_scope_inputs_do_not_create_trials() {
    let f = Fixture::new();
    let reject = |case: &str, conditions: &str| {
        f.error(&[
            "--environment",
            "app",
            "eval",
            "prepare",
            case,
            "--variant",
            "v1",
            "--conditions",
            conditions,
        ])
    };
    assert_eq!(reject("../permission", "lab")["code"], "invalid_id");
    assert_eq!(reject("permission", " ")["code"], "invalid_evaluation");
    let path = "environments/app/evaluations/cases/incomplete.md";
    f.call(&[
        "record",
        "write",
        path,
        "--text",
        "# Missing\n## Scenario\nTest",
    ]);
    assert_eq!(reject("incomplete", "lab")["code"], "invalid_case");
    assert_eq!(eval(&f, &["list"])["items"], json!([]));
    symlink(&f.root, f.root.join("environments/app/evaluations/trials")).unwrap();
    assert_eq!(reject("permission", "lab")["code"], "invalid_path");
}

#[test]
fn a_finding_is_a_candidate_until_reviewed_and_linked_to_knowledge() {
    let f = Fixture::new();
    f.call(&[
        "record",
        "write",
        "environments/app/evaluations/cases/trace-check.md",
        "--text",
        "# Trace\n## Source\nprivate-source\n## Scenario\nprivate-task\n## Criteria\nprivate-rubric",
    ]);
    let original = prepare(&f, "trace-check", "direct", "same tools");
    let id = text(&original["trial"]);
    let repeat = eval(&f, &["repeat", id, "--variant", "delegated"]);
    let other = text(&repeat["trial"]);
    let capture = |category: &str| {
        let mut cmd = f.command();
        cmd.args([
            "--environment",
            "app",
            "eval",
            "capture",
            category,
            "--trial",
            id,
            "--trial",
            other,
            "--text",
            "Check whether the owner has enough context before delegating.",
        ]);
        cmd
    };
    observe(&f, &original, "pass");
    assert_eq!(
        Fixture::reject(&mut capture("trace-check"))["code"],
        "invalid_evaluation"
    );
    observe(&f, &repeat, "fail");
    assert_eq!(
        Fixture::reject(&mut capture("unrelated"))["code"],
        "invalid_evaluation"
    );
    let comparison = eval(&f, &["compare", "direct", "delegated"]);
    let delta = &comparison["items"][0]["delta"];
    assert_eq!(delta["observed_regression"], true);
    assert_eq!(delta["pass_rate"], -1.);
    assert!(delta["cost_per_pass_usd"].is_null());

    let note = Fixture::execute(&mut capture("trace-check"));
    let record = f.call(&["record", "read", text(&note["path"])]);
    let content = text(&record["content"]);
    assert!(content.contains(id) && content.contains(other));
    assert!(!content.contains("private-") && !content.contains("Observed a native call."));
    let read = || eval(&f, &["evidence", "trace-check", "--brief"]);
    let evidence = read();
    assert_eq!(evidence["knowledge"]["items"], json!([]));
    assert!(
        evidence["items"][0]["performance"]
            .get("execution")
            .is_none()
    );
    assert!(
        items(&evidence["items"])
            .iter()
            .any(|row| row["recent_trials"] == json!([id]))
    );
    let results = f.call(&[
        "--environment",
        "app",
        "memory",
        "search",
        "--captures",
        "--query",
        "strategy[trace-check]",
    ]);
    assert_eq!(results["items"][0]["path"], note["path"]);

    let knowledge = f.call(&[
        "--environment",
        "app",
        "memory",
        "put",
        "trace",
        "--text",
        "# Working with traces\n\nstrategy[trace-check] Check the input boundary first.",
    ]);
    assert_eq!(read()["knowledge"]["items"][0]["path"], knowledge["path"]);
    let other_task = eval(&f, &["evidence", "trace"]);
    assert_eq!(other_task["knowledge"]["items"], json!([]));
    assert_eq!(other_task["items"], json!([]));
}

#[test]
fn repeated_evidence_is_scoped_and_categories_do_not_pool() {
    let f = Fixture::new();
    let case = "native-routing";
    let first = prepare(&f, case, "direct", "same host");
    observe(&f, &first, "pass");
    let second = eval(
        &f,
        &[
            "prepare",
            case,
            "--category",
            "review",
            "--variant",
            "agent",
            "--conditions",
            "same host",
        ],
    );
    observe(&f, &second, "pass");
    let report = eval(&f, &["compare", "direct", "agent"]);
    let rows = items(&report["items"]);
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|r| r["comparable"] == false && r["delta"]["observed_regression"].is_null())
    );
    assert_eq!(
        f.error(&["--environment", "app", "eval", "evidence", "../review"])["code"],
        "invalid_id"
    );
    let before = eval(&f, &["show", text(&first["trial"])]);
    assert!(before.get("category").is_none());
    assert_eq!(
        eval(&f, &["evidence", case])["items"][0]["variant"],
        "direct"
    );
}

#[cfg(feature = "fixtures")]
#[test]
fn managed_evidence_freezes_the_graph_and_charges_evaluation_separately() {
    let f = Fixture::new();
    f.limits(json!({"seconds":60,"attempt_seconds":12,"max_attempts":11}));
    let trial = prepare(&f, "lead-ownership", "tree", "inert graph");
    let id = text(&trial["trial"]);
    let run = f.start("assign");
    let judge = f.start_with("reply", &["--ephemeral"]);
    let record = |sources: &[&str]| {
        let mut cmd = f.command();
        cmd.args([
            "--environment",
            "app",
            "eval",
            "record",
            id,
            "--evidence",
            "Observed fixture decisions.",
            "--outcome",
            "pass",
            "--run",
            &run,
        ])
        .args(sources);
        cmd
    };
    assert_eq!(Fixture::reject(&mut record(&[]))["code"], "invalid_state");
    let accept = |key: &str| {
        let state = f.wait_for(key, 30, |s| s["state"] == "waiting");
        f.call(&[
            "run",
            "decide",
            key,
            "--event",
            "accept",
            "--revision",
            &state["revision"].to_string(),
            "--reason",
            "Confirmed the evidence.",
        ]);
        state
    };
    let owner = accept(&run);
    accept(&judge);
    let session = text(&owner["attempts"][0]["session_id"]);
    f.call(&[
        "--environment",
        "app",
        "telemetry",
        "record",
        session,
        "--event-id",
        "duplicate",
        "--cost-usd",
        "99",
    ]);
    let duplicate = format!("{session}/duplicate");
    assert_eq!(
        Fixture::reject(&mut record(&["--turn", &duplicate]))["code"],
        "conflict"
    );
    assert_eq!(
        Fixture::reject(&mut record(&["--evaluation-run", &run]))["code"],
        "conflict"
    );
    Fixture::execute(&mut record(&["--evaluation-run", &judge]));
    let evidence = || eval(&f, &["evidence", "lead-ownership"]);
    let report = evidence();
    let metrics = &report["items"][0]["performance"];
    assert_eq!(metrics["strategies"]["graph"], 1);
    assert_eq!(metrics["corrections"]["total"], 1);
    assert_eq!(metrics["retries"]["total"], 0);
    assert_eq!(metrics["execution"]["count"], 11);
    assert_eq!(
        metrics["execution"]["cost_usd"],
        json!({"total":2.5,"samples":10})
    );
    assert_eq!(
        metrics["evaluation"]["cost_usd"],
        json!({"total":0.25,"samples":1})
    );
    assert_eq!(metrics["coordination"]["count"], 7);
    // One optional leaf failed with no usage. The observed subtotal is a lower bound.
    assert!(
        metrics["cost_per_pass_usd"].is_null() && metrics["with_evaluation_per_pass_usd"].is_null()
    );
    let frozen = eval(&f, &["show", id]);
    let observations = &frozen["result"]["measurements"]["observations"];
    assert_eq!(items(observations).len(), 12);
    assert!(
        !observations
            .to_string()
            .contains("Fixture result verified.")
    );
    let db = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    let elapsed: f64 = db
        .query_row(
            "SELECT (d.created-r.created)*1000 FROM runs r JOIN decisions d ON d.run_id=r.id
         WHERE r.id=? AND d.event='accept'",
            [&run],
            |r| r.get(0),
        )
        .unwrap();
    assert!((metrics["mean_pass_elapsed_ms"].as_f64().unwrap() - elapsed).abs() < 0.001);
    db.execute("UPDATE attempts SET usage_json='{}' WHERE run_id=?", [&run])
        .unwrap();
    assert_eq!(evidence(), report);
}

#[cfg(feature = "fixtures")]
#[test]
fn a_linked_managed_session_cannot_supply_an_independent_native_repeat() {
    let f = Fixture::new();
    let run = f.start("reply");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    f.call(&[
        "run",
        "decide",
        &run,
        "--event",
        "accept",
        "--revision",
        &state["revision"].to_string(),
        "--reason",
        "Verified.",
    ]);
    let session = text(&state["attempts"][0]["session_id"]);
    f.call(&[
        "--environment",
        "app",
        "telemetry",
        "record",
        session,
        "--event-id",
        "same-work",
        "--cost-usd",
        "0.25",
    ]);
    let turn = format!("{session}/same-work");
    let managed = ["--run", run.as_str()];
    let native = ["--turn", turn.as_str()];
    for (conditions, first, second) in [
        ("managed first", managed, native),
        ("native first", native, managed),
    ] {
        let a = prepare(&f, "native-routing", "first", conditions);
        let b = eval(&f, &["repeat", text(&a["trial"]), "--variant", "second"]);
        let record = |trial: &Value, args: [&str; 2]| {
            let mut cmd = f.command();
            cmd.args([
                "--environment",
                "app",
                "eval",
                "record",
                text(&trial["trial"]),
                "--outcome",
                "pass",
                "--evidence",
                "The same observed decision.",
            ])
            .args(args);
            cmd
        };
        Fixture::execute(&mut record(&a, first));
        assert_eq!(Fixture::reject(&mut record(&b, second))["code"], "conflict");
        assert!(eval(&f, &["show", text(&b["trial"])])["result"].is_null());
    }
}

#[cfg(feature = "fixtures")]
#[test]
fn scoped_managed_sources_cannot_cross_work_or_repeat_in_a_race() {
    let f = Fixture::new();
    let run = f.start("reply");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    f.call(&[
        "run",
        "decide",
        &run,
        "--event",
        "accept",
        "--revision",
        &state["revision"].to_string(),
        "--reason",
        "Verified.",
    ]);
    f.call(&[
        "--environment",
        "app",
        "work",
        "create",
        "other",
        "--title",
        "Other",
        "--purpose",
        "Independent work.",
    ]);
    let record = |scope: &str| {
        let mut cmd = f.command();
        cmd.args(["--environment", "app", "--work", scope, "eval"]);
        let trial = Fixture::execute(cmd.args([
            "prepare",
            "native-routing",
            "--variant",
            "one",
            "--conditions",
            "fixed",
        ]));
        let mut save = f.command();
        save.args([
            "--environment",
            "app",
            "--work",
            scope,
            "eval",
            "record",
            text(&trial["trial"]),
            "--run",
            &run,
            "--evidence",
            "Observed.",
            "--outcome",
            "pass",
        ]);
        save
    };
    assert_eq!(Fixture::reject(&mut record("other"))["code"], "not_found");
    let mut a = record("feature");
    let mut b = record("feature");
    let (a, b) = thread::scope(|scope| {
        let first = scope.spawn(|| Fixture::response(&mut a));
        let other = Fixture::response(&mut b);
        (first.join().unwrap(), other)
    });
    assert_ne!(a["ok"], b["ok"]);
    let report = f.call(&[
        "--environment",
        "app",
        "--work",
        "feature",
        "eval",
        "evidence",
        "native-routing",
    ]);
    let row = &report["items"][0];
    assert_eq!(row["performance"]["strategies"]["direct"], 1);
    assert_eq!(row["performance"]["cost_per_pass_usd"], 0.25);
    assert_eq!(row["quality"]["pending"], 1);
}
