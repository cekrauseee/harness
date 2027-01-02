//! Public CLI flows and process invariants, each in an isolated data root.
mod common;

use common::{Fixture, items, text};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Write,
    os::unix::fs::{PermissionsExt, symlink},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
};

const INSTRUCTIONS: [(&str, &str); 2] = [
    ("codex", ".codex/AGENTS.md"),
    ("claude", ".claude/CLAUDE.md"),
];
const APP: &[&str] = &["--environment", "app", "--work", "feature"];

fn setup<'a>(name: &'a str, home: &'a Path) -> [&'a str; 5] {
    [
        "setup",
        "--host",
        name,
        "--host-home",
        home.to_str().unwrap(),
    ]
}

#[test]
fn setup_preserves_host_configuration_and_user_data() {
    let f = Fixture::new();
    let host = f.base.join("host");
    fs::create_dir_all(host.join(".codex")).unwrap();
    let config = host.join(".codex/config.toml");
    let instructions = host.join(".codex/AGENTS.md");
    fs::write(&config,"model = \"chosen\"\n[memories]\nuse_memories = true\ncustom = \"keep\"\n[other]\nvalue = 3\n").unwrap();
    fs::write(&instructions, "User instructions.\n").unwrap();
    f.call(&setup("codex", &host));
    let once = fs::read_to_string(&config).unwrap();
    f.call(&setup("codex", &host));
    assert_eq!(fs::read_to_string(config).unwrap(), once);
    let settings = once.parse::<toml_edit::DocumentMut>().unwrap();
    assert_eq!(settings["model"].as_str(), Some("chosen"));
    assert_eq!(settings["other"]["value"].as_integer(), Some(3));
    assert_eq!(settings["memories"]["custom"].as_str(), Some("keep"));
    assert_eq!(settings["memories"]["use_memories"].as_bool(), Some(false));
    assert_eq!(
        fs::read_to_string(instructions).unwrap(),
        "User instructions.\n"
    );
    assert!(
        !text(&f.call(&["--environment", "app", "work", "show", "feature"])["content"]).is_empty()
    );
}

#[test]
fn setup_leaves_absent_global_instruction_files_absent() {
    let f = Fixture::new();
    for (name, relative) in INSTRUCTIONS {
        let host = f.base.join(name);
        for _ in 0..2 {
            f.call(&setup(name, &host));
            assert!(!host.join(relative).exists());
        }
    }
}

const BEGIN: &str = "<!-- Harness managed context -->";
const END: &str = "<!-- End Harness managed context -->";

#[test]
fn setup_removes_only_legacy_managed_instructions() {
    let f = Fixture::new();
    let block = format!("{BEGIN}\nLegacy context.\n{END}");
    let cases = [
        (format!("{block}\n"), None),
        (
            format!("Before.\n\n{block}\n\nAfter.\n"),
            Some("Before.\n\n\n\nAfter.\n"),
        ),
        (
            "User instructions.\n".to_owned(),
            Some("User instructions.\n"),
        ),
        (String::new(), Some("")),
    ];
    for (name, relative) in INSTRUCTIONS {
        for (index, (original, expected)) in cases.iter().enumerate() {
            let host = f.base.join(name).join(index.to_string());
            let path = host.join(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(&path, original).unwrap();
            for _ in 0..2 {
                f.call(&setup(name, &host));
                match expected {
                    Some(content) => assert_eq!(fs::read_to_string(&path).unwrap(), *content),
                    None => assert!(!path.exists()),
                }
            }
        }
    }
}

#[test]
fn setup_preserves_malformed_instruction_blocks() {
    let f = Fixture::new();
    for (name, relative) in INSTRUCTIONS {
        let host = f.base.join(name);
        let path = host.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        for original in [
            BEGIN,
            END,
            &format!("{END}{BEGIN}"),
            &format!("{BEGIN}{END}{BEGIN}{END}"),
        ] {
            fs::write(&path, original).unwrap();
            assert_eq!(f.error(&setup(name, &host))["code"], "invalid_integration");
            assert_eq!(fs::read_to_string(&path).unwrap(), original);
        }
    }
}

#[test]
fn setup_registers_hooks_and_commands_deliver_scoped_context() {
    let f = Fixture::new();
    let host = f.base.join("host");
    let hooks = host.join(".codex/hooks.json");
    fs::create_dir_all(hooks.parent().unwrap()).unwrap();
    let existing = json!({"description":"User hooks","hooks":{
       "SessionStart":[{"matcher":"resume","hooks":[{"type":"command","command":"printf existing"}]}],
       "Stop":[{"hooks":[{"type":"command","command":"printf finished"}]}]
    }});
    fs::write(&hooks, existing.to_string()).unwrap();
    let prepared = f.call(&setup("codex", &host));
    assert_eq!(Path::new(text(&prepared["hook_file"])), hooks);
    let once = fs::read(&hooks).unwrap();
    f.call(&setup("codex", &host));
    assert_eq!(fs::read(&hooks).unwrap(), once);
    let registered: Value = serde_json::from_slice(&once).unwrap();
    assert_eq!(registered["description"], existing["description"]);
    let handlers = &registered["hooks"];
    assert_eq!(handlers["Stop"], existing["hooks"]["Stop"]);
    assert_eq!(
        handlers["SessionStart"][0],
        existing["hooks"]["SessionStart"][0]
    );
    assert_eq!(items(&handlers["SessionStart"]).len(), 2);
    assert_eq!(items(&handlers["PostToolUse"]).len(), 1);
    let mut legacy = registered.clone();
    for event in ["SessionStart", "PostToolUse"] {
        let group = legacy["hooks"][event]
            .as_array_mut()
            .unwrap()
            .last_mut()
            .unwrap();
        let command = &mut group["hooks"][0]["command"];
        assert!(text(command).ends_with(" hook --host codex"));
        *command = json!(text(command).strip_suffix(" --host codex").unwrap());
    }
    fs::write(&hooks, legacy.to_string()).unwrap();
    f.call(&setup("codex", &host));
    assert_eq!(fs::read(&hooks).unwrap(), once);

    let invoke = |event: &str, env: &[(&str, &str)]| -> Value {
        let last = items(&handlers[event]).last().unwrap();
        let command = text(&last["hooks"][0]["command"]);
        let mut hook = f
            .program("/bin/sh")
            .args(["-c", command])
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        write!(
            hook.stdin.take().unwrap(),
            "{}",
            json!({"hook_event_name":event})
        )
        .unwrap();
        let output = hook.wait_with_output().unwrap();
        assert!(output.status.success());
        serde_json::from_slice(&output.stdout).unwrap()
    };
    let start = invoke("SessionStart", &[]);
    let context = &start["hookSpecificOutput"];
    assert_eq!(context["hookEventName"], "SessionStart");
    let expected = format!(
        "{}\n\nHarness CLI: `{}`.\n",
        include_str!("../instructions/global.md").trim(),
        f.root.join("bin/harness").display()
    );
    assert_eq!(context["additionalContext"], expected);
    assert!(!host.join(".codex/AGENTS.md").exists());
    assert_eq!(invoke("PostToolUse", &[]), json!({}));

    #[cfg(feature = "fixtures")]
    {
        let run = f.start("reply");
        let state = f.wait(&run, |s| s["state"] == "waiting");
        let actor = text(&state["participants"][0]["id"]);
        let tokens: Value = serde_json::from_slice(
            &fs::read(f.root.join(".runtime").join(&run).join("credentials.json")).unwrap(),
        )
        .unwrap();
        let env = [
            ("HARNESS_RUN", run.as_str()),
            ("HARNESS_ACTOR", actor),
            ("HARNESS_ACTOR_TOKEN", text(&tokens[actor])),
        ];
        let sent = f.call(&[
            "message",
            "send",
            &run,
            "--to",
            actor,
            "--text",
            "Private task context.",
        ]);
        let message = text(&sent["message"]);
        let notice = invoke("PostToolUse", &env);
        let body = text(&notice["hookSpecificOutput"]["additionalContext"]);
        assert!(body.contains(message));
        assert!(!body.contains("Private task context."));
        for action in ["read", "ack"] {
            Fixture::execute(f.command().args(["message", action, message]).envs(env));
        }
        assert_eq!(invoke("PostToolUse", &env), json!({}));
    }
}

#[test]
fn setup_does_not_replace_malformed_existing_hooks() {
    let f = Fixture::new();
    let host = f.base.join("host");
    let hooks = host.join(".codex/hooks.json");
    fs::create_dir_all(hooks.parent().unwrap()).unwrap();
    for value in [
        json!([]),
        json!({"hooks":[]}),
        json!({"hooks":{"SessionStart":[null]}}),
    ] {
        let original = value.to_string();
        fs::write(&hooks, &original).unwrap();
        assert_eq!(
            f.error(&setup("codex", &host))["code"],
            "invalid_integration"
        );
        assert_eq!(fs::read_to_string(&hooks).unwrap(), original);
    }
}

/// Another plugin installation: its own instructions and, when copied, its own executable.
struct Installation {
    root: PathBuf,
    binary: PathBuf,
}

impl Installation {
    fn new(f: &Fixture, name: &str) -> Self {
        let root = f.base.join(name);
        fs::create_dir_all(root.join("instructions")).unwrap();
        fs::write(
            root.join("instructions/global.md"),
            format!("Rules of {name}.\n"),
        )
        .unwrap();
        let binary = root.join("harness");
        // A child holds the write descriptor, so a parallel test's fork cannot inherit it
        // and make the copy "text file busy" on Linux.
        let copied = Command::new("cp")
            .arg(env!("CARGO_BIN_EXE_harness"))
            .arg(&binary)
            .status()
            .unwrap();
        assert!(copied.success());
        Self { root, binary }
    }

    fn run(&self, f: &Fixture) -> Command {
        let mut command = f.program(self.binary.to_str().unwrap());
        command.env("HARNESS_PLUGIN_ROOT", &self.root);
        command
    }

    fn setup(&self, f: &Fixture) {
        Fixture::execute(self.run(f).args(["--json", "setup"]));
    }
}

fn session_start(command: &mut Command, source: &str) -> String {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let payload = json!({"hook_event_name":"SessionStart","source":source});
    write!(child.stdin.take().unwrap(), "{payload}").unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    text(&value["hookSpecificOutput"]["additionalContext"]).to_owned()
}

fn claude_start(f: &Fixture, from: &Installation, source: &str) -> String {
    session_start(from.run(f).args(["hook", "--host", "claude"]), source)
}

#[test]
fn session_start_keeps_the_installation_selected_by_setup() {
    let f = Fixture::new();
    let host = f.base.join("codex-host");
    let old = Installation::new(&f, "old");
    let new = Installation::new(&f, "new");
    let launcher = f.root.join("bin/harness");
    Fixture::execute(new.run(&f).arg("--json").args(setup("codex", &host)));
    let selected = fs::read_to_string(&launcher).unwrap();
    let hooks: Value =
        serde_json::from_slice(&fs::read(host.join(".codex/hooks.json")).unwrap()).unwrap();
    let command = text(&hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"]);
    for source in ["startup", "resume", "clear", "compact"] {
        let context = claude_start(&f, &old, source);
        assert!(context.starts_with("Rules of old."), "{source}: {context}");
        assert_eq!(fs::read_to_string(&launcher).unwrap(), selected, "{source}");
        let context = session_start(f.program("/bin/sh").args(["-c", command]), source);
        assert!(context.starts_with("Rules of new."), "{source}: {context}");
    }
}

#[test]
fn session_start_restores_only_a_missing_or_unusable_launcher() {
    let f = Fixture::new();
    let caller = Installation::new(&f, "caller's plugin");
    let launcher = f.root.join("bin/harness");
    type Damage<'a> = &'a dyn Fn(&Installation);
    let breakages: [(&str, Damage); 5] = [
        ("missing launcher", &|_| fs::remove_file(&launcher).unwrap()),
        ("deleted root", &|selected| {
            fs::remove_file(selected.root.join("instructions/global.md")).unwrap()
        }),
        ("deleted executable", &|selected| {
            fs::remove_file(&selected.binary).unwrap()
        }),
        ("not executable", &|selected| {
            fs::set_permissions(&selected.binary, fs::Permissions::from_mode(0o644)).unwrap()
        }),
        ("unreadable values", &|_| {
            fs::write(&launcher, "#!/bin/sh\n# Harness managed launcher\n").unwrap()
        }),
    ];
    for (case, damage) in breakages {
        // Quoted paths must read back, or a healthy selection would be replaced. Each case
        // gets its own copy: macOS can kill a binary that was rewritten after it ran.
        let selected = Installation::new(&f, &format!("someone's {case}"));
        selected.setup(&f);
        let healthy = fs::read_to_string(&launcher).unwrap();
        claude_start(&f, &caller, "startup");
        assert_eq!(fs::read_to_string(&launcher).unwrap(), healthy, "{case}");
        damage(&selected);
        claude_start(&f, &caller, "resume");
        let mut through_launcher = f.program(launcher.to_str().unwrap());
        let context = session_start(through_launcher.arg("hook"), "startup");
        assert!(
            context.starts_with("Rules of caller's plugin."),
            "{case}: {context}"
        );
    }
    let foreign = "#!/bin/sh\nexit 0\n";
    fs::write(&launcher, foreign).unwrap();
    assert_eq!(
        Fixture::reject(caller.run(&f).args(["--json", "setup"]))["code"],
        "path_in_use"
    );
    assert_eq!(fs::read_to_string(&launcher).unwrap(), foreign);
}

#[test]
fn session_start_judges_a_tagged_release_launcher_by_its_target() {
    let f = Fixture::new();
    let caller = Installation::new(&f, "caller");
    let launcher = f.root.join("bin/harness");
    let target = f.base.join("someone's release/bin/harness");
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::write(&target, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&target, fs::Permissions::from_mode(0o755)).unwrap();
    // The v0.1.0 format: no plugin root, and apostrophes quoted as Python's shlex does.
    let released = format!(
        "#!/bin/sh\n# Harness managed launcher\nexport HARNESS_PYTHON=/usr/bin/python3\nexport HARNESS_ROOT=\"${{HARNESS_ROOT:-{}}}\"\nexec '{}' \"$@\"\n",
        f.root.display(),
        target.to_str().unwrap().replace('\'', "'\"'\"'")
    );
    fs::write(&launcher, &released).unwrap();
    claude_start(&f, &caller, "startup");
    assert_eq!(fs::read_to_string(&launcher).unwrap(), released);
    fs::remove_file(&target).unwrap();
    claude_start(&f, &caller, "resume");
    let mut through_launcher = f.program(launcher.to_str().unwrap());
    let context = session_start(through_launcher.arg("hook"), "startup");
    assert!(context.starts_with("Rules of caller."), "{context}");
}

#[test]
fn setup_alone_moves_the_selection_in_either_direction() {
    let f = Fixture::new();
    let old = Installation::new(&f, "old");
    let new = Installation::new(&f, "new");
    let launcher = f.root.join("bin/harness");
    let through_launcher = || {
        let mut command = f.program(launcher.to_str().unwrap());
        session_start(command.arg("hook"), "startup")
    };
    old.setup(&f);
    let saved = fs::read_to_string(&launcher).unwrap();
    // Upgrade, then roll back. The installation left behind starts afterwards.
    for (chosen, left, rules) in [(&new, &old, "Rules of new."), (&old, &new, "Rules of old.")] {
        chosen.setup(&f);
        claude_start(&f, left, "resume");
        assert!(through_launcher().starts_with(rules));
    }
    new.setup(&f);
    fs::write(&launcher, &saved).unwrap();
    claude_start(&f, &new, "compact");
    assert_eq!(fs::read_to_string(&launcher).unwrap(), saved);
    assert!(through_launcher().starts_with("Rules of old."));
    // Session start leaves a readable selection's own mode alone; setup repairs it.
    fs::set_permissions(&launcher, fs::Permissions::from_mode(0o644)).unwrap();
    let mode = || fs::metadata(&launcher).unwrap().permissions().mode() & 0o777;
    claude_start(&f, &new, "startup");
    assert_eq!(mode(), 0o644);
    old.setup(&f);
    assert_eq!(mode(), 0o755);
}

const UNASSIGNED: &[&str] = &[
    "--environment",
    "app",
    "run",
    "start",
    "--resource",
    "source",
    "--text",
    "Inspect the assigned code.",
    "--autonomous",
];

#[test]
fn new_install_has_no_model_defaults_and_requires_a_launch_selection() {
    let f = Fixture::new();
    let settings = f.call(&["config", "show"]);
    let keys = settings["settings"].as_object().unwrap();
    assert!(keys.contains_key("version") && keys.contains_key("limits"));
    assert_eq!(keys.len(), 2);
    for partial in [
        &[][..],
        &["--provider", "codex"],
        &[
            "--provider",
            "claude",
            "--model",
            "fixture-model",
            "--effort",
            "low",
        ],
    ] {
        assert_eq!(
            f.error(&[UNASSIGNED, partial].concat())["code"],
            "invalid_selection"
        );
    }
    assert_eq!(f.call(&["run", "list"])["runs"], json!([]));
}

#[test]
fn removing_legacy_profiles_preserves_unrelated_settings_and_checks_revision() {
    let f = Fixture::new();
    let path = f.root.join("config.json");
    let mut legacy: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    legacy["profiles"] = json!({"custom":{"model":"old-choice"}});
    legacy["defaults"] = json!({"scout":"custom"});
    legacy["extension"] = json!({"keep":true});
    fs::write(&path, legacy.to_string()).unwrap();
    let current = f.call(&["config", "show"]);
    assert_eq!(f.error(UNASSIGNED)["code"], "invalid_selection");
    let mut replacement = current["settings"].clone();
    for key in ["profiles", "defaults"] {
        replacement.as_object_mut().unwrap().remove(key).unwrap();
    }
    let file = f.file("replacement.json", replacement.clone());
    let args = [
        "config",
        "write",
        "--file",
        &file,
        "--revision",
        text(&current["revision"]),
    ];
    assert_eq!(f.call(&args)["settings"]["extension"], json!({"keep":true}));
    assert_eq!(f.error(&args)["code"], "conflict");
    f.call(&["setup"]);
    assert_eq!(f.call(&["config", "show"])["settings"], replacement);
}

fn choice(host: &str) -> Value {
    json!({"provider":host,"model":"fixture-model","effort":"medium","reason":"This fixture can verify the assigned observable behavior."})
}

fn workflow(f: &Fixture, mode: &str) {
    let path = "environments/app/work/feature/module.md";
    if !f.root.join(path).exists() {
        f.call(&[
            "record",
            "write",
            path,
            "--text",
            "# Module\n\nImplement the observable contract.",
        ]);
    }
    let mut definition = f.call(
        &[
            APP,
            &[
                "workflow",
                "template",
                "--mode",
                mode,
                "--module",
                "api",
                "--resource",
                "source",
                "--context",
                path,
            ],
        ]
        .concat(),
    )["definition"]
        .take();
    definition["integration"]["selection"] = choice("codex");
    let nodes = &mut definition["modules"][0]["nodes"];
    nodes["coordinator"]["selection"] = choice("codex");
    nodes["worker"]["selection"] = choice("claude");
    f.call(
        &[
            APP,
            &[
                "workflow",
                "create",
                mode,
                "--file",
                &f.file(&format!("{mode}.json"), definition),
            ],
        ]
        .concat(),
    );
}

#[test]
fn workflow_template_requires_choices_before_it_can_be_saved() {
    let f = Fixture::new();
    let definition = f.call(&[
        "workflow",
        "template",
        "--mode",
        "develop",
        "--module",
        "api",
        "--resource",
        "source",
    ])["definition"]
        .take();
    assert!(definition["integration"]["selection"].is_null());
    assert!(
        definition["modules"][0]["nodes"]
            .as_object()
            .unwrap()
            .values()
            .all(|node| node["selection"].is_null())
    );
    let file = f.file("unassigned.json", definition);
    let error = f.error(&[APP, &["workflow", "create", "unassigned", "--file", &file]].concat());
    assert_eq!(error["code"], "invalid_selection");
    assert!(
        !f.root
            .join("environments/app/work/feature/workflows/unassigned.json")
            .exists()
    );
}

#[test]
fn capture_retrieve_and_synthesize_through_record_operations() {
    let f = Fixture::new();
    let capture = f.call(&[
        "--environment",
        "app",
        "memory",
        "capture",
        "--title",
        "Timeout observation",
        "--text",
        "Checkout retries require a bounded timeout.",
        "--source",
        "Observed endpoint test",
    ]);
    let search = |query: &str, extra: &[&str]| {
        f.call(
            &[
                &["--environment", "app", "memory", "search", "--query", query][..],
                extra,
            ]
            .concat(),
        )["items"]
            .take()
    };
    assert_eq!(search("timeout", &[]), json!([]));
    assert_eq!(items(&search("timeout", &["--captures"])).len(), 1);
    let note = f.call(&["--environment","app","memory","put","checkout","--text","# Checkout retries\n\nBound retries by the request deadline.\n\n## Source\n\nObserved endpoint test."]);
    assert_eq!(items(&search("retries", &[])).len(), 1);
    f.call(&[
        "record",
        "delete",
        text(&capture["path"]),
        "--revision",
        text(&capture["revision"]),
    ]);
    assert!(
        text(&f.call(&["record", "read", text(&note["path"])])["content"])
            .contains("request deadline")
    );
    assert_eq!(
        f.call(&["memory", "search", "--global", "--query", "retries"])["items"],
        json!([])
    );
}

#[test]
fn concurrent_record_updates_detect_conflict() {
    let f = Fixture::new();
    let path = "environments/app/work/feature/decision.md";
    let old = f.call(&["record", "write", path, "--text", "# Decision\n\nOriginal."]);
    let race = |target: &str, revision: &str, first: &str, second: &str| {
        let write = |file: &str, body: &str| {
            Fixture::response(f.command().args([
                "record",
                "write",
                file,
                "--text",
                body,
                "--revision",
                revision,
            ]))
        };
        let responses = thread::scope(|scope| {
            let one = scope.spawn(|| write(path, first));
            let two = scope.spawn(|| write(target, second));
            [one.join().unwrap(), two.join().unwrap()]
        });
        assert_eq!(
            responses.iter().filter(|v| v["ok"] == true).count(),
            1,
            "{responses:?}"
        );
        assert_eq!(
            responses
                .iter()
                .filter(|v| v["error"]["code"] == "conflict")
                .count(),
            1,
            "{responses:?}"
        );
    };
    race(
        path,
        text(&old["revision"]),
        "# Decision\n\nOne.",
        "# Decision\n\nTwo.",
    );
    let current = f.call(&["record", "read", path]);
    assert!(matches!(
        text(&current["content"]),
        "# Decision\n\nOne.\n" | "# Decision\n\nTwo.\n"
    ));
    let alias = path.replace("decision.md", "Decision.md");
    if f.root.join(&alias).exists() {
        race(
            &alias,
            text(&current["revision"]),
            "# Decision\n\nCanonical.",
            "# Decision\n\nAlias.",
        );
    }
}

#[test]
fn path_boundaries_and_pagination() {
    let f = Fixture::new();
    symlink(
        &f.base,
        f.root.join("environments/app/work/feature/outside"),
    )
    .unwrap();
    for path in [
        "../escape.md",
        "environments/app/work/feature/outside/escape.md",
    ] {
        assert_eq!(
            f.error(&["record", "write", path, "--text", "# Escape"])["code"],
            "invalid_path"
        );
    }
    assert!(!f.base.join("escape.md").exists());
    let canonical = "environments/app/work/feature/work.md";
    assert_eq!(
        f.call(&["record", "read", canonical, "--limit", "1"])["content"],
        "#"
    );
    assert_eq!(items(&f.call(&["environment", "list"])["items"]).len(), 1);
    let current = f.call(&["record", "read", canonical]);
    let revision = text(&current["revision"]);
    for alias in [
        canonical.replace("/app/", "//app/"),
        format!("./{canonical}"),
    ] {
        for args in [
            &["record", "read", &alias][..],
            &[
                "record",
                "write",
                &alias,
                "--text",
                "# Overwrite",
                "--revision",
                revision,
            ],
            &["record", "delete", &alias, "--revision", revision],
        ] {
            assert_eq!(f.error(args)["code"], "invalid_path");
        }
    }
    assert_eq!(f.call(&["record", "read", canonical])["revision"], revision);
}

#[test]
fn worktree_files_are_outside_record_operations() {
    let f = Fixture::new();
    let area = "environments/app/code/repositories/source/worktrees";
    let checkout = f.root.join(area).join("delivery");
    fs::create_dir_all(&checkout).unwrap();
    let content = b"# Application\n\nCheckout boundary evidence.\n";
    let path = format!("{area}/delivery/README.md");
    fs::write(f.root.join(&path), content).unwrap();
    fs::write(checkout.join("binary.md"), [255]).unwrap();
    let record = f.call(&[
        "record",
        "write",
        "environments/app/code/repositories/source/notes.md",
        "--text",
        "# Repository context\n\nCheckout boundary evidence.",
    ]);
    for args in [
        &["record", "read", &path][..],
        &[
            "record",
            "write",
            &format!("{area}/delivery/new.md"),
            "--text",
            "# Application change",
        ],
        &[
            "record",
            "delete",
            &path,
            "--revision",
            &format!("{:x}", Sha256::digest(content)),
        ],
        &["record", "list", "--prefix", area],
        &["record", "search", "--prefix", area],
    ] {
        assert_eq!(f.error(args)["code"], "invalid_path");
    }
    assert_eq!(&fs::read(f.root.join(&path)).unwrap(), content);
    assert!(!checkout.join("new.md").exists());
    let found = f.call(&[
        "record",
        "search",
        "--prefix",
        "environments/app",
        "--query",
        "boundary evidence",
    ]);
    assert_eq!(items(&found["items"]).len(), 1);
    assert_eq!(found["items"][0]["path"], record["path"]);
    let alias = path
        .replace("/code/", "/Code/")
        .replace("/worktrees/", "/Worktrees/");
    if f.root.join(&alias).exists() {
        assert_eq!(f.error(&["record", "read", &alias])["code"], "invalid_path");
    }
}

#[test]
fn environment_archive_preserves_embedded_git_worktrees() {
    let f = Fixture::new();
    let git = |args: &[&str]| {
        let out = f
            .program("git")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "user.name=Harness test",
                "-c",
                "user.email=harness-test@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8(out.stdout).unwrap()
    };
    git(&["init", "-q"]);
    git(&["commit", "--allow-empty", "-qm", "Initial fixture"]);
    let checkout = f
        .root
        .join("environments/app/code/repositories/source/worktrees/delivery");
    let path = checkout.to_str().unwrap();
    git(&["worktree", "add", "-qb", "delivery", path]);
    assert_eq!(
        f.error(&["environment", "archive", "app"])["code"],
        "in_use"
    );
    assert!(checkout.join(".git").is_file());
    assert!(f.root.join("environments/app/environment.md").is_file());
    assert!(git(&["worktree", "list", "--porcelain"]).contains(path));
    git(&["worktree", "remove", path]);
    let archive = f.call(&["environment", "archive", "app"]);
    assert!(!f.root.join("environments/app").exists());
    assert!(
        f.root
            .join(text(&archive["archived"]))
            .join("work/feature/work.md")
            .is_file()
    );
    assert!(!git(&["worktree", "list", "--porcelain"]).contains(path));
}

#[test]
fn invalid_json_shapes_return_structured_errors_without_partial_writes() {
    let f = Fixture::new();
    let config = f.root.join("config.json");
    let before = fs::read(&config).unwrap();
    let current = f.call(&["config", "show"]);
    for (input, code) in [
        (json!([]), "invalid_config"),
        (Value::Null, "invalid_config"),
        (json!({"version":1,"limits":[]}), "invalid_limits"),
    ] {
        let file = f.file("config.json", input);
        assert_eq!(
            f.error(&[
                "config",
                "write",
                "--file",
                &file,
                "--revision",
                text(&current["revision"])
            ])["code"],
            code
        );
    }
    assert_eq!(fs::read(config).unwrap(), before);
    workflow(&f, "develop");
    let read = [APP, &["workflow", "read", "develop"]].concat();
    let original = f.call(&read)["definition"].take();
    let invalid = |definition: Value, code: &str| {
        let file = f.file("invalid.json", definition);
        assert_eq!(
            f.error(&[
                "--environment",
                "app",
                "workflow",
                "validate",
                "--file",
                &file
            ])["code"],
            code
        );
    };
    invalid(json!([]), "invalid_workflow");
    for (field, value, code) in [
        ("modules", json!([null]), "invalid_workflow"),
        ("limits", json!([]), "invalid_limits"),
        ("integration", json!([]), "invalid_workflow"),
    ] {
        let mut input = original.clone();
        input[field] = value;
        invalid(input, code);
    }
    let mut missing_reason = choice("codex");
    missing_reason["reason"] = json!("");
    let mut invalid_effort = choice("codex");
    invalid_effort["effort"] = json!(false);
    for value in [
        Value::Null,
        json!([]),
        json!({}),
        missing_reason,
        invalid_effort,
    ] {
        let mut input = original.clone();
        input["modules"][0]["nodes"]["worker"]["selection"] = value;
        invalid(input, "invalid_selection");
    }
    for (field, value) in [
        ("nodes", json!({"coordinator":null,"worker":{}})),
        ("edges", json!([null])),
        ("resource", json!([])),
        ("depends_on", json!([null])),
    ] {
        let mut input = original.clone();
        input["modules"][0][field] = value;
        invalid(input, "invalid_workflow");
    }
    assert_eq!(f.call(&read)["definition"], original);
}

#[cfg(feature = "fixtures")]
mod managed {
    use super::*;
    use rusqlite::Connection;
    use std::{
        os::unix::fs::PermissionsExt,
        process::Command,
        time::{Duration, Instant},
    };

    fn assert_no_transport(dir: &Path) {
        for entry in fs::read_dir(dir).unwrap() {
            let entry = entry.unwrap();
            let kind = entry.file_type().unwrap();
            if kind.is_dir() {
                assert_no_transport(&entry.path());
            } else if kind.is_file() {
                let bytes = match fs::read(entry.path()) {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue, // transient SQLite journal
                    Err(e) => panic!("Cannot inspect {}: {e}", entry.path().display()),
                };
                let marker = b"fixture-private-";
                assert!(
                    !bytes.windows(marker.len()).any(|window| window == marker),
                    "Raw provider event retained in {}",
                    entry.path().display()
                );
            }
        }
    }

    #[test]
    fn model_choice_reaches_each_provider_without_fallback_or_raw_transport_retention() {
        let f = Fixture::new();
        f.limits(json!({"seconds":10}));
        for (provider, model, effort) in [
            ("codex", "selected-codex", "high"),
            ("claude", "selected-claude", "low"),
        ] {
            let key = f.start_with(
                "selection",
                &[
                    "--provider",
                    provider,
                    "--model",
                    model,
                    "--effort",
                    effort,
                    "--autonomous",
                ],
            );
            let state = f.wait(&key, |s| s["state"] == "waiting");
            let p = &state["participants"][0];
            assert_eq!(p["selection"]["provider"], provider);
            assert_eq!(p["selection"]["model"], model);
            assert_eq!(p["selection"]["effort"], effort);
            let result = f.call(&["run", "result", &key, text(&p["id"])]);
            let actual: Value = serde_json::from_str(text(&result["content"])).unwrap();
            assert_eq!(
                actual,
                json!({"provider":provider,"model":model,"effort":effort})
            );
            assert_eq!(state["limits"]["max_attempts"], 1);
            assert_eq!(state["limits"]["concurrency"], 1);
            assert_eq!(state["limits"]["seconds"], 10);
        }
        f.limits(json!({"seconds":20}));
        let key = f.start_with(
            "fail",
            &[
                "--provider",
                "claude",
                "--model",
                "unavailable-model",
                "--effort",
                "low",
            ],
        );
        let state = f.wait(&key, |s| s["state"] == "waiting");
        assert_eq!(items(&state["attempts"]).len(), 1);
        assert_eq!(state["attempts"][0]["state"], "failed");
        assert_eq!(
            state["participants"][0]["selection"]["model"],
            "unavailable-model"
        );
        assert_no_transport(&f.root);
    }

    #[test]
    fn configured_adapter_links_native_sessions_and_keeps_only_final_evidence() {
        let f = Fixture::new();
        let mut config = f.call(&["config", "show"]);
        config["settings"]["managed_adapters"] =
            json!({"third":env!("CARGO_BIN_EXE_harness-fixture")});
        let file = f.file("adapter.json", config["settings"].take());
        f.call(&[
            "config",
            "write",
            "--file",
            &file,
            "--revision",
            text(&config["revision"]),
        ]);
        for ephemeral in [false, true] {
            let mut args = vec![
                "--provider",
                "third",
                "--model",
                "third-model",
                "--effort",
                "low",
                "--text",
                "Inspect the custom adapter.",
            ];
            if ephemeral {
                args.push("--ephemeral");
            }
            let key = f.start_with("reply", &args);
            let state = f.wait(&key, |s| s["state"] == "waiting");
            let attempt = &state["attempts"][0];
            assert_eq!(attempt["state"], "complete", "{state}");
            assert_eq!(attempt["usage"], json!({"input_tokens":3}));
            assert_eq!(attempt["session_id"].is_null(), ephemeral);
            if !ephemeral {
                let linked = f.call(&[
                    "--environment",
                    "app",
                    "session",
                    "show",
                    text(&attempt["session_id"]),
                ]);
                assert_eq!(linked["session"]["native_id"], "third-session");
                assert_eq!(linked["session"]["host"], "third");
            }
            let result = f.call(&["run", "result", &key, text(&attempt["participant_id"])]);
            assert_eq!(result["content"], "Adapter result.");
            let notification = format!("m-result-{}", text(&attempt["id"]));
            assert_eq!(
                f.call(&["message", "read", &notification])["body"],
                result["content"]
            );
        }
        assert_no_transport(&f.root);
    }

    #[test]
    fn exit_success_requires_explicit_acceptance_and_message_receipts() {
        let f = Fixture::new();
        f.limits(json!({}));
        let key = f.start("reply");
        let state = f.wait(&key, |s| s["state"] == "waiting");
        let p = text(&state["participants"][0]["id"]);
        let result = f.call(&["run", "result", &key, p]);
        assert_eq!(result["content"], "Fixture result verified.");
        let sent = f.call(&[
            "message",
            "send",
            &key,
            "--to",
            "operator",
            "--text",
            "Inspect this result.",
        ]);
        let id = text(&sent["message"]);
        assert_eq!(f.error(&["message", "ack", id])["code"], "not_read");
        for (action, field) in [("read", "read_at"), ("ack", "acknowledged")] {
            let one = f.call(&["message", action, id]);
            let two = f.call(&["message", action, id]);
            assert!(one[field].is_number());
            assert_eq!(one[field], two[field]);
        }
        let decide = [
            "run",
            "decide",
            &key,
            "--event",
            "accept",
            "--reason",
            "Verified the contract.",
            "--revision",
        ];
        let stale = (state["revision"].as_i64().unwrap() + 1).to_string();
        assert_eq!(
            f.error(&[&decide[..], &[&stale]].concat())["code"],
            "conflict"
        );
        f.call(&[&decide[..], &[&state["revision"].to_string()]].concat());
        assert_eq!(f.call(&["run", "status", &key])["state"], "accepted");
    }

    fn by_role<'a>(state: &'a Value, role: &str) -> &'a Value {
        items(&state["participants"])
            .iter()
            .find(|p| p["role"] == role)
            .unwrap()
    }

    fn finish_graph(f: &Fixture, run: &str) -> Value {
        let state = f.wait_for(run, 25, |s| {
            matches!(
                s["state"].as_str(),
                Some("accepted" | "failed" | "expired" | "interrupted")
            )
        });
        assert_eq!(state["state"], "accepted", "{state}");
        assert_eq!(by_role(&state, "worker")["rounds"], 3);
        state
    }

    #[test]
    fn both_graphs_correct_and_accept_through_public_tools() {
        let f = Fixture::new();
        f.limits(json!({"seconds":45}));
        for mode in ["develop", "review"] {
            workflow(&f, mode);
            let key = f.start_with("graph", &["--workflow", mode]);
            let state = finish_graph(&f, &key);
            assert!(items(&state["attempts"]).len() <= 12);
        }
    }

    #[test]
    fn graph_handles_fast_results_and_integration_helpers() {
        let f = Fixture::new();
        f.limits(json!({"seconds":45,"max_attempts":16}));
        workflow(&f, "develop");
        for mode in ["graph-race", "graph-helpers", "graph-helper-retry"] {
            let key = f.start_with(mode, &["--workflow", "develop"]);
            let state = finish_graph(&f, &key);
            if mode == "graph-race" {
                continue;
            }
            let helper = by_role(&state, "helper");
            assert_eq!(helper["state"], "complete");
            assert_eq!(helper["read_only"], true);
            assert_eq!(
                helper["selection"],
                json!({
                    "provider":"claude","model":"fixture-helper","effort":"low",
                    "reason":"A bounded economical check with a clear fixture result."
                })
            );
            if mode == "graph-helper-retry" {
                let states = items(&state["attempts"])
                    .iter()
                    .filter(|a| a["participant_id"] == helper["id"])
                    .map(|a| text(&a["state"]))
                    .collect::<Vec<_>>();
                assert_eq!(states, ["failed", "complete"]);
                // The contract can be accepted before the controller's last reply is delivered.
                f.wait(&key, |s| {
                    items(&s["attempts"]).iter().all(|a| a["ended"].is_number())
                });
                let trial = f.call(&[
                    "--environment",
                    "app",
                    "eval",
                    "prepare",
                    "lead-ownership",
                    "--variant",
                    "retry",
                    "--conditions",
                    "fixture",
                ]);
                f.call(&[
                    "--environment",
                    "app",
                    "eval",
                    "record",
                    text(&trial["trial"]),
                    "--run",
                    &key,
                    "--outcome",
                    "pass",
                    "--evidence",
                    "One explicit retry restored the required result.",
                ]);
                let report = f.call(&[
                    "--environment",
                    "app",
                    "eval",
                    "evidence",
                    "lead-ownership",
                    "--brief",
                ]);
                let costs = &report["items"][0]["performance"];
                assert_eq!(costs["retries"]["total"], 1);
                assert_eq!(costs["strategies"]["graph"], 1);
                assert!(costs["cost_per_pass_usd"].is_null());
            }
        }
    }

    #[test]
    fn cancelled_workflow_can_resume_and_explicitly_retry_interrupted_worker() {
        let f = Fixture::new();
        f.limits(json!({"seconds":45,"attempt_seconds":10,"max_attempts":16}));
        workflow(&f, "develop");
        let key = f.start_with("graph-resume", &["--workflow", "develop"]);
        let before = f.wait(&key, |_| f.project.join("worker-started").exists());
        f.call(&["run", "stop", &key]);
        let mut saved = f.call(&[APP, &["workflow", "read", "develop"]].concat());
        saved["definition"]["modules"][0]["nodes"]["worker"]["selection"]["model"] =
            json!("next-execution-model");
        let file = f.file("next-workflow.json", saved["definition"].take());
        f.call(
            &[
                APP,
                &[
                    "workflow",
                    "write",
                    "develop",
                    "--file",
                    &file,
                    "--revision",
                    text(&saved["revision"]),
                ],
            ]
            .concat(),
        );
        fs::write(f.project.join("allow-worker"), "").unwrap();
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let response = Fixture::response(f.command().args([
                "run",
                "resume",
                &key,
                "--reason",
                "The user requested continuation.",
            ]));
            if response["data"]["state"] == "active" {
                break;
            }
            assert_eq!(response["error"]["code"], "in_use", "{response}");
            assert!(
                Instant::now() < end,
                "Previous supervisor did not finish cancellation"
            );
            thread::sleep(Duration::from_millis(50));
        }
        let after = finish_graph(&f, &key);
        assert_eq!(after["deadline"], before["deadline"]);
        let choices = |state: &Value| {
            items(&state["participants"])
                .iter()
                .map(|p| (text(&p["id"]).to_owned(), p["selection"].clone()))
                .collect::<std::collections::BTreeMap<_, _>>()
        };
        assert_eq!(choices(&before), choices(&after));
        assert!(
            items(&after["attempts"])
                .iter()
                .any(|a| a["state"] == "interrupted")
        );
    }

    fn db(f: &Fixture) -> Connection {
        Connection::open(f.root.join("state.sqlite")).unwrap()
    }

    fn supervisor(f: &Fixture, key: &str) -> Option<i32> {
        db(f)
            .query_row(
                "SELECT supervisor_pid FROM runs WHERE id = ?",
                [key],
                |row| row.get(0),
            )
            .unwrap()
    }

    fn signal(pid: i32, name: &str) {
        assert!(pid > 1);
        let out = Command::new("kill")
            .args([name, &pid.to_string()])
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "Signal {name} to fixture PID {pid} failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn stopped(pid: i32) -> bool {
        let ps = Command::new("ps")
            .args(["-p", &pid.to_string(), "-o", "stat="])
            .output()
            .unwrap();
        assert!(
            ps.stderr.is_empty(),
            "{}",
            String::from_utf8_lossy(&ps.stderr)
        );
        let status = String::from_utf8_lossy(&ps.stdout);
        status.trim().is_empty() || status.trim().starts_with('Z')
    }

    fn wait_stopped(pid: i32) {
        let until = Instant::now() + Duration::from_secs(3);
        while !stopped(pid) {
            assert!(Instant::now() < until, "Fixture process {pid} still alive");
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn child_pid(f: &Fixture, key: &str) -> i32 {
        let file = f.project.join("child.pid");
        f.wait(key, |s| {
            s["attempts"][0]["state"] == "running"
                && fs::read_to_string(&file).is_ok_and(|id| !id.is_empty())
        });
        fs::read_to_string(file).unwrap().parse().unwrap()
    }

    #[test]
    fn cancel_stops_descendants_and_does_not_resume_from_message() {
        let f = Fixture::new();
        f.limits(json!({"attempt_seconds":20}));
        let key = f.start("sleep");
        let child = child_pid(&f, &key);
        f.call(&["run", "stop", &key]);
        let state = f.wait(&key, |s| s["state"] == "cancelled");
        f.call(&[
            "message",
            "send",
            &key,
            "--to",
            text(&state["participants"][0]["id"]),
            "--text",
            "Pending context.",
        ]);
        wait_stopped(child);
        assert_eq!(f.call(&["run", "status", &key])["state"], "cancelled");
    }

    #[test]
    fn unavailable_process_identity_interrupts_before_launch_and_allows_recovery() {
        let f = Fixture::new();
        let ps = f.base.join("bin/ps");
        fs::write(&ps, "#!/bin/sh\nexit 1\n").unwrap();
        fs::set_permissions(&ps, fs::Permissions::from_mode(0o755)).unwrap();
        f.limits(json!({}));
        let key = f.start("effect");
        let state = f.wait_for(&key, 5, |s| s["state"] == "interrupted");
        assert!(text(&state["reason"]).contains("ps"), "{state}");
        assert_eq!(state["attempts"], json!([]));
        assert!(!f.project.join("executed_after_stop").exists());
        assert_eq!(supervisor(&f, &key), None);
        let recovered = f.call(&["run", "recover", &key]);
        assert_eq!(recovered["recovered"], true);
        assert_eq!(recovered["relaunched"], false);
    }

    #[test]
    fn deadline_notice_precedes_hard_limit_without_extending_it() {
        let f = Fixture::new();
        f.limits(json!({"seconds":12,"attempt_seconds":3,"max_attempts":1}));
        let key = f.start("sleep");
        let state = f.wait_for(&key, 7, |s| s["state"] == "waiting");
        assert_eq!(items(&state["attempts"]).len(), 1);
        let a = &state["attempts"][0];
        assert_eq!(a["reason"], "Attempt deadline reached");
        let notices = f.call(&[
            "message",
            "inbox",
            &key,
            "--recipient",
            text(&a["participant_id"]),
        ]);
        assert_eq!(items(&notices["messages"]).len(), 1);
        let notice = &notices["messages"][0];
        assert!(notice["created"].as_f64().unwrap() < a["ended"].as_f64().unwrap());
        assert_eq!(notice["sender"], "runtime");
    }

    #[test]
    fn attempt_deadline_and_resumption_share_budget() {
        let f = Fixture::new();
        f.limits(json!({"seconds":20,"attempt_seconds":1,"max_attempts":1}));
        let key = f.start("sleep");
        let state = f.wait(&key, |s| s["state"] == "waiting");
        assert_eq!(state["attempts"][0]["reason"], "Attempt deadline reached");
        assert_eq!(
            f.error(&["run", "resume", &key, "--reason", "Retry requested."])["code"],
            "budget_exhausted"
        );
        assert_eq!(
            f.call(&["run", "status", &key])["deadline"],
            state["deadline"]
        );
    }

    #[test]
    fn attempt_deadline_remains_active_when_provider_does_not_read_stdin() {
        let f = Fixture::new();
        f.limits(json!({"seconds":15,"attempt_seconds":1,"max_attempts":1}));
        let brief = f.file("large.md", "🧪".repeat(32000));
        let start = Instant::now();
        let key = f.start_with("no-stdin", &["--file", &brief]);
        let state = f.wait_for(&key, 6, |s| s["state"] == "waiting");
        assert_eq!(state["attempts"][0]["reason"], "Attempt deadline reached");
        assert!(start.elapsed() < Duration::from_secs(6));
    }

    #[test]
    fn crash_guard_stops_execution_without_relaunch() {
        let f = Fixture::new();
        f.limits(json!({"attempt_seconds":20}));
        let key = f.start("sleep");
        let child = child_pid(&f, &key);
        signal(supervisor(&f, &key).unwrap(), "-KILL");
        let state = f.wait(&key, |s| s["state"] == "interrupted");
        assert_eq!(items(&state["attempts"]).len(), 1);
        wait_stopped(child);
        f.call(&["run", "recover", &key]);
        assert_eq!(
            items(&f.call(&["run", "status", &key])["attempts"]).len(),
            1
        );
    }

    fn guard_pid(supervisor: i32, run: &str) -> i32 {
        let ps = Command::new("ps")
            .args(["-axo", "pid=,ppid=,args="])
            .output()
            .unwrap();
        assert!(
            ps.status.success(),
            "{}",
            String::from_utf8_lossy(&ps.stderr)
        );
        let processes = String::from_utf8(ps.stdout).unwrap();
        processes
            .lines()
            .find_map(|line| {
                let mut fields = line.split_whitespace();
                let pid = fields.next()?.parse::<i32>().ok()?;
                let parent = fields.next()?.parse::<i32>().ok()?;
                (parent == supervisor
                    && fields.any(|word| word == "guard")
                    && fields.any(|word| word == run))
                .then_some(pid)
            })
            .expect("supervisor should have started its guard")
    }

    struct Paused(i32);
    impl Paused {
        fn new(pid: i32) -> Self {
            signal(pid, "-STOP");
            Self(pid)
        }
    }
    impl Drop for Paused {
        fn drop(&mut self) {
            let _ = Command::new("kill")
                .args(["-CONT", &self.0.to_string()])
                .output();
        }
    }

    #[test]
    fn crash_guard_stops_descendants_after_the_group_leader_has_exited() {
        let f = Fixture::new();
        f.limits(json!({"attempt_seconds":20}));
        let key = f.start("orphan");
        let child = child_pid(&f, &key);
        let parent = supervisor(&f, &key).unwrap();
        let leader: i32 = db(&f)
            .query_row("SELECT pid FROM attempts WHERE run_id = ?", [&key], |row| {
                row.get(0)
            })
            .unwrap();
        let guard = Paused::new(guard_pid(parent, &key));
        let _parent = Paused::new(parent);
        fs::write(f.project.join("release-provider"), "").unwrap();
        // Keep the guard paused until the recorded provider has exited and the child is alone.
        wait_stopped(leader);
        assert!(!stopped(child));
        signal(parent, "-KILL");
        drop(guard);
        let state = f.wait(&key, |s| s["state"] == "interrupted");
        assert_eq!(state["attempts"][0]["state"], "interrupted");
        wait_stopped(child);
    }
}

#[test]
fn legacy_transport_is_read_only_and_returns_only_the_final_answer() {
    let f = Fixture::new();
    let legacy = f.root.join(".runtime/r-old");
    fs::create_dir_all(&legacy).unwrap();
    let path = legacy.join("a-old.log");
    let raw = r#"{"type":"thread.started","thread_id":"native-old"}
{"type":"item.completed","item":{"type":"agent_message","text":"private progress"}}
{"type":"item.completed","item":{"type":"agent_message","text":"final answer"}}
{"type":"turn.completed"}
"#;
    fs::write(&path, raw).unwrap();
    let db = rusqlite::Connection::open(f.root.join("state.sqlite")).unwrap();
    db.execute_batch(r#"
        INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
          VALUES('r-old','app','task','accepted',1,5,'{}','{}','fixture');
        INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
          VALUES('p-old','r-old','task','worker','{"provider":"codex"}','[]','.','complete','test','test');
        INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
          VALUES('a-old','r-old','p-old','complete',1,5,'.runtime/r-old/a-old.log');
    "#).unwrap();
    let result = f.call(&["run", "result", "r-old", "p-old"]);
    assert_eq!(result["content"], "final answer");
    assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    assert_eq!(
        f.call(&["--environment", "app", "session", "list"])["items"],
        json!([])
    );
}

#[test]
fn adapter_config_preserves_builtin_names_and_requires_absolute_paths() {
    let f = Fixture::new();
    let mut config = f.call(&["config", "show"]);
    for adapters in [
        json!({"claude":"/local/cli"}),
        json!({"codex":"/local/cli"}),
        json!({"local":"relative"}),
        json!([]),
    ] {
        config["settings"]["managed_adapters"] = adapters;
        let file = f.file("adapters.json", config["settings"].clone());
        assert_eq!(
            f.error(&[
                "config",
                "write",
                "--file",
                &file,
                "--revision",
                text(&config["revision"])
            ])["code"],
            "invalid_config"
        );
    }
}

#[test]
fn plain_output_displays_markdown_and_respects_the_human_format() {
    let f = Fixture::new();
    let output = f
        .raw()
        .args([
            "--plain",
            "record",
            "read",
            "environments/app/work/feature/work.md",
        ])
        .output()
        .unwrap();
    assert!(output.status.success());
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("OK Record read\n") && text.contains("Deliver the feature."));
    assert!(!text.contains('\x1b'));
}
