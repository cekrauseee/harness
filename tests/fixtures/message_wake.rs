//! Managed providers for the message-wake integration tests.
use super::{Agent, items, text};
use serde_json::Value;
use std::{
    fs,
    path::Path,
    thread::sleep,
    time::{Duration, Instant},
};

const REPORT: &str = "The first check passed. The second check is still open.";
const RESPONSE: &str = "Proceed with the second check.";
const LEAD_RESULT: &str = "Both delegated checks passed.";

fn wait_for_file(name: &str) {
    let deadline = Instant::now() + Duration::from_secs(12);
    while !Path::new(name).exists() {
        assert!(Instant::now() < deadline, "Timed out waiting for {name}");
        sleep(Duration::from_millis(20));
    }
}

fn inbox(agent: &Agent) -> Value {
    agent.call(&["message", "inbox", &agent.run, "--unread"])
}

fn reply_to_report(agent: &Agent, lead: &Value) {
    assert_eq!(lead["state"], "running");
    let messages = inbox(agent);
    let report = items(&messages["messages"])
        .iter()
        .find(|m| m["sender"] == lead["id"] && !text(&m["id"]).starts_with("m-result-"))
        .expect("Expected the lead's interim report");
    let id = text(&report["id"]);
    assert_eq!(agent.call(&["message", "read", id])["body"], REPORT);
    agent.call(&["message", "ack", id]);
    agent.call(&[
        "message",
        "send",
        &agent.run,
        "--to",
        text(&lead["id"]),
        "--text",
        RESPONSE,
    ]);
}

pub(super) fn run(agent: &Agent) -> String {
    let run = agent.run.as_str();
    let state = agent.call(&["run", "status", run]);
    let participants = items(&state["participants"]);
    let me = participants
        .iter()
        .find(|p| p["id"] == agent.actor)
        .unwrap();
    let turn = items(&state["attempts"])
        .iter()
        .filter(|a| a["participant_id"] == agent.actor)
        .count();
    let first_yield = agent.mode == "message-wake-first-yield";
    let role = if me["parent_id"].is_null() {
        "root"
    } else {
        text(&me["role"])
    };
    match (role, turn) {
        ("root", 1) => {
            if first_yield {
                fs::write("before-first-spawn", "").unwrap();
                wait_for_file("allow-first-spawn");
            }
            agent.spawn("Lead the checks", &["--lead"], None);
            if first_yield {
                wait_for_file("allow-first-yield");
            }
            "Checks delegated.".into()
        }
        ("root", 2 | 3) => {
            let lead = participants
                .iter()
                .find(|p| p["parent_id"] == agent.actor)
                .unwrap();
            if (first_yield && turn == 2) || (!first_yield && turn == 3) {
                // Leave this message unread to exercise one-shot wake behavior.
                let messages = inbox(agent);
                assert_eq!(
                    items(&messages["messages"])
                        .iter()
                        .filter(|m| m["sender"] == "operator")
                        .count(),
                    if first_yield { 2 } else { 1 }
                );
                "Operator message received. Checks are pending.".into()
            } else {
                reply_to_report(agent, lead);
                "Responded to the interim report.".into()
            }
        }
        ("root", 4) => {
            let lead = participants
                .iter()
                .find(|p| p["parent_id"] == agent.actor)
                .unwrap();
            assert_eq!(lead["state"], "complete");
            assert_eq!(
                agent.call(&["run", "result", run, text(&lead["id"])])["content"],
                LEAD_RESULT
            );
            "Joined the completed checks.".into()
        }
        ("lead", 1) => {
            agent.spawn("Perform the first check", &[], None);
            "First check delegated.".into()
        }
        ("lead", 2) => {
            assert!(
                participants
                    .iter()
                    .any(|p| p["parent_id"] == agent.actor && p["state"] == "complete")
            );
            let root = text(&me["parent_id"]);
            agent.call(&["message", "send", run, "--to", root, "--text", REPORT]);
            wait_for_file("allow-lead-completion");
            let messages = inbox(agent);
            let reply = items(&messages["messages"])
                .iter()
                .find(|m| m["sender"] == root)
                .expect("Expected the root's response while the lead was running");
            assert_eq!(
                agent.call(&["message", "read", text(&reply["id"])])["body"],
                RESPONSE
            );
            LEAD_RESULT.into()
        }
        ("helper", 1) => {
            wait_for_file("allow-helper-completion");
            "First check passed.".into()
        }
        (role, turn) => panic!("Unexpected message-wake attempt {turn} for {role}"),
    }
}
