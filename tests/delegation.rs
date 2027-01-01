//! Managed delegation through the public CLI and deterministic native stand-ins.
#![cfg(feature = "fixtures")]

mod common;
use common::{Fixture, items, text};
use serde_json::json;
use std::fs;

#[test]
fn a_direct_assignment_preserves_free_form_input_and_routes_replies_in_english() {
    let f = Fixture::new();
    let brief = "Verifique `ação/ui.rs`.\n\n## Texto\nMantenha “Pão de açúcar” em português.";
    let run = f.start_with(
        "echo-brief",
        &["--text", brief, "--autonomous", "--read-only"],
    );
    let state = f.wait(&run, |s| s["state"] == "waiting");
    let worker = text(&state["participants"][0]["id"]);
    let reply = f.call(&["run", "result", &run, worker]);
    let prompt = text(&reply["content"]);
    assert_eq!(prompt.matches(brief).count(), 1);
    assert!(
        prompt
            .lines()
            .any(|line| line.contains("English") && line.contains("operator"))
    );
    assert!(
        prompt
            .lines()
            .any(|line| line.contains(worker) && line.contains("read-only"))
    );
    assert!(!prompt.contains("run spawn"));
}

#[test]
fn deadline_notice_yields_checkpoint_and_stays_with_its_attempt() {
    let f = Fixture::new();
    f.limits(json!({"attempt_seconds":6,"max_attempts":2}));
    let run = f.start("cooperate");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    let attempts = items(&state["attempts"]);
    assert_eq!(attempts.len(), 1);
    let a = &attempts[0];
    assert_eq!(a["state"], "complete", "{state}");
    assert!(a["warned_at"].as_f64().unwrap() < a["ended"].as_f64().unwrap());
    assert!(
        fs::read_to_string(f.project.join("checkpoint"))
            .unwrap()
            .contains(text(&a["id"]))
    );
    f.call(&[
        "run",
        "resume",
        &run,
        "--reason",
        "Continue from checkpoint.",
    ]);
    let resumed = f.wait(&run, |s| s["state"] == "waiting");
    let attempts = items(&resumed["attempts"]);
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().all(|a| a["state"] == "complete"));
    assert!(attempts[1]["warned_at"].is_null());
}

#[test]
fn nested_owners_share_results_and_return_for_synthesis() {
    let f = Fixture::new();
    f.limits(json!({"seconds":60,"attempt_seconds":10,"max_attempts":11}));
    let run = f.start("assign");
    let state = f.wait_for(&run, 30, |s| s["state"] == "waiting");
    let attempts = items(&state["attempts"]);
    assert_eq!(attempts.len(), 11, "{state}");
    assert_eq!(state["budget"]["remaining_launches"], 0);
    assert_eq!(state["budget"]["retries"], 0);
    let job = |title: &str| {
        items(&state["participants"])
            .iter()
            .find(|p| p["title"] == title)
            .unwrap()
    };
    assert_eq!(job("extra")["state"], "dismissed");
    let lead = job("analysis");
    assert_eq!(lead["role"], "lead");
    assert_eq!(job("compare")["after"], json!([job("inspect")["id"]]));
    assert!(f.project.join("lead-revised").exists());
    let handoff = attempts
        .iter()
        .find(|a| a["participant_id"] == lead["id"])
        .unwrap();
    let session = f.call(&[
        "--environment",
        "app",
        "session",
        "show",
        text(&handoff["session_id"]),
    ]);
    assert_eq!(session["parent"], attempts[0]["session_id"]);
    assert_eq!(items(&session["children"]).len(), 2);
    for title in ["inspect", "verify", "compare"] {
        let p = job(title);
        assert_eq!(p["parent_id"], lead["id"]);
        assert_eq!(p["selection"]["effort"], "low");
        assert_eq!(p["read_only"], true);
    }
    assert!(!f.root.join("environments/app/memory/probe.md").exists());
    let errors = attempts
        .iter()
        .filter(|a| a["state"] != "complete")
        .map(|a| &a["exit_code"])
        .collect::<Vec<_>>();
    assert_eq!(errors, [&json!(7)]);
    let denied = f.error(&[
        "run",
        "revise",
        &run,
        text(&job("inspect")["id"]),
        "--reason",
        "Skip the owner.",
    ]);
    assert_eq!(denied["code"], "scope_denied");
    f.call(&[
        "run",
        "decide",
        &run,
        "--event",
        "accept",
        "--revision",
        &state["revision"].to_string(),
        "--reason",
        "The required evidence is complete.",
    ]);
}

#[test]
fn no_launch_without_capacity_to_return_to_owner() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":2}));
    let run = f.start("assign-limit");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(items(&state["participants"]).len(), 1);
    assert_eq!(state["participants"][0]["state"], "complete", "{state}");
    assert_eq!(state["budget"]["remaining_launches"], 1);
}

#[test]
fn explicit_input_stays_fixed_when_both_assignments_are_revised() {
    let f = Fixture::new();
    f.limits(json!({"seconds":45,"attempt_seconds":8}));
    let run = f.start("assign-input");
    let state = f.wait_for(&run, 25, |s| s["state"] == "waiting");
    let attempts = items(&state["attempts"]);
    assert_eq!(attempts.len(), 9, "{state}");
    assert!(attempts.iter().all(|a| a["state"] == "complete"), "{state}");
    let helper = text(&attempts[1]["participant_id"]);
    let denied = f.error(&[
        "run",
        "revise",
        &run,
        helper,
        "--reason",
        "Bypass the lead.",
    ]);
    assert_eq!(denied["code"], "scope_denied");
    assert_eq!(
        fs::read_to_string(f.project.join("original-attempt")).unwrap(),
        attempts[1]["id"]
    );
}

#[test]
fn retry_ceiling_cannot_be_waived_by_dismissing_required_work() {
    let f = Fixture::new();
    f.limits(json!({"max_retries":0,"max_attempts":6,"concurrency":1}));
    let run = f.start("assign-retry");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(state["budget"]["remaining_retries"], 0);
    let codes = items(&state["attempts"])
        .iter()
        .map(|a| a["exit_code"].as_i64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(codes, [0, 7, 0]);
    let participants = items(&state["participants"]);
    assert_eq!(participants.len(), 2);
    let helper = participants.iter().find(|p| p["role"] == "helper").unwrap();
    let denied = f.error(&[
        "run",
        "retry",
        &run,
        text(&helper["id"]),
        "--reason",
        "Bypass the lead.",
    ]);
    assert_eq!(denied["code"], "scope_denied");
    assert!(
        participants.iter().all(|p| p["state"] == "failed"),
        "{state}"
    );
    let error = f.error(&[
        "run",
        "decide",
        &run,
        "--event",
        "accept",
        "--revision",
        &state["revision"].to_string(),
        "--reason",
        "Premature acceptance.",
    ]);
    assert_eq!(error["code"], "invalid_state");
}
