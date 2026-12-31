//! Exercise native references and scoped measurements through the actual CLI.

mod common;

use common::{Fixture, items, text};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::process::Stdio;

fn app(f: &Fixture, args: &[&str]) -> Value {
    Fixture::execute(f.command().args(["--environment", "app"]).args(args))
}

fn denied(f: &Fixture, args: &[&str], code: &str) {
    let error = Fixture::reject(f.command().args(["--environment", "app"]).args(args));
    assert_eq!(error["code"], code, "{error}");
}

fn hook(f: &Fixture, payload: &Value, scope: &[(&str, &str)]) -> Value {
    let mut child = f
        .raw()
        .args(["hook", "--host", "claude"])
        .envs(scope.iter().copied())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    serde_json::to_writer(child.stdin.take().unwrap(), payload).unwrap();
    let result = child.wait_with_output().unwrap();
    assert!(
        result.status.success() && result.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    serde_json::from_slice(&result.stdout).unwrap()
}

#[test]
fn references_are_idempotent_and_scoped_by_machine_host_and_work() {
    let f = Fixture::new();
    f.call(&["environment", "ensure", "other"]);
    let args = [
        "--work",
        "feature",
        "session",
        "link",
        "--host",
        "any",
        "--native-id",
        "thread.4",
    ];
    let first = app(&f, &args);
    let id = text(&first["session"]["id"]);
    assert_eq!(
        app(&f, &args),
        json!({"created":false,"session":first["session"]})
    );
    let link = &args[2..];
    let other =
        |args: &[&str]| Fixture::reject(f.command().args(["--environment", "other"]).args(args));
    assert_eq!(other(link)["code"], "conflict");
    assert_eq!(other(&["session", "show", id])["code"], "not_found");
    assert_eq!(
        other(&["telemetry", "record", id, "--tool", "read"])["code"],
        "not_found"
    );
    let remote = app(&f, &[link, &["--machine", "remote"]].concat());
    denied(
        &f,
        &[
            "--work",
            "feature",
            "telemetry",
            "summary",
            "--session",
            text(&remote["session"]["id"]),
        ],
        "not_found",
    );
    app(
        &f,
        &[
            "session",
            "link",
            "--host",
            "codex",
            "--native-id",
            "thread.4",
        ],
    );
    assert_eq!(items(&app(&f, &["session", "list"])["items"]).len(), 3);
    assert_eq!(
        app(&f, &["session", "list", "--limit", "2"])["next_offset"],
        2
    );
    assert_eq!(
        app(&f, &["--work", "feature", "session", "list"])["items"],
        json!([first["session"]])
    );
    assert_eq!(app(&f, &["session", "show", id])["attempts"], json!([]));
}

#[test]
fn native_delegation_and_model_measurements_need_no_managed_run() {
    let f = Fixture::new();
    let link = &["session", "link", "--host", "other", "--native-id"][..];
    let create = |args: &[&str]| text(&app(&f, &[link, args].concat())["session"]["id"]).to_owned();
    let root = create(&["parent"]);
    let lead = create(&["lead", "--parent", &root]);
    let leaf = create(&["leaf"]);
    for _ in 0..2 {
        assert_eq!(create(&["leaf", "--parent", &lead]), leaf);
    }
    denied(
        &f,
        &[link, &["parent", "--parent", &leaf]].concat(),
        "invalid_parent",
    );
    denied(
        &f,
        &[link, &["leaf", "--parent", &root]].concat(),
        "conflict",
    );
    denied(
        &f,
        &[
            &["--work", "feature"][..],
            link,
            &["wrong", "--parent", &root],
        ]
        .concat(),
        "not_found",
    );
    assert_eq!(items(&app(&f, &["session", "list"])["items"]).len(), 3);
    let show = app(&f, &["session", "show", &lead]);
    assert_eq!(show["parent"], root);
    assert_eq!(show["children"], json!([leaf]));
    assert_eq!(app(&f, &["run", "list"])["runs"], json!([]));
    let record = &[
        "telemetry",
        "record",
        &leaf,
        "--event-id",
        "turn",
        "--model",
        "other/model",
        "--output-tokens",
        "23",
    ][..];
    app(&f, &[record, &["--effort", "light"]].concat());
    denied(&f, &[record, &["--effort", "deep"]].concat(), "conflict");
    let summary = app(&f, &["telemetry", "summary"]);
    assert_eq!(summary["attempts"]["count"], 0);
    let choice = &summary["turn_selections"][0];
    assert_eq!(choice["host"], "other");
    assert_eq!(choice["model"], "other/model");
    assert_eq!(choice["effort"], "light");
    assert_eq!(choice["output_tokens"]["total"], 23);
}

#[test]
fn hooks_collect_only_known_metadata_and_deduplicate_notifications() {
    let f = Fixture::new();
    let start = json!({"hook_event_name":"SessionStart","session_id":"a-1","cwd":f.project});
    let mut tool = json!({
        "hook_event_name":"PostToolUse","session_id":"a-1","tool_name":"Read","tool_use_id":"call-1",
        "tool_input":{"path":"DO-NOT-COPY"},"tool_response":{"body":"DO-NOT-COPY"},
        "transcript_path":"DO-NOT-COPY"
    });
    hook(&f, &start, &[]);
    assert_eq!(hook(&f, &tool, &[]), json!({}));
    assert_eq!(app(&f, &["session", "list"])["items"], json!([]));
    hook(&f, &start, &[("HARNESS_ENVIRONMENT", "app")]);
    hook(&f, &tool, &[("HARNESS_ENVIRONMENT", "other")]);
    hook(&f, &tool, &[("HARNESS_MACHINE", "other")]);
    assert_eq!(app(&f, &["telemetry", "summary"])["tools"], json!([]));
    for _ in 0..2 {
        assert_eq!(hook(&f, &tool, &[]), json!({}));
    }
    tool["tool_use_id"] = json!("call-2");
    tool["duration_ms"] = json!(18);
    hook(&f, &tool, &[]);
    tool["hook_event_name"] = json!("PostToolUseFailure");
    tool["duration_ms"] = Value::Null;
    tool["error"] = json!("DO-NOT-COPY");
    hook(&f, &tool, &[]);
    tool["tool_use_id"] = json!([]);
    hook(&f, &tool, &[]);
    let summary = app(&f, &["telemetry", "summary"]);
    assert_eq!(summary["sessions"], 1);
    assert_eq!(
        summary["tools"],
        json!([{
            "tool":"Read","calls":2,"failures":1,"unknown_outcomes":1,
            "timed_calls":1,"total_ms":18.0,"max_ms":18.0
        }])
    );
    let db = Connection::open(f.root.join("state.sqlite")).unwrap();
    for table in ["sessions", "session_events"] {
        let mut stmt = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let mut records = stmt.query([]).unwrap();
        while let Some(row) = records.next().unwrap() {
            for i in 0..row.as_ref().column_count() {
                if let Ok(s) = row.get::<_, String>(i) {
                    assert!(!s.contains("DO-NOT-COPY"));
                }
            }
        }
    }
}

#[test]
fn manual_metrics_distinguish_unknown_from_zero_and_reject_rewrites() {
    let f = Fixture::new();
    let session = app(
        &f,
        &[
            "session",
            "link",
            "--host",
            "other",
            "--native-id",
            "thread",
        ],
    );
    let id = text(&session["session"]["id"]);
    let record = &["telemetry", "record", id][..];
    let turn = &[
        record,
        &[
            "--event-id",
            "turn-1",
            "--input-tokens",
            "9",
            "--cost-usd",
            "0",
        ],
    ]
    .concat()[..];
    assert_eq!(app(&f, turn)["created"], true);
    assert_eq!(app(&f, turn)["created"], false);
    denied(&f, &[turn, &["--outcome", "failure"]].concat(), "conflict");
    app(
        &f,
        &[record, &["--outcome", "failure", "--duration-ms", "2"]].concat(),
    );
    app(
        &f,
        &[record, &["--tool", "tests", "--duration-ms", "0"]].concat(),
    );
    for opt in [
        &["--duration-ms", "-1"][..],
        &["--cost-usd", "nan"],
        &["--tool", "run arg"],
        &["--tool", "read", "--model", "test"],
        &["--input-tokens", "-2"],
        &["--model", "abc def", "--input-tokens", "1"],
    ] {
        denied(&f, &[record, opt].concat(), "invalid_event");
    }
    let report = app(&f, &["telemetry", "summary", "--session", id]);
    assert_eq!(report["tools"][0]["timed_calls"], 1);
    let turns = &report["turns"];
    assert_eq!(turns["count"], 2);
    assert_eq!(turns["failures"], 1);
    assert_eq!(turns["input_tokens"], json!({"total":9,"samples":1}));
    assert_eq!(turns["output_tokens"], json!({"total":null,"samples":0}));
    assert_eq!(turns["cost_usd"], json!({"total":0.0,"samples":1}));
}

#[test]
fn existing_turns_keep_unknown_counters_after_upgrade() {
    let f = Fixture::new();
    let session = app(
        &f,
        &[
            "session",
            "link",
            "--host",
            "codex",
            "--native-id",
            "thread",
        ],
    );
    let id = text(&session["session"]["id"]);
    let base = &["telemetry", "record", id][..];
    let old = &[base, &["--event-id", "old", "--input-tokens", "4"]].concat()[..];
    app(&f, old);
    let db = Connection::open(f.root.join("state.sqlite")).unwrap();
    db.execute_batch("DROP TABLE session_turn_usage;").unwrap();
    assert_eq!(app(&f, old)["created"], false);
    denied(
        &f,
        &[old, &["--cached-input-tokens", "0"]].concat(),
        "conflict",
    );
    let new = &[
        base,
        &[
            "--event-id",
            "new",
            "--model",
            "abc",
            "--effort",
            "high",
            "--cached-input-tokens",
            "0",
            "--cache-read-input-tokens",
            "2",
            "--cache-creation-input-tokens",
            "3",
            "--reasoning-output-tokens",
            "4",
            "--duplicated-input-tokens",
            "5",
        ],
    ]
    .concat()[..];
    assert_eq!(app(&f, new)["created"], true);
    assert_eq!(app(&f, new)["created"], false);
    let mut changed = new.to_vec();
    *changed.last_mut().unwrap() = "6";
    denied(&f, &changed, "conflict");
    denied(&f, &new[..new.len() - 2], "conflict");
    for args in [
        &["--tool", "read", "--cached-input-tokens", "1"][..],
        &["--duplicated-input-tokens", "-1"],
        &["--cache-read-input-tokens", "9007199254740992"],
    ] {
        denied(&f, &[base, args].concat(), "invalid_event");
    }
    let report = app(&f, &["telemetry", "summary", "--session", id]);
    let turns = &report["turns"];
    assert_eq!(turns["input_tokens"], json!({"total":4,"samples":1}));
    let choices = items(&report["turn_selections"]);
    let old = choices.iter().find(|row| row["model"].is_null()).unwrap();
    let new = choices.iter().find(|row| row["model"] == "abc").unwrap();
    for (name, total) in [
        ("cached_input_tokens", 0),
        ("cache_read_input_tokens", 2),
        ("cache_creation_input_tokens", 3),
        ("reasoning_output_tokens", 4),
        ("duplicated_input_tokens", 5),
    ] {
        assert_eq!(turns[name], json!({"total":total,"samples":1}));
        assert_eq!(new[name], turns[name]);
        assert_eq!(old[name], json!({"total":null,"samples":0}));
    }
}

#[test]
fn adding_references_preserves_existing_version_one_records() {
    let f = Fixture::new();
    let legacy = f.base.join("legacy");
    std::fs::create_dir(&legacy).unwrap();
    let db = Connection::open(legacy.join("state.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TABLE runs(id TEXT PRIMARY KEY, environment TEXT, work TEXT, kind TEXT,
            state TEXT, created REAL, deadline REAL, reason TEXT);
         INSERT INTO runs VALUES('old','app',NULL,'task','accepted',0,10,NULL);
         PRAGMA user_version=1;",
    )
    .unwrap();
    let call = |args: &[&str]| {
        Fixture::execute(
            f.command()
                .env("HARNESS_ROOT", &legacy)
                .args(["--environment", "app"])
                .args(args),
        )
    };
    call(&["environment", "ensure", "app"]);
    call(&["session", "link", "--host", "codex", "--native-id", "first"]);
    call(&["setup"]);
    assert_eq!(items(&call(&["session", "list"])["items"]).len(), 1);
    assert_eq!(call(&["run", "list"])["runs"][0]["id"], "old");
    assert_eq!(
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        1
    );
}

#[test]
fn managed_hook_observes_the_current_owner_and_preserves_deadline_notices() {
    use sha2::{Digest, Sha256};

    let f = Fixture::new();
    let db = Connection::open(f.root.join("state.sqlite")).unwrap();
    db.execute_batch(r#"
        INSERT INTO runs(id,environment,work,kind,state,created,deadline,limits_json,definition_json,authorization)
        VALUES ('r','app','feature','task','active',0,4102444800,'{}','{"session_persistence":true}','test');
        INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
        VALUES ('p','r','task','coordinator','{"provider":"claude"}','[]','.','running','','');
        INSERT INTO attempts(id,run_id,participant_id,state,created,started,deadline,output_path)
        VALUES ('a','r','p','running',1,1,4102444800,'');
        INSERT INTO messages(id,run_id,sender,recipient,body,created)
        VALUES ('m-deadline-a','r','operator','p','private notice',1),
               ('m-deadline-other','r','operator','p','private notice',2);
    "#).unwrap();
    db.execute(
        "UPDATE participants SET token_hash=? WHERE id='p'",
        [format!("{:x}", Sha256::digest(b"fixture"))],
    )
    .unwrap();
    let actor = [
        ("HARNESS_RUN", "r"),
        ("HARNESS_ACTOR", "p"),
        ("HARNESS_ACTOR_TOKEN", "fixture"),
        ("HARNESS_ATTEMPT", "a"),
    ];
    let start = json!({"hook_event_name":"SessionStart","session_id":"claude-a"});
    let baseline = hook(&f, &start, &actor[..3]);
    let intro = text(&baseline["hookSpecificOutput"]["additionalContext"]);
    assert!(!intro.contains("m-deadline-"));
    let mut nested = start.clone();
    nested["agent_id"] = json!("helper");
    let output = hook(&f, &nested, &actor);
    let notice = text(&output["hookSpecificOutput"]["additionalContext"]);
    assert!(notice.contains("m-deadline-a"), "{notice}");
    assert!(!notice.contains("private notice") && !notice.contains("m-deadline-other"));
    // A current deadline adds context beyond the ordinary pending-message notice.
    db.execute(
        "INSERT INTO messages(id,run_id,sender,recipient,body,created)
         VALUES ('m-ordinary','r','operator','p','private notice',3)",
        [],
    )
    .unwrap();
    let next = hook(&f, &nested, &actor);
    let ordinary = text(&next["hookSpecificOutput"]["additionalContext"]);
    assert!(ordinary.contains("m-ordinary"), "{ordinary}");
    assert!(!ordinary.contains("private notice") && !ordinary.contains("m-deadline-"));
    let pending = ordinary.strip_prefix(intro).unwrap().trim();
    let expected = pending.replace("m-ordinary", "m-deadline-a");
    let alert = notice.strip_prefix(intro).unwrap();
    assert!(alert.contains(&expected), "{alert}");
    let extra = alert.replace(&expected, "");
    assert!(!extra.trim().is_empty(), "Missing deadline guidance");
    assert!(!ordinary.contains(extra.trim()), "{ordinary}");
    // The outstanding warning for another attempt must leave this hook unchanged.
    assert_eq!(hook(&f, &nested, &actor), baseline);
    assert_eq!(app(&f, &["session", "list"])["items"], json!([]));
    hook(&f, &start, &actor);
    hook(
        &f,
        &json!({"hook_event_name":"SessionStart","session_id":"unrelated"}),
        &actor,
    );
    let tool = json!({"hook_event_name":"PostToolUse","session_id":"claude-a","tool_name":"Read","tool_use_id":"call"});
    hook(
        &f,
        &tool,
        &[&actor[..], &[("HARNESS_MACHINE", "other")]].concat(),
    );
    assert_eq!(app(&f, &["telemetry", "summary"])["tools"], json!([]));
    hook(&f, &tool, &actor);
    let report = app(&f, &["telemetry", "summary"]);
    assert_eq!(report["tools"][0]["calls"], 1);
    assert_eq!(report["attempts"]["linked"], 1);
    assert_eq!(report["attempts"]["duration_ms"]["samples"], 0);
    let listed = app(&f, &["session", "list"]);
    assert_eq!(items(&listed["items"]).len(), 1);
    assert_eq!(listed["items"][0]["native_id"], "claude-a");
    for args in [
        ["session", "list"],
        ["telemetry", "summary"],
        ["eval", "cases"],
    ] {
        let err = Fixture::reject(f.command().envs(actor).args(args));
        assert_eq!(err["code"], "scope_denied");
    }
}

#[cfg(feature = "fixtures")]
#[test]
fn managed_runs_respect_persistence_and_retain_measured_usage() {
    let f = Fixture::new();
    for provider in ["codex", "claude"] {
        for ephemeral in [false, true] {
            let mut flags = vec!["--provider", provider];
            if ephemeral {
                flags.push("--ephemeral");
            }
            let run = f.start_with("reply", &flags);
            let state = f.wait(&run, |s| s["state"] == "waiting");
            let attempt = &state["attempts"][0];
            assert_eq!(state["session_persistence"], !ephemeral);
            if ephemeral {
                assert!(attempt["session_id"].is_null());
            } else {
                let id = text(&attempt["session_id"]);
                let linked = app(&f, &["--work", "feature", "session", "show", id]);
                assert_eq!(linked["attempts"][0]["id"], attempt["id"]);
                assert_eq!(
                    linked["session"]["native_id"],
                    format!("{provider}-{}", text(&attempt["id"]))
                );
                let report = app(&f, &["telemetry", "summary", "--session", id]);
                assert_eq!(
                    report["attempts"]["input_tokens"],
                    json!({"total":10,"samples":1})
                );
            }
            f.call(&["run", "stop", &run]);
        }
    }
    let db = Connection::open(f.root.join("state.sqlite")).unwrap();
    db.execute("UPDATE attempts SET usage_json=json_set(usage_json,'$.duplicated_input_tokens',0,'$.cached_input_tokens',3)", []).unwrap();
    let summary = app(&f, &["telemetry", "summary"]);
    assert_eq!(summary["sessions"], 2);
    assert_eq!(summary["attempts"]["count"], 4);
    assert_eq!(
        summary["attempts"]["cached_input_tokens"],
        json!({"total":12,"samples":4})
    );
    assert_eq!(
        summary["attempts"]["duplicated_input_tokens"],
        json!({"total":0,"samples":4})
    );
    assert_eq!(summary["attempts"]["linked"], 2);
    assert_eq!(summary["attempts"]["duration_ms"]["samples"], 4);
    assert_eq!(
        summary["attempts"]["output_tokens"],
        json!({"total":20,"samples":4})
    );
    let selections = items(&summary["selections"]);
    assert_eq!(selections.len(), 2);
    for (row, provider) in selections.iter().zip(["claude", "codex"]) {
        assert_eq!(row["provider"], provider);
        assert_eq!(row["model"], "fixture-model");
        assert_eq!(row["effort"], "medium");
        assert_eq!(row["count"], 2);
        assert_eq!(row["linked"], 1);
        assert_eq!(row["input_tokens"], json!({"total":20,"samples":2}));
        assert_eq!(row["cached_input_tokens"], json!({"total":6,"samples":2}));
    }
}

#[cfg(feature = "fixtures")]
#[test]
fn an_observation_failure_does_not_roll_back_the_execution_result() {
    let f = Fixture::new();
    let db = Connection::open(f.root.join("state.sqlite")).unwrap();
    db.execute_batch(
        "CREATE TRIGGER unavailable BEFORE INSERT ON session_attempts
        BEGIN SELECT RAISE(ABORT, 'could not link session'); END;",
    )
    .unwrap();
    let run = f.start("reply");
    let state = f.wait(&run, |s| s["state"] == "waiting");
    assert_eq!(state["attempts"][0]["state"], "complete");
    assert!(state["attempts"][0]["session_id"].is_null());
    assert_eq!(app(&f, &["session", "list"])["items"], json!([]));
}

#[cfg(feature = "fixtures")]
#[test]
fn a_session_announced_before_completion_survives_cancellation() {
    let f = Fixture::new();
    f.limits(json!({"attempt_seconds":15}));
    let run = f.start_with("sleep", &["--provider", "claude"]);
    let state = f.wait(&run, |s| {
        s["attempts"][0]["state"] == "running" && s["attempts"][0]["session_id"].is_string()
    });
    let attempt = &state["attempts"][0];
    let id = text(&attempt["session_id"]);
    f.call(&["run", "stop", &run]);
    let linked = app(&f, &["session", "show", id]);
    assert_eq!(
        linked["session"]["native_id"],
        format!("claude-{}", text(&attempt["id"]))
    );
    assert_eq!(linked["attempts"][0]["id"], attempt["id"]);
    assert_eq!(items(&app(&f, &["session", "list"])["items"]).len(), 1);
    assert!(
        !f.root
            .join(".runtime")
            .join(run)
            .join(format!("{}.log", text(&attempt["id"])))
            .exists()
    );
}
