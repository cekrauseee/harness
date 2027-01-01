//! Stand-in for native CLIs and a user-configured adapter.
mod message_wake;

use serde_json::{Value, json};
use std::{
    env, fs,
    io::{self, Read, Write},
    path::Path,
    process::{self, Command, Stdio},
    thread::sleep,
    time::Duration,
};

fn text(value: &Value) -> &str {
    value.as_str().unwrap()
}

fn items(value: &Value) -> &[Value] {
    value.as_array().unwrap()
}

fn event(value: Value) {
    println!("{value}");
    io::stdout().flush().unwrap();
}

fn option<'a>(args: &'a [String], name: &str) -> &'a str {
    args.windows(2)
        .find(|pair| pair[0] == name)
        .map(|pair| pair[1].as_str())
        .unwrap_or_else(|| panic!("Missing {name} in {args:?}"))
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let host = Path::new(&args[0]).file_name().unwrap().to_str().unwrap();
    let has = |option: &str| args.iter().any(|arg| arg == option);
    let ephemeral = match host {
        "codex" => {
            assert_eq!(option(&args, "--sandbox"), "danger-full-access");
            assert_eq!(option(&args, "-a"), "never");
            has("--ephemeral")
        }
        "claude" => {
            assert!(has("--dangerously-skip-permissions") && has("-p"));
            assert!(!has("--permission-mode") && !has("--allowedTools"));
            assert_eq!(option(&args, "--permission-prompts"), "none");
            has("--no-session-persistence")
        }
        "harness-fixture" => has("--ephemeral"),
        _ => panic!("Expected fixture command codex or claude"),
    };
    if env::var_os("HARNESS_FIXTURE_EPHEMERAL").is_some() {
        assert!(ephemeral, "Host did not receive the per-run opt-out");
    }
    if host == "harness-fixture" {
        return adapter(&args, ephemeral);
    }
    let attempt = env::var("HARNESS_ATTEMPT").unwrap();
    if !ephemeral {
        let native = format!("{host}-{attempt}");
        event(if host == "codex" {
            json!({"type":"thread.started","thread_id":native})
        } else {
            json!({"type":"system","subtype":"init","session_id":native})
        });
    }
    let mode = env::var("HARNESS_FIXTURE_MODE").unwrap();
    if mode == "no-stdin" {
        sleep(Duration::from_secs(90));
    }
    let mut brief = String::new();
    io::stdin().read_to_string(&mut brief).unwrap();
    if brief.is_empty() {
        return;
    }
    let agent = Agent {
        cli: env::var("HARNESS_FIXTURE_CLI").unwrap(),
        run: env::var("HARNESS_RUN").unwrap(),
        actor: env::var("HARNESS_ACTOR").unwrap(),
        brief,
        mode,
    };
    let mut result = "Fixture result verified.".to_string();
    match agent.mode.as_str() {
        "sleep" | "orphan" => descendant(agent.mode == "orphan"),
        "cooperate" => agent.checkpoint(host, &attempt),
        "effect" => fs::write("executed_after_stop", "Provider received a prompt.").unwrap(),
        "fail" => {
            println!("Fixture failure");
            process::exit(7);
        }
        "selection" => {
            let (model, effort) = if host == "codex" {
                let effort = args
                    .iter()
                    .find_map(|s| s.strip_prefix("model_reasoning_effort="))
                    .unwrap();
                (option(&args, "-m"), effort.trim_matches('"'))
            } else {
                (option(&args, "--model"), option(&args, "--effort"))
            };
            result = json!({"provider":host,"model":model,"effort":effort}).to_string();
        }
        mode if mode.starts_with("assign") => agent.assignments(&attempt),
        mode if mode.starts_with("graph") => agent.graph(),
        "message-wake" | "message-wake-first-yield" => {
            result = message_wake::run(&agent);
        }
        "echo-brief" => result = agent.brief,
        "reply" => {}
        other => panic!("Unknown fixture mode {other}"),
    }
    let usage = json!({"input_tokens":10,"output_tokens":5,"cost_usd":0.25});
    // A private transport field must never appear in the durable result or telemetry.
    event(json!({"type":"progress","payload":"fixture-private-transport-marker"}));
    if host == "claude" {
        event(json!({"type":"result","result":result,"usage":usage}));
    } else {
        event(json!({"type":"item.completed","item":{"type":"agent_message","text":result}}));
        event(json!({"type":"turn.completed","usage":usage}));
    }
}

fn adapter(args: &[String], ephemeral: bool) {
    assert_eq!(env::var("HARNESS_HOST").unwrap(), "third");
    assert_eq!(option(args, "--model"), "third-model");
    assert_eq!(option(args, "--effort"), "low");
    let mut prompt = String::new();
    io::stdin().read_to_string(&mut prompt).unwrap();
    assert!(prompt.contains("Inspect the custom adapter."));
    if !ephemeral {
        event(json!({"type":"session","id":"third-session"}));
    }
    event(json!({"type":"progress","payload":"fixture-private-transport-marker"}));
    eprintln!("fixture-private-stderr-marker");
    event(
        json!({"type":"result","text":"Adapter result.","usage":{"input_tokens":3,"unrecognized":"fixture-private-usage-marker"}}),
    );
}

fn descendant(orphan: bool) {
    let mut child = Command::new("sleep").arg("90").spawn().unwrap();
    fs::write("child.pid", child.id().to_string()).unwrap();
    if orphan {
        while !Path::new("release-provider").exists() {
            sleep(Duration::from_millis(20));
        }
        // This case intentionally leaves a live child after its group leader exits.
        process::exit(0);
    }
    child.wait().unwrap();
}

struct Agent {
    cli: String,
    run: String,
    actor: String,
    brief: String,
    mode: String,
}

impl Agent {
    fn check_owner(&self, owner: &str) {
        assert!(
            self.brief
                .lines()
                .any(|line| line.contains("English") && line.contains(owner))
        );
    }

    fn request(&self, args: &[&str]) -> Value {
        let result = Command::new(&self.cli)
            .arg("--json")
            .args(args)
            .output()
            .unwrap();
        let response: Value = serde_json::from_slice(&result.stdout)
            .unwrap_or_else(|_| panic!("Bad response to {args:?}: {result:?}"));
        assert_eq!(response["ok"], result.status.success(), "{response}");
        response
    }

    fn call(&self, args: &[&str]) -> Value {
        let mut response = self.request(args);
        assert_eq!(response["ok"], true, "{args:?}: {response}");
        response["data"].take()
    }

    fn checkpoint(&self, host: &str, attempt: &str) {
        let warning = format!("m-deadline-{attempt}");
        for _ in 0..80 {
            let mut hook = Command::new(&self.cli)
                .args(["hook", "--host", host])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            hook.stdin
                .take()
                .unwrap()
                .write_all(br#"{"hook_event_name":"PostToolUse"}"#)
                .unwrap();
            let output = hook.wait_with_output().unwrap();
            assert!(output.status.success());
            let payload: Value = serde_json::from_slice(&output.stdout).unwrap();
            let context = payload["hookSpecificOutput"]["additionalContext"]
                .as_str()
                .unwrap_or_default();
            if Path::new("checkpoint").exists() {
                assert!(context.trim().is_empty(), "{context}");
                return;
            }
            if context.contains(&warning) {
                // This isolated hook has only the pending ID and its urgent guidance.
                assert!(
                    context
                        .lines()
                        .any(|line| !line.trim().is_empty() && !line.contains(&warning)),
                    "Missing deadline guidance"
                );
                fs::write("checkpoint", context).unwrap();
                return;
            }
            sleep(Duration::from_millis(120));
        }
        panic!("No deadline notice");
    }

    fn spawn(&self, title: &str, extra: &[&str], expected_error: Option<&str>) {
        let task = format!("Work only on {title}");
        let mut args = vec![
            "run",
            "spawn",
            &self.run,
            "--provider",
            "claude",
            "--model",
            "fixture",
            "--effort",
            if extra.contains(&"--lead") {
                "medium"
            } else {
                "low"
            },
            "--reason",
            "This isolated check has explicit acceptance evidence.",
            "--title",
            title,
            "--text",
            &task,
        ];
        args.extend_from_slice(extra);
        if let Some(code) = expected_error {
            assert_eq!(self.request(&args)["error"]["code"], code);
        } else {
            self.call(&args);
        }
    }

    fn assignments(&self, attempt: &str) {
        const CONFIRM_INPUT: &str = "Confirm the initial observation.";
        const LEAD_CORRECTION: &str = "Include adverse conditions.";
        let state = self.call(&["run", "status", &self.run]);
        let group = items(&state["participants"]);
        let me = group.iter().find(|p| p["id"] == self.actor).unwrap();
        let jobs = group
            .iter()
            .filter(|p| p["parent_id"] == self.actor)
            .collect::<Vec<_>>();
        let child = |name: &str| jobs.iter().copied().find(|p| p["title"] == name);
        let id = |name: &str| text(&child(name).unwrap()["id"]);
        let attempts = |source: &str| {
            items(&state["attempts"])
                .iter()
                .filter(|a| a["participant_id"] == source)
                .collect::<Vec<_>>()
        };
        let current = attempts(&self.actor)
            .into_iter()
            .find(|a| a["id"] == attempt)
            .unwrap();
        self.check_owner(me["parent_id"].as_str().unwrap_or("operator"));
        if me["role"] == "helper" {
            assert!(!self.brief.contains("run spawn"));
        }
        if let Some(title) = me["title"].as_str() {
            assert!(self.brief.contains(&format!("Work only on {title}")));
        }
        let deadline = current["deadline"].as_f64().unwrap() as u64;
        assert!(self.brief.contains(&deadline.to_string()));
        let read_only = self
            .brief
            .lines()
            .any(|line| line.contains(&self.actor) && line.contains("read-only"));
        assert_eq!(me["read_only"], read_only);
        let run = self.run.as_str();
        if self.mode == "assign-limit" {
            self.spawn("over budget", &[], Some("budget_exhausted"));
            return;
        }
        if self.mode == "assign-input" {
            if me["role"] == "helper" {
                if me["title"] == "reader" {
                    assert_eq!(items(&me["after"]).len(), 1);
                    let source = text(&me["after"][0]);
                    let shared = attempts(source);
                    assert_eq!(shared.len(), 1);
                    assert!(self.brief.contains(text(&shared[0]["id"])));
                    let result = self.call(&["run", "result", run, source]);
                    assert_eq!(result["attempt"], shared[0]["id"]);
                    if attempts(&self.actor).len() > 1 {
                        assert!(self.brief.contains(CONFIRM_INPUT));
                        assert_eq!(
                            result["attempt"],
                            fs::read_to_string("original-attempt").unwrap()
                        );
                    } else {
                        fs::write("original-attempt", text(&result["attempt"])).unwrap();
                    }
                }
            } else if jobs.is_empty() {
                self.spawn("source", &[], None);
            } else if child("reader").is_none() {
                self.spawn("reader", &["--after", id("source")], None);
            } else {
                for name in ["source", "reader"] {
                    if attempts(id(name)).len() == 1 {
                        self.call(&["run", "revise", run, id(name), "--reason", CONFIRM_INPUT]);
                        break;
                    }
                }
            }
            return;
        }
        if me["role"] == "helper" {
            if self.mode == "assign-retry" || me["optional"] == true {
                process::exit(7);
            }
            assert_eq!(me["read_only"], true);
            self.spawn("recursive", &[], Some("scope_denied"));
            let denied = self.request(&[
                "record",
                "write",
                "environments/app/memory/probe.md",
                "--text",
                "# Read-only probe.",
            ]);
            assert_eq!(denied["error"]["code"], "scope_denied");
            if me["title"] == "compare" {
                assert_eq!(group.len(), 2);
                assert_eq!(items(&me["after"]).len(), 1);
                let source = text(&me["after"][0]);
                assert!(self.brief.contains(source));
                assert_eq!(
                    self.call(&["run", "result", run, source])["content"],
                    "Fixture result verified."
                );
            } else {
                assert_eq!(group.len(), 1);
            }
            return;
        }
        if self.mode == "assign-retry" {
            if jobs.is_empty() {
                self.spawn("required", &[], None);
            } else {
                for (action, code) in [("dismiss", "scope_denied"), ("retry", "budget_exhausted")] {
                    assert_eq!(
                        self.request(&[
                            "run",
                            action,
                            run,
                            id("required"),
                            "--reason",
                            "Check the limit."
                        ])["error"]["code"],
                        code
                    );
                }
            }
            return;
        }
        if me["role"] == "lead" && !me["parent_id"].is_null() {
            if jobs.is_empty() {
                self.spawn("inspect", &[], None);
                self.spawn("verify", &[], None);
            } else if child("compare").is_none() {
                assert!(jobs.iter().all(|p| p["state"] == "complete"));
                self.spawn(
                    "invalid",
                    &["--after", &self.actor],
                    Some("invalid_dependency"),
                );
                self.spawn("compare", &["--after", id("inspect")], None);
            } else {
                assert_eq!(child("compare").unwrap()["state"], "complete");
                if self.brief.contains(LEAD_CORRECTION) {
                    fs::write("lead-revised", "").unwrap();
                }
            }
            return;
        }
        assert_eq!(group.len(), 1 + jobs.len());
        if jobs.is_empty() {
            self.spawn("analysis", &["--lead", "--read-only"], None);
            self.spawn("extra", &["--optional"], None);
        } else if child("extra").unwrap()["state"] == "failed" {
            assert_eq!(child("analysis").unwrap()["state"], "complete");
            assert!(self.brief.contains(id("analysis")));
            self.call(&[
                "run",
                "dismiss",
                run,
                id("extra"),
                "--reason",
                "No required evidence depends on it.",
            ]);
            self.call(&[
                "run",
                "revise",
                run,
                id("analysis"),
                "--reason",
                LEAD_CORRECTION,
            ]);
        } else {
            assert!(Path::new("lead-revised").exists());
            assert_eq!(child("extra").unwrap()["state"], "dismissed");
            let previous = attempts(&self.actor)
                .into_iter()
                .rfind(|a| !a["ended"].is_null())
                .unwrap();
            assert!(self.brief.contains(text(&previous["id"])));
            assert_eq!(
                self.call(&[
                    "run",
                    "result",
                    run,
                    &self.actor,
                    "--attempt",
                    text(&previous["id"])
                ])["state"],
                "complete"
            );
        }
    }

    fn graph(&self) {
        const ASSIGNMENT: &str = "Use ‘Revisar pedido’ for the label in ação/ui.rs.";
        const CORRECTION: &str = "Change the label to ‘Conferir pedido’.";
        const EMPTY_CART: &str = "Verify the updated label in an empty cart.";
        const RETRY: &str = "The fixture's transient failure is resolved.";
        const INTEGRATION_FEEDBACK: &str = "Verify the integrated result against fixture 42.";
        let run = self.run.as_str();
        for retry in 0..8 {
            let state = self.call(&["run", "status", run]);
            let group = items(&state["participants"]);
            let me = group.iter().find(|p| p["id"] == self.actor).unwrap();
            let role = text(&me["role"]);
            let revision = state["revision"].as_u64().unwrap();
            let (event, to) = match role {
                "helper" => {
                    self.check_owner(text(&me["parent_id"]));
                    assert!(self.brief.contains("Check the integrated result."));
                    if self.mode == "graph-helper-retry" && !Path::new("helper-attempted").exists()
                    {
                        fs::write("helper-attempted", "").unwrap();
                        process::exit(7);
                    }
                    if self.mode == "graph-helper-retry" {
                        assert!(self.brief.contains(RETRY));
                        let previous = &items(&state["attempts"])[0];
                        assert!(self.brief.contains(text(&previous["id"])));
                    }
                    sleep(Duration::from_secs(1));
                    return;
                }
                "worker" => {
                    let coordinator = group.iter().find(|p| p["role"] == "coordinator").unwrap();
                    self.check_owner(text(&coordinator["id"]));
                    self.spawn("recursive", &["--lead"], Some("scope_denied"));
                    // Earlier replies contain no label. The assignment and both updates
                    // must reach the third attempt once each, in the owner's order.
                    let rounds = me["rounds"].as_u64().unwrap() as usize;
                    let mut remaining = self.brief.as_str();
                    for (i, step) in [ASSIGNMENT, CORRECTION, EMPTY_CART].into_iter().enumerate() {
                        assert_eq!(self.brief.matches(step).count(), usize::from(i < rounds));
                        if i < rounds {
                            remaining = remaining.split_once(step).unwrap().1;
                        }
                    }
                    assert!(!self.brief.contains(INTEGRATION_FEEDBACK));
                    if self.mode == "graph-resume" && !Path::new("allow-worker").exists() {
                        fs::write("worker-started", "").unwrap();
                        sleep(Duration::from_secs(90));
                    }
                    let stale = self.mode == "graph-race" && retry == 0;
                    let denied = self.request(&[
                        "run",
                        "decide",
                        run,
                        "--event",
                        "accept",
                        "--reason",
                        "Worker cannot accept",
                        "--revision",
                        &(revision - u64::from(stale)).to_string(),
                    ]);
                    if denied["error"]["code"] == "conflict" {
                        continue;
                    }
                    assert_eq!(denied["error"]["code"], "scope_denied", "{denied}");
                    return;
                }
                "integration" => {
                    self.check_owner("operator");
                    let worker = group.iter().find(|p| p["role"] == "worker").unwrap();
                    let coordinator = group
                        .iter()
                        .find(|p| p["role"] == "coordinator" && p["module"] == worker["module"])
                        .unwrap();
                    let helper = group.iter().find(|p| p["role"] == "helper");
                    assert!(self.brief.contains(text(&coordinator["id"])));
                    assert!(!self.brief.contains(text(&worker["id"])));
                    if worker["rounds"].as_u64().unwrap() < 3 {
                        ("request_changes", Some(text(&coordinator["id"])))
                    } else if matches!(self.mode.as_str(), "graph-helpers" | "graph-helper-retry")
                        && helper.is_none()
                    {
                        self.call(&[
                            "run",
                            "spawn",
                            run,
                            "--provider",
                            "claude",
                            "--model",
                            "fixture-helper",
                            "--effort",
                            "low",
                            "--reason",
                            "A bounded economical check with a clear fixture result.",
                            "--read-only",
                            "--text",
                            "Check the integrated result.",
                        ]);
                        let fresh = self.call(&["run", "status", run]);
                        let denied = self.request(&[
                            "run",
                            "decide",
                            run,
                            "--event",
                            "accept",
                            "--reason",
                            "Premature acceptance.",
                            "--revision",
                            &fresh["revision"].to_string(),
                        ]);
                        assert!(
                            matches!(
                                denied["error"]["code"].as_str(),
                                Some("invalid_state" | "conflict")
                            ),
                            "{denied}"
                        );
                        return;
                    } else if let Some(failed) = helper
                        .filter(|p| self.mode == "graph-helper-retry" && p["state"] == "failed")
                    {
                        self.call(&["run", "retry", run, text(&failed["id"]), "--reason", RETRY]);
                        return;
                    } else {
                        ("accept", None)
                    }
                }
                "coordinator" => {
                    self.check_owner(&format!("{run}.integration.coordinator"));
                    let worker = group
                        .iter()
                        .find(|p| p["role"] == "worker" && p["module"] == me["module"])
                        .unwrap();
                    let id = Some(text(&worker["id"]));
                    assert!(self.brief.contains(text(&worker["id"])));
                    let correction = worker["rounds"] == 1
                        || (worker["rounds"] == 2 && self.brief.contains(INTEGRATION_FEEDBACK));
                    match text(&worker["state"]) {
                        "idle" => ("delegate", id),
                        "failed" | "interrupted" => ("request_changes", id),
                        "complete" if correction => ("request_changes", id),
                        _ => ("accept", None),
                    }
                }
                _ => panic!("Unknown graph role {role}"),
            };
            let revision = revision.to_string();
            let mut args = vec![
                "run",
                "decide",
                run,
                "--event",
                event,
                "--reason",
                match event {
                    "delegate" => ASSIGNMENT,
                    "request_changes" if role == "integration" => INTEGRATION_FEEDBACK,
                    "request_changes" if self.brief.contains(INTEGRATION_FEEDBACK) => EMPTY_CART,
                    "request_changes" => CORRECTION,
                    _ => "The assigned behavior was verified.",
                },
                "--revision",
                &revision,
            ];
            if let Some(target) = to {
                args.extend(["--to", target]);
            }
            let decision = self.request(&args);
            if decision["ok"] == true {
                if self.mode == "graph-race" && event == "delegate" {
                    sleep(Duration::from_secs(2));
                }
                return;
            }
            assert_eq!(decision["error"]["code"], "conflict", "{decision}");
        }
        panic!("Fixture decision conflict did not resolve");
    }
}
