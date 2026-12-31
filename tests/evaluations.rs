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
    let catalog = eval(&f, &["cases"]);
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
