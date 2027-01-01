//! Managed inbox events through the public CLI and inert providers.
#![cfg(feature = "fixtures")]

mod common;
use common::{Fixture, items, text};
use serde_json::{Value, json};
use std::{
    fs,
    thread::sleep,
    time::{Duration, Instant},
};

fn participant<'a>(state: &'a Value, id: &str) -> &'a Value {
    items(&state["participants"])
        .iter()
        .find(|p| p["id"] == id)
        .unwrap()
}

fn attempts<'a>(state: &'a Value, id: &str) -> Vec<&'a Value> {
    items(&state["attempts"])
        .iter()
        .filter(|a| a["participant_id"] == id)
        .collect()
}

fn release(f: &Fixture, gate: &str) {
    fs::write(f.project.join(gate), "").unwrap();
}

fn send_operator(f: &Fixture, run: &str, root: &str, body: &str) -> String {
    let sent = f.call(&["message", "send", run, "--to", root, "--text", body]);
    text(&sent["message"]).to_owned()
}

fn assert_waiting_without_launch(f: &Fixture, run: &str, root: &str, turns: usize) {
    // Keep the child gated across several supervisor cycles.
    let deadline = Instant::now() + Duration::from_millis(400);
    loop {
        let state = f.call(&["run", "status", run]);
        assert_eq!(participant(&state, root)["state"], "waiting", "{state}");
        let root_attempts = attempts(&state, root);
        assert_eq!(root_attempts.len(), turns, "{state}");
        assert!(root_attempts.iter().all(|a| a["state"] == "complete"));
        if Instant::now() >= deadline {
            break;
        }
        sleep(Duration::from_millis(30));
    }
}

fn exercise_message_wake(first_yield: bool) {
    let f = Fixture::new();
    f.limits(json!({"seconds":45,"attempt_seconds":15,"concurrency":2,"max_attempts":9}));
    let run = f.start(if first_yield {
        "message-wake-first-yield"
    } else {
        "message-wake"
    });
    let mut operator_messages = Vec::new();
    if first_yield {
        let before_spawn = f.wait(&run, |_| f.project.join("before-first-spawn").exists());
        let people = items(&before_spawn["participants"]);
        assert_eq!(people.len(), 1, "{before_spawn}");
        assert_eq!(people[0]["state"], "running", "{before_spawn}");
        let root = text(&people[0]["id"]);
        operator_messages.push(send_operator(&f, &run, root, "Keep the first check."));
        release(&f, "allow-first-spawn");
    }
    let assigned = f.wait(&run, |s| items(&s["participants"]).len() >= 2);
    let people = items(&assigned["participants"]);
    let root = text(&people.iter().find(|p| p["parent_id"].is_null()).unwrap()["id"]);
    let lead = text(&people.iter().find(|p| p["parent_id"] == root).unwrap()["id"]);

    if first_yield {
        assert_eq!(participant(&assigned, root)["state"], "running");
        assert_eq!(participant(&assigned, lead)["state"], "ready");
        operator_messages.push(send_operator(&f, &run, root, "Keep the second check too."));
        release(&f, "allow-first-yield");
    }

    let mut turns = if first_yield { 2 } else { 1 };
    f.wait_for(&run, 8, |s| {
        items(&s["participants"])
            .iter()
            .any(|p| p["parent_id"] == lead && p["state"] == "running")
            && participant(s, root)["state"] == "waiting"
            && attempts(s, root).len() >= turns
    });
    let checkpoint = f.call(&["run", "result", &run, lead]);
    assert_eq!(checkpoint["content"], "First check delegated.");
    // The lead's ordinary checkpoint is visible while the root stays waiting.
    assert_waiting_without_launch(&f, &run, root, turns);
    release(&f, "allow-helper-completion");

    turns += 1;
    let interim = f.wait_for(&run, 8, |s| {
        attempts(s, root).len() >= turns && participant(s, root)["state"] == "waiting"
    });
    assert_eq!(participant(&interim, lead)["state"], "running", "{interim}");
    let replies = f.call(&["message", "inbox", &run, "--recipient", lead, "--unread"]);
    assert!(
        items(&replies["messages"])
            .iter()
            .any(|m| m["sender"] == root)
    );
    assert_waiting_without_launch(&f, &run, root, turns);

    if !first_yield {
        operator_messages.push(send_operator(&f, &run, root, "Keep the outstanding check."));
        turns += 1;
        f.wait_for(&run, 8, |s| {
            attempts(s, root).len() >= turns && participant(s, root)["state"] == "waiting"
        });
        assert_waiting_without_launch(&f, &run, root, turns);
    }
    let unread = f.call(&["message", "inbox", &run, "--recipient", root, "--unread"]);
    for id in operator_messages {
        assert!(items(&unread["messages"]).iter().any(|m| m["id"] == id));
    }
    release(&f, "allow-lead-completion");

    let joined = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(participant(&joined, lead)["state"], "complete", "{joined}");
    assert_eq!(participant(&joined, root)["state"], "complete", "{joined}");
    assert_eq!(attempts(&joined, root).len(), 4, "{joined}");
    assert_eq!(attempts(&joined, lead).len(), 2, "{joined}");
    assert!(
        items(&joined["attempts"])
            .iter()
            .all(|a| a["state"] == "complete"),
        "{joined}"
    );
    let result = f.call(&["run", "result", &run, root]);
    assert_eq!(result["content"], "Joined the completed checks.");
}

#[test]
fn a_waiting_root_replies_to_a_live_child_and_then_joins() {
    exercise_message_wake(false);
}

#[test]
fn operator_messages_during_first_yield_coalesce_before_a_live_child_report() {
    exercise_message_wake(true);
}
