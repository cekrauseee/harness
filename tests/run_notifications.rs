//! The event host can start listening before or after a message arrives.
#![cfg(feature = "fixtures")]

mod common;
use common::{Fixture, items, text};
use serde_json::{Value, json};
use std::{
    fs,
    process::Stdio,
    time::{Duration, Instant},
};

#[test]
fn a_background_wait_observes_only_its_own_inbox_without_consuming_messages() {
    let f = Fixture::new();
    f.limits(json!({"attempt_seconds":20}));
    let run = f.start("sleep");
    let initial = f.wait(&run, |_| f.project.join("child.pid").exists());
    let entry = &initial["participants"][0];
    assert_eq!(entry["role"], "lead");
    let lead = text(&entry["id"]);
    let tokens: Value = serde_json::from_slice(
        &fs::read(f.root.join(".runtime").join(&run).join("credentials.json")).unwrap(),
    )
    .unwrap();
    let identity = [
        ("HARNESS_RUN", run.as_str()),
        ("HARNESS_ACTOR", lead),
        ("HARNESS_ACTOR_TOKEN", text(&tokens[lead])),
    ];

    let listen = ["run", "wait", &run, "--unread"];
    let mut listener = f
        .command()
        .args(listen)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let private = f.call(&[
        "message",
        "send",
        &run,
        "--to",
        lead,
        "--text",
        "Private instruction.",
    ]);
    let participant = Fixture::execute(f.command().envs(identity).args(listen));
    assert_eq!(participant["unread_messages"], 1);
    assert!(!participant.to_string().contains("Private instruction."));
    let operator = f.call(&[
        "run",
        "wait",
        &run,
        "--after",
        &initial["revision"].to_string(),
        "--seconds",
        "2",
    ]);
    assert_eq!(operator["unread_messages"], 0);
    assert_ne!(operator["revision"], initial["revision"]);
    assert!(!operator.to_string().contains(text(&private["message"])));
    assert!(listener.try_wait().unwrap().is_none());

    let body = "The first check needs a decision.";
    let sent = Fixture::execute(
        f.command()
            .envs(identity)
            .args(["message", "send", &run, "--to", "operator", "--text", body]),
    );
    let output = listener.wait_with_output().unwrap();
    assert!(output.status.success());
    let event: Value = serde_json::from_slice(&output.stdout).unwrap();
    let status = &event["data"];
    assert_eq!(status["state"], "active");
    assert_eq!(status["attempts"][0]["state"], "running");
    assert_eq!(status["unread_messages"], 1);
    assert!(!event.to_string().contains(body));

    // Even a listener starting at the current revision sees the pending message.
    let late = f.call(&[
        "run",
        "wait",
        &run,
        "--unread",
        "--after",
        &status["revision"].to_string(),
    ]);
    assert_eq!(late["revision"], status["revision"]);
    assert_eq!(late["unread_messages"], 1);
    let inbox = f.call(&["message", "inbox", &run, "--unread"]);
    assert_eq!(items(&inbox["messages"]).len(), 1);
    let header = &inbox["messages"][0];
    assert_eq!(header["id"], sent["message"]);
    assert_eq!(header["sender"], lead);
    for field in ["read_at", "acknowledged", "notified"] {
        assert!(header[field].is_null());
    }

    // Ordinary wait still honors its timeout even with unread mail.
    let start = Instant::now();
    let plain = f.call(&["run", "wait", &run, "--seconds", "0.3"]);
    assert!(start.elapsed() >= Duration::from_millis(300));
    assert_eq!(plain["unread_messages"], 1);
    let read = f.call(&["message", "read", text(&header["id"])]);
    assert_eq!(read["body"], body);
    assert_eq!(f.call(&["run", "status", &run])["unread_messages"], 0);
    assert_eq!(
        Fixture::execute(f.command().envs(identity).args(["run", "status", &run]))["unread_messages"],
        1
    );
    assert_eq!(
        Fixture::reject(f.command().envs(identity).args([
            "run",
            "wait",
            "another-run",
            "--unread"
        ]))["code"],
        "scope_denied"
    );
    f.call(&["run", "stop", &run]);
    assert_eq!(f.call(&listen)["state"], "cancelled");
}

#[test]
fn unread_wait_preserves_explicit_limits_and_handles_an_expired_supervisor() {
    let f = Fixture::new();
    let run = f.start("reply");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(state["unread_messages"], 1);
    assert_eq!(
        f.error(&["run", "wait", &run, "--unread", "--seconds", "61"])["code"],
        "invalid_wait"
    );
    assert_eq!(
        f.call(&["run", "wait", &run, "--unread", "--seconds", "0"])["state"],
        "waiting"
    );
    let conn = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    // A stale active execution can have no supervisor left to publish expiry.
    conn.execute("INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
        VALUES('r-stale','app','task','active',1,2,'{}','{}','fixture')", []).unwrap();
    let stale = f.call(&["run", "wait", "r-stale", "--unread", "--seconds", "2"]);
    assert_eq!(stale["state"], "active");
    assert_eq!(stale["unread_messages"], 0);
    assert_eq!(stale["budget"]["remaining_seconds"], 0);
}
