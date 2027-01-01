//! Operator corrections stay at the managed ownership boundary.
#![cfg(feature = "fixtures")]

mod common;
use common::{Fixture, items, text};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;

#[test]
fn operator_can_correct_the_task_entry_with_the_last_available_launch() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":2}));
    let run = f.start_with("echo-brief", &["--read-only"]);
    let before = f.wait(&run, |s| s["state"] == "waiting");
    let entry = &before["participants"][0];
    let id = text(&entry["id"]);
    assert_eq!(id, format!("{run}.task.worker"));
    let reason = "Check the updated acceptance criterion.";
    f.call(&["run", "revise", &run, id, "--reason", reason]);
    let after = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(items(&after["attempts"]).len(), 2);
    assert_eq!(after["participants"][0]["read_only"], true);
    assert_eq!(after["participants"][0]["selection"], entry["selection"]);
    assert_eq!(after["budget"]["remaining_launches"], 0);
    let result = f.call(&["run", "result", &run, id]);
    assert!(text(&result["content"]).contains(reason));
}

#[test]
fn a_legacy_task_entry_keeps_its_identity_and_can_return_as_a_lead() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":4}));
    let run = f.start("echo-brief");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    let id = text(&state["participants"][0]["id"]);
    // Before the role change the task entry was stored as a worker.
    let conn = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    conn.execute("UPDATE participants SET role='worker' WHERE id=?", [id])
        .unwrap();
    f.call(&[
        "run",
        "revise",
        &run,
        id,
        "--reason",
        "Review the remaining work.",
    ]);
    let returned = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(returned["participants"][0]["id"], id);
    assert_eq!(returned["participants"][0]["role"], "worker");
    let result = f.call(&["run", "result", &run, id]);
    let prompt = text(&result["content"]);
    assert!(prompt.contains("role lead") && prompt.contains("run spawn"));
    assert_eq!(returned["unread_messages"], 2);
}

fn create_workflow(f: &Fixture) {
    // Even a workflow node named task.worker is a leaf.
    let mut definition = f.call(&[
        "--environment",
        "app",
        "--work",
        "feature",
        "workflow",
        "template",
        "--mode",
        "develop",
        "--module",
        "task",
        "--resource",
        "source",
    ])["definition"]
        .take();
    let selection = json!({"provider":"codex","model":"fixture-model","effort":"medium","reason":"Verify the workflow ownership boundary."});
    definition["integration"]["selection"] = selection.clone();
    let nodes = &mut definition["modules"][0]["nodes"];
    nodes["coordinator"]["selection"] = selection.clone();
    nodes["worker"]["selection"] = selection;
    f.call(&[
        "--environment",
        "app",
        "--work",
        "feature",
        "workflow",
        "create",
        "develop",
        "--file",
        &f.file("develop.json", definition),
    ]);
}

#[test]
fn operator_must_return_work_to_the_yielded_coordinator() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":5}));
    create_workflow(&f);
    let run = f.start_with("echo-brief", &["--workflow", "develop"]);
    let before = f.wait(&run, |s| s["state"] == "waiting");
    let lead = format!("{run}.task.coordinator");
    let leaf = format!("{run}.task.worker");
    let reason = "Verify the new constraint.";
    for event in ["delegate", "request_changes"] {
        let error = f.error(&[
            "run",
            "decide",
            &run,
            "--participant",
            &lead,
            "--event",
            event,
            "--to",
            &leaf,
            "--reason",
            reason,
            "--revision",
            &before["revision"].to_string(),
        ]);
        assert_eq!(error["code"], "scope_denied", "{error}");
    }
    for action in ["revise", "retry"] {
        let error = f.error(&["run", action, &run, &leaf, "--reason", reason]);
        assert_eq!(error["code"], "scope_denied", "{error}");
    }
    assert_eq!(
        f.error(&["message", "send", &run, "--to", &leaf, "--text", reason])["code"],
        "scope_denied"
    );
    f.call(&["run", "revise", &run, &lead, "--reason", reason]);
    let after = f.wait(&run, |s| s["state"] == "waiting");
    let attempts = items(&after["attempts"]);
    assert_eq!(attempts.len(), 2);
    assert!(attempts.iter().all(|a| a["participant_id"] == lead));
    let result = f.call(&["run", "result", &run, &lead]);
    assert!(text(&result["content"]).contains(reason));
    // The last three launches must cover the worker, coordinator and integration.
    let denied = f.error(&["run", "revise", &run, &lead, "--reason", reason]);
    assert_eq!(denied["code"], "budget_exhausted", "{denied}");
    assert_eq!(
        f.call(&["run", "status", &run])["revision"],
        after["revision"]
    );
    let tokens: Value = serde_json::from_slice(
        &fs::read(f.root.join(".runtime").join(&run).join("credentials.json")).unwrap(),
    )
    .unwrap();
    Fixture::execute(
        f.command()
            .env("HARNESS_RUN", &run)
            .env("HARNESS_ACTOR", &lead)
            .env("HARNESS_ACTOR_TOKEN", text(&tokens[&lead]))
            .args([
                "run",
                "decide",
                &run,
                "--event",
                "delegate",
                "--to",
                &leaf,
                "--reason",
                reason,
                "--revision",
                &after["revision"].to_string(),
            ]),
    );
    let assigned = f.wait(&run, |s| s["state"] == "waiting");
    assert!(
        items(&assigned["attempts"])
            .iter()
            .any(|a| a["participant_id"] == leaf && a["state"] == "complete")
    );
}

#[test]
fn operator_retry_preserves_the_original_ceiling() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":3, "max_retries":1}));
    let run = f.start("fail");
    let before = f.wait(&run, |s| s["state"] == "waiting");
    let id = text(&before["participants"][0]["id"]);
    let retry = [
        "run",
        "retry",
        &run,
        id,
        "--reason",
        "Retry after checking the failure.",
    ];
    f.call(&retry);
    let after = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(after["budget"]["remaining_launches"], 1);
    assert_eq!(after["budget"]["remaining_retries"], 0);
    assert_eq!(f.error(&retry)["code"], "budget_exhausted");
    assert_eq!(
        f.call(&["run", "status", &run])["revision"],
        after["revision"]
    );
}

#[test]
fn resumed_workflow_worker_can_retry_only_its_persisted_assignment() {
    let f = Fixture::new();
    f.limits(json!({"max_attempts":18,"attempt_seconds":5,"seconds":45}));
    create_workflow(&f);
    let run = f.start_with("graph-resume", &["--workflow", "develop"]);
    let worker = format!("{run}.task.worker");
    let child = format!("{run}.helper.legacy");
    let started = f.project.join("worker-started");
    f.wait(&run, |_| started.exists());

    // Reproduce a pre-upgrade assignment pending when the worker was stopped.
    let db = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    let path = f.root.join(".runtime").join(&run).join("credentials.json");
    let mut tokens: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let secret = "fixture-helper-token";
    tokens[&child] = json!(secret);
    fs::write(path, tokens.to_string()).unwrap();
    db.execute("INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt,parent_id)
        SELECT ?,run_id,module,'helper',profile_json,context_json,cwd,'ready',?,'Check the integrated result.',id
        FROM participants WHERE id=?", rusqlite::params![child, format!("{:x}", Sha256::digest(secret)), worker]).unwrap();
    f.call(&["run", "stop", &run]);
    fs::remove_file(&started).unwrap();
    f.wait(&run, |_| {
        db.query_row(
            "SELECT supervisor_pid IS NULL FROM runs WHERE id=?",
            [&run],
            |row| row.get(0),
        )
        .unwrap()
    });
    f.call(&[
        "run",
        "resume",
        &run,
        "--reason",
        "Reconcile the interrupted assignment.",
    ]);
    let resumed = f.wait(&run, |_| started.exists());
    assert!(
        items(&resumed["participants"])
            .iter()
            .any(|p| p["id"] == child && p["state"] == "interrupted")
    );
    let as_worker = |args: &[&str]| {
        Fixture::response(
            f.command()
                .env("HARNESS_RUN", &run)
                .env("HARNESS_ACTOR", &worker)
                .env("HARNESS_ACTOR_TOKEN", text(&tokens[&worker]))
                .args(args),
        )
    };
    let denied = as_worker(&[
        "run",
        "spawn",
        &run,
        "--provider",
        "codex",
        "--model",
        "fixture",
        "--effort",
        "low",
        "--reason",
        "Check one more result.",
        "--text",
        "Verify another assignment.",
    ]);
    assert_eq!(denied["error"]["code"], "scope_denied", "{denied}");
    let unrelated = as_worker(&[
        "run",
        "retry",
        &run,
        &format!("{run}.task.coordinator"),
        "--reason",
        "Attempt to bypass ownership.",
    ]);
    assert_eq!(unrelated["error"]["code"], "scope_denied", "{unrelated}");
    let retry = as_worker(&[
        "run",
        "retry",
        &run,
        &child,
        "--reason",
        "The interrupted work may resume.",
    ]);
    assert_eq!(retry["data"]["state"], "ready", "{retry}");
    fs::write(f.project.join("allow-worker"), "").unwrap();
    let done = f.wait(&run, |s| s["state"] == "accepted");
    assert_eq!(done["budget"]["retries"], 1);
    assert!(
        items(&done["participants"])
            .iter()
            .any(|p| p["id"] == child && p["state"] == "complete")
    );
}

#[test]
fn interim_lead_reuses_one_return_on_either_side_of_child_completion() {
    for finish_first in [false, true] {
        check_interim_spawn(finish_first);
    }
}

fn check_interim_spawn(finish_first: bool) {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::new();
    f.limits(json!({"seconds":45,"attempt_seconds":15,"concurrency":2,"max_attempts":5}));
    let provider = f.base.join("bin/codex");
    fs::remove_file(&provider).unwrap();
    fs::write(
        &provider,
        r#"#!/bin/sh
cat >/dev/null
case "$HARNESS_ACTOR" in
  *.task.worker)
    if [ ! -e root-first ]; then
      touch root-first
      while [ ! -e release-root-first ]; do sleep 0.02; done
    elif [ ! -e root-interim ]; then
      touch root-interim
      while [ ! -e release-root-interim ]; do sleep 0.02; done
    else
      touch root-join
    fi ;;
  *)
    if [ ! -e first-child ]; then
      touch first-child
      while [ ! -e release-first-child ]; do sleep 0.02; done
    else
      touch second-child
    fi ;;
esac
printf '%s\n' '{"type":"item.completed","item":{"type":"agent_message","text":"Fixture complete."}}'
printf '%s\n' '{"type":"turn.completed"}'
"#,
    )
    .unwrap();
    fs::set_permissions(&provider, fs::Permissions::from_mode(0o755)).unwrap();
    let run = f.start("reply");
    let initial = f.wait(&run, |_| f.project.join("root-first").exists());
    let root = text(&initial["participants"][0]["id"]).to_owned();
    let tokens: Value = serde_json::from_slice(
        &fs::read(f.root.join(".runtime").join(&run).join("credentials.json")).unwrap(),
    )
    .unwrap();
    let spawn = |title: &str| {
        Fixture::execute(
            f.command()
                .env("HARNESS_RUN", &run)
                .env("HARNESS_ACTOR", &root)
                .env("HARNESS_ACTOR_TOKEN", text(&tokens[&root]))
                .args([
                    "run",
                    "spawn",
                    &run,
                    "--provider",
                    "codex",
                    "--model",
                    "fixture-model",
                    "--effort",
                    "low",
                    "--reason",
                    "Check the result.",
                    "--title",
                    title,
                    "--text",
                    "Perform the check.",
                ]),
        )
    };
    let first = spawn("first");
    fs::write(f.project.join("release-root-first"), "").unwrap();
    f.wait(&run, |_| f.project.join("first-child").exists());
    f.call(&[
        "message",
        "send",
        &run,
        "--to",
        &root,
        "--text",
        "Check progress.",
    ]);
    f.wait(&run, |_| f.project.join("root-interim").exists());
    let db = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    let next_state = || -> Option<String> {
        db.query_row(
            "SELECT next_state FROM participants WHERE id=?",
            [&root],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(next_state().as_deref(), Some("waiting"));
    let finish = || {
        fs::write(f.project.join("release-first-child"), "").unwrap();
        f.wait(&run, |s| {
            items(&s["participants"])
                .iter()
                .any(|p| p["id"] == first["participant"] && p["state"] == "complete")
        });
    };
    if finish_first {
        finish();
        assert_eq!(next_state().as_deref(), Some("ready"));
    }
    let second = spawn("second");
    if !finish_first {
        finish();
    }
    assert_eq!(next_state().as_deref(), Some("waiting"));
    fs::write(f.project.join("release-root-interim"), "").unwrap();
    let done = f.wait(&run, |s| s["state"] == "waiting");
    assert!(f.project.join("second-child").exists());
    assert!(f.project.join("root-join").exists());
    assert_eq!(items(&done["attempts"]).len(), 5, "{done}");
    assert!(
        items(&done["attempts"])
            .iter()
            .all(|a| a["state"] == "complete"),
        "{done}"
    );
    assert_eq!(done["attempts"][4]["participant_id"], root);
    assert_eq!(
        items(&done["attempts"])
            .iter()
            .filter(|a| a["participant_id"] == root)
            .count(),
        3
    );
    assert!(
        items(&done["participants"])
            .iter()
            .any(|p| p["id"] == second["participant"] && p["state"] == "complete"),
        "{done}"
    );
    assert_eq!(done["budget"]["remaining_launches"], 0);
}
