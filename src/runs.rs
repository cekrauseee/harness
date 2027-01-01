//! Run state, explicit decisions, scoped results and recovery.
use crate::{
    Actor, Home, Input, config, context, db, delegation, fail, files, operator_only, processes,
    providers::{self, Selection},
    read_input, require, string, workflows,
};
use anyhow::Result;
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    collections::HashSet,
    fs,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

#[derive(clap::Subcommand)]
pub enum Command {
    /// Start a bounded assignment or saved graph.
    Start(Start),
    List {
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    Status {
        id: String,
    },
    /// Return status when work yields, the requested event occurs or time runs out.
    Wait {
        id: String,
        /// Limit the wait to 0–60 seconds (default 30, or the run deadline with --unread).
        #[arg(long)]
        seconds: Option<f64>,
        /// Also return if the run revision differs from this value.
        #[arg(long)]
        after: Option<i64>,
        /// Also return as soon as your inbox has unread messages, including existing ones.
        #[arg(long)]
        unread: bool,
    },
    Result {
        id: String,
        participant: String,
        #[arg(long)]
        attempt: Option<String>,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 12000)]
        limit: usize,
    },
    Decide(Decision),
    Stop {
        id: String,
        #[arg(long, default_value = "Stopped by the user.")]
        reason: String,
    },
    Resume {
        id: String,
        #[arg(long)]
        reason: String,
    },
    Recover {
        id: String,
        #[arg(long)]
        confirm_stopped: bool,
    },
    /// Give a focused assignment to a leaf or a lead.
    Spawn(delegation::Assignment),
    Retry(delegation::FollowUp),
    Revise(delegation::FollowUp),
    Dismiss(delegation::FollowUp),
}
#[derive(clap::Args)]
pub struct Start {
    #[command(flatten)]
    input: Input,
    #[command(flatten)]
    selection: Selection,
    #[arg(long)]
    resource: Option<String>,
    #[arg(long)]
    workflow: Option<String>,
    #[arg(long)]
    authorization: Option<String>,
    #[arg(long)]
    autonomous: bool,
    #[arg(long)]
    ephemeral: bool,
}
#[derive(clap::Args)]
pub struct Decision {
    id: String,
    #[arg(long,value_parser=["delegate","request_changes","accept","fail"])]
    event: String,
    #[arg(long)]
    participant: Option<String>,
    #[arg(long)]
    to: Option<String>,
    #[arg(long)]
    context: Vec<String>,
    #[arg(
        long,
        required_unless_present = "reason_file",
        conflicts_with = "reason_file"
    )]
    reason: Option<String>,
    #[arg(long)]
    reason_file: Option<PathBuf>,
    #[arg(long)]
    revision: i64,
}
pub fn active(state: &str) -> bool {
    matches!(state, "active" | "waiting")
}
pub fn directory(home: &Home, id: &str) -> PathBuf {
    home.root.join(".runtime").join(id)
}
pub fn token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}
pub fn participant_key(run: &str, module: &str, node: &str) -> String {
    format!("{run}.{module}.{node}")
}
fn start(home: &Home, args: Start) -> Result<Value> {
    home.ensure()?;
    let env = home.environment()?;
    let work = home.work(env)?;
    let brief = args.input.read()?;
    require(
        brief.trim().chars().count() <= 32000,
        "invalid_prompt",
        "Use a brief up to 32000 characters.",
    )?;
    let authorized = args.authorization.filter(|s| !s.trim().is_empty());
    let config = home.config()?;
    let resources = workflows::resources(home, env)?;
    let selection = args.selection.choice();
    let (kind, mut definition, limits) = if let Some(workflow) = &args.workflow {
        require(
            selection.is_null() && !args.selection.read_only,
            "invalid_selection",
            "Use saved per-node choices.",
        )?;
        require(
            !args.autonomous && authorized.is_some(),
            "authorization_required",
            "Saved workflows require explicit authorization.",
        )?;
        let def = workflows::get(home, workflow)?["definition"].take();
        workflows::validate(home, &def, env)?;
        (
            string(&def, "mode").to_owned(),
            def.clone(),
            def["limits"].clone(),
        )
    } else {
        providers::validate(&selection, &config["managed_adapters"])?;
        require(
            authorized.is_some() || args.autonomous,
            "authorization_required",
            "Specify authorization or use --autonomous for one economical attempt.",
        )?;
        let resource = args.resource.as_deref().unwrap_or_default();
        require(
            workflows::local(&resources[resource]),
            "invalid_resource",
            "Select a registered local resource.",
        )?;
        let mut limits = config["limits"].clone();
        if args.autonomous {
            for key in ["seconds", "attempt_seconds"] {
                limits[key] = json!(limits[key].as_u64().unwrap().min(300));
            }
            limits["max_attempts"] = json!(1);
            limits["concurrency"] = json!(1);
        }
        (
            "task".to_owned(),
            json!({"selection":selection,"resource":resource,"read_only":args.selection.read_only}),
            limits,
        )
    };
    config::validate_limits(&limits)?;
    definition["session_persistence"] = json!(!args.ephemeral);
    if let Some(adapters) = config.get("managed_adapters") {
        definition["managed_adapters"] = adapters.clone();
    }
    let id = db::id("r-");
    let now = db::now();
    let deadline = now + limits["seconds"].as_f64().unwrap();
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    tx.execute("INSERT INTO runs(id,environment,work,kind,state,created,deadline,limits_json,definition_json,authorization) VALUES(?,?,?,?,'active',?,?,?,?,?)",params![id,env,work,kind,now,deadline,limits.to_string(),definition.to_string(),authorized.as_deref().unwrap_or("Agent-selected economical delegation")])?;
    let mut tokens = json!({});
    let mut add = |module: &str,
                   name: &str,
                   role: &str,
                   node: &Value,
                   resource: &str,
                   state: &str|
     -> Result<()> {
        let key = participant_key(&id, module, name);
        let credential = token();
        let mut profile = node["selection"].clone();
        profile["seconds"] = limits["attempt_seconds"].clone();
        profile["read_only"] = json!(node["read_only"] == true);
        let context = node.get("context").cloned().unwrap_or(json!([]));
        tx.execute("INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt) VALUES(?,?,?,?,?,?,?,?,?,?)",params![key,id,module,role,profile.to_string(),context.to_string(),string(&resources[resource],"location"),state,files::revision(credential.as_bytes()),brief.trim()])?;
        tokens[key] = json!(credential);
        Ok(())
    };
    if kind == "task" {
        // Keep the original participant key stable for clients and existing runs.
        add(
            "task",
            "worker",
            "lead",
            &definition,
            string(&definition, "resource"),
            "ready",
        )?;
    } else {
        for module in definition["modules"].as_array().unwrap() {
            for (name, node) in module["nodes"].as_object().unwrap() {
                let role = string(node, "role");
                let state = if role == "coordinator"
                    && module["depends_on"].as_array().is_none_or(Vec::is_empty)
                {
                    "ready"
                } else {
                    "idle"
                };
                add(
                    string(module, "id"),
                    name,
                    role,
                    node,
                    string(module, "resource"),
                    state,
                )?;
            }
        }
        let node = &definition["integration"];
        add(
            "integration",
            "coordinator",
            "integration",
            node,
            string(node, "resource"),
            "idle",
        )?;
    }
    files::write_json(&directory(home, &id).join("credentials.json"), &tokens)?;
    tx.commit()?;
    processes::launch_supervisor(home, &id)?;
    Ok(json!({"run":id,"state":"active","deadline":deadline,"limits":limits}))
}
fn status(home: &Home, id: &str, actor: Option<&Actor>) -> Result<Value> {
    if let Some(a) = actor {
        a.check_run(id)?;
    }
    let conn = db::connect(home)?;
    let db = conn.unchecked_transaction()?;
    let run = db::run(&db, id)?;
    let unread: u64 = db.query_row(
        "SELECT COUNT(*) FROM messages WHERE run_id=? AND recipient=? AND read_at IS NULL",
        params![id, actor.map_or("operator", |a| a.id.as_str())],
        |row| row.get(0),
    )?;
    let mut participants = db::rows(
        &db,
        "SELECT id,module,role,state,rounds,parent_id,profile_json FROM participants WHERE run_id=? ORDER BY id",
        [id],
    )?;
    let shared = delegation::inputs(actor)?;
    participants.retain(|p| delegation::visible(actor, p, &shared));
    for p in &mut participants {
        let s = db::field(p, "profile_json")?;
        p.as_object_mut().unwrap().remove("profile_json");
        if !p["parent_id"].is_null() {
            p["title"] = s["title"].clone();
            p["optional"] = json!(s["optional"] == true);
            if shared.get(string(p, "id")).is_some() {
                p["state"] = json!("complete");
                p["after"] = json!([]);
            } else {
                p["after"] = json!(
                    s["inputs"]
                        .as_object()
                        .map(|obj| obj.keys().collect::<Vec<_>>())
                        .unwrap_or_default()
                );
            }
        }
        p["selection"] = providers::public(&s);
        p["read_only"] = json!(s["read_only"] == true);
    }
    let visible: HashSet<_> = participants.iter().map(|p| string(p, "id")).collect();
    let mut attempts = db::rows(
        &db,
        "SELECT a.id,a.participant_id,a.state,a.created,a.started,a.ended,a.deadline,a.exit_code,a.reason,a.usage_json,l.session_id,m.created AS warned_at FROM attempts a LEFT JOIN session_attempts l ON l.attempt_id=a.id LEFT JOIN messages m ON m.id='m-deadline-'||a.id WHERE a.run_id=? ORDER BY a.created",
        [id],
    )?;
    attempts.retain(|a| {
        let pid = string(a, "participant_id");
        visible.contains(pid) && shared.get(pid).is_none_or(|allowed| allowed == &a["id"])
    });
    for a in &mut attempts {
        let raw = a
            .as_object_mut()
            .unwrap()
            .remove("usage_json")
            .unwrap_or_default();
        a["usage"] = serde_json::from_str(raw.as_str().unwrap_or("null"))?;
    }
    Ok(
        json!({"run":id,"kind":run["kind"],"state":run["state"],"revision":run["revision"],"unread_messages":unread,"environment":run["environment"],"work":run["work"],
 "session_persistence":providers::persistent(&run)?,"deadline":run["deadline"],"limits":db::field(&run,"limits_json")?,"reason":run["reason"],"participants":participants,"attempts":attempts,"budget":delegation::budget(&db,&run)?}),
    )
}
fn wait(
    home: &Home,
    id: &str,
    actor: Option<&Actor>,
    seconds: Option<f64>,
    after: Option<i64>,
    unread: bool,
) -> Result<Value> {
    require(
        seconds.is_none_or(|s| (0.0..=60.0).contains(&s)),
        "invalid_wait",
        "Specify a wait of 0 to 60 seconds.",
    )?;
    let timeout = seconds.or((!unread).then_some(30.));
    let end = timeout.map(|s| Instant::now() + Duration::from_secs_f64(s));
    let conn = db::connect(home)?;
    let recipient = actor.map_or("operator", |a| a.id.as_str());
    // Check only the event predicates. Release the read snapshot before sleeping.
    let mut pending = conn.prepare(
        "SELECT 1 FROM runs WHERE id=?1 AND state='active'
         AND (?2 IS NULL OR revision=?2)
         AND (NOT ?3 OR (deadline>?4 AND NOT EXISTS (
             SELECT 1 FROM messages WHERE run_id=?1 AND recipient=?5 AND read_at IS NULL
         )))",
    )?;
    let tick = Duration::from_millis(200);
    while end.is_none_or(|end| Instant::now() < end)
        && pending.exists(params![id, after, unread, db::now(), recipient])?
    {
        thread::sleep(end.map_or(tick, |end| {
            tick.min(end.saturating_duration_since(Instant::now()))
        }));
    }
    status(home, id, actor)
}
fn result(
    home: &Home,
    id: &str,
    pid: &str,
    actor: Option<&Actor>,
    requested: Option<&str>,
    offset: usize,
    limit: usize,
) -> Result<Value> {
    require(
        (1..=40000).contains(&limit),
        "invalid_page",
        "Read at most 40000 characters.",
    )?;
    let conn = db::connect(home)?;
    let p = db::participant(&conn, id, pid)?;
    let inputs = delegation::inputs(actor)?;
    let pinned = inputs[pid].as_str();
    require(
        delegation::visible(actor, &p, &inputs)
            && pinned.is_none_or(|x| requested.is_none_or(|y| x == y)),
        "scope_denied",
        "Read only the assigned result or explicitly shared attempt.",
    )?;
    let row=db::find(&conn,"SELECT a.*,m.body FROM attempts a LEFT JOIN messages m ON m.id='m-result-'||a.id WHERE a.participant_id=?1 AND (?2 IS NULL OR a.id=?2) ORDER BY a.created DESC LIMIT 1",params![pid,pinned.or(requested)])?.ok_or_else(||fail("not_found","No matching attempt."))?;
    let mut text = string(&row, "body").to_owned();
    // Read only the final envelope from old executions. Never expose their transport.
    if row["body"].is_null() && !string(&row, "output_path").is_empty() {
        let path = files::inside(&home.root, string(&row, "output_path"))?;
        if path == directory(home, id).join(format!("{}.log", string(&row, "id"))) && path.is_file()
        {
            text = providers::consume(
                string(&db::field(&p, "profile_json")?, "provider"),
                fs::File::open(path)?,
                |_| {},
            )?
            .message;
        }
    }
    let end = offset.saturating_add(limit);
    Ok(
        json!({"participant":pid,"attempt":row["id"],"state":row["state"],"exit_code":row["exit_code"],"content":text.chars().skip(offset).take(limit).collect::<String>(),"next_offset":(text.chars().count()>end).then_some(end)}),
    )
}
pub fn active_run(db: &Connection, id: &str) -> Result<Value> {
    let run = db::run(db, id)?;
    require(
        active(string(&run, "state")),
        "invalid_state",
        "Execution is not active.",
    )?;
    require(
        run["deadline"].as_f64().unwrap_or_default() > db::now(),
        "budget_exhausted",
        "Execution deadline reached.",
    )?;
    Ok(run)
}
fn stop(home: &Home, id: &str, reason: &str) -> Result<Value> {
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    let run = db::run(&tx, id)?;
    let before = string(&run, "state");
    let state = if active(before) || before == "interrupted" {
        tx.execute(
            "UPDATE runs SET state='cancelled',reason=?,revision=revision+1 WHERE id=?",
            params![reason, id],
        )?;
        "cancelled"
    } else {
        before
    };
    tx.commit()?;
    processes::stop_attempts(home, id, "cancelled")?;
    Ok(json!({"run":id,"state":state}))
}
fn resume(home: &Home, id: &str, reason: &str) -> Result<Value> {
    require(
        !reason.trim().is_empty(),
        "authorization_required",
        "Explain the requested resumption.",
    )?;
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    let run = db::run(&tx, id)?;
    require(
        matches!(
            string(&run, "state"),
            "waiting" | "interrupted" | "failed" | "cancelled"
        ),
        "invalid_state",
        "This run cannot resume.",
    )?;
    let alive = processes::supervisor_alive(&run)?;
    require(
        !alive || run["state"] == "waiting",
        "in_use",
        "Previous supervisor is exiting.",
    )?;
    require(
        run["deadline"].as_f64().unwrap_or_default() > db::now()
            && delegation::budget(&tx, &run)?["remaining_launches"] != 0,
        "budget_exhausted",
        "The original execution allowance is exhausted.",
    )?;
    require(
        !db::exists(
            &tx,
            "SELECT 1 FROM attempts WHERE run_id=? AND state IN ('reserved','running','ambiguous')",
            [id],
        )?,
        "recovery_required",
        "Inspect unresolved attempts first.",
    )?;
    tx.execute("UPDATE participants SET state='interrupted',next_state=NULL WHERE run_id=? AND (parent_id IS NOT NULL OR role='worker') AND state IN ('running','ready','waiting')",[id])?;
    if run["kind"] == "task" {
        tx.execute("UPDATE participants SET state='ready',next_state=NULL WHERE run_id=? AND parent_id IS NULL",[id])?;
    } else {
        tx.execute("UPDATE participants SET state=CASE role WHEN 'integration' THEN 'blocked' ELSE 'idle' END,next_state=NULL WHERE run_id=? AND role IN ('coordinator','integration') AND state IN ('running','waiting','failed','interrupted')",[id])?;
    }
    tx.execute(
        "UPDATE runs SET state='active',reason=?,revision=revision+1 WHERE id=?",
        params![reason, id],
    )?;
    tx.commit()?;
    if !alive {
        processes::launch_supervisor(home, id)?;
    }
    Ok(json!({"run":id,"state":"active","budget":"original"}))
}
fn recover(home: &Home, id: &str, confirm: bool) -> Result<Value> {
    let conn = db::connect(home)?;
    require(
        !processes::supervisor_alive(&db::run(&conn, id)?)?,
        "in_use",
        "Supervisor is still running.",
    )?;
    processes::stop_attempts(home, id, "interrupted")?;
    let tx = db::transaction(&conn)?;
    require(
        confirm
            || !db::exists(
                &tx,
                "SELECT 1 FROM attempts WHERE run_id=? AND state IN ('reserved','ambiguous','running')",
                [id],
            )?,
        "ambiguous_launch",
        "Verify the original attempt has stopped before --confirm-stopped.",
    )?;
    tx.execute("UPDATE attempts SET state='interrupted',ended=?,reason='Recovered without replay' WHERE run_id=? AND state IN ('reserved','ambiguous','running')",params![db::now(),id])?;
    tx.execute("UPDATE participants SET state='interrupted',next_state=NULL WHERE run_id=? AND state IN ('running','ready','waiting')",[id])?;
    tx.execute("UPDATE runs SET state='interrupted',supervisor_pid=NULL,supervisor_identity=NULL,revision=revision+1 WHERE id=? AND state NOT IN ('accepted','cancelled','expired')",[id])?;
    tx.commit()?;
    Ok(json!({"run":id,"recovered":true,"relaunched":false}))
}

fn decide(home: &Home, actor: Option<&Actor>, d: Decision) -> Result<Value> {
    let reason = match d.reason_file {
        Some(path) => read_input(&path)?,
        None => d.reason.unwrap_or_default(),
    };
    require(
        !reason.trim().is_empty() && reason.chars().count() <= 16000,
        "invalid_decision",
        "Provide a concise decision reason.",
    )?;
    let id = &d.id;
    let event = d.event.as_str();
    let pid = if let Some(a) = actor {
        require(
            d.participant.as_ref().is_none_or(|v| *v == a.id),
            "scope_denied",
            "Use your own identity.",
        )?;
        Some(a.id.as_str())
    } else {
        d.participant.as_deref()
    };
    for r in &d.context {
        require(
            context::record_path(home, r, actor, false)?.is_file(),
            "not_found",
            "Context record not found.",
        )?;
    }
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    let run = active_run(&tx, id)?;
    require(
        run["revision"] == d.revision,
        "conflict",
        "Review the changed state before deciding.",
    )?;
    let direct = run["kind"] == "task" && actor.is_none() && matches!(event, "accept" | "fail");
    if !direct {
        let owner = db::participant(&tx, id, pid.unwrap_or_default()).map_err(|_| {
            fail(
                "scope_denied",
                "Only a coordinator can decide graph transitions.",
            )
        })?;
        let role = string(&owner, "role");
        let who = string(&owner, "id");
        require(
            matches!(role, "integration" | "coordinator"),
            "scope_denied",
            "Only a coordinator can decide graph transitions.",
        )?;
        require(
            matches!(string(&owner, "state"), "running" | "waiting" | "ready"),
            "invalid_state",
            "The coordinator is not ready.",
        )?;
        if event != "fail" {
            require(
                delegation::settled(&tx, who)?,
                "invalid_state",
                "Resolve delegated assignments first.",
            )?;
        }
        let column = if owner["state"] == "running" {
            "next_state"
        } else {
            "state"
        };
        let set_state = |s: &str| {
            tx.execute(
                &format!("UPDATE participants SET {column}=? WHERE id=?"),
                [s, who],
            )
        };
        if event == "accept" {
            let pending = if role == "integration" {
                db::exists(
                    &tx,
                    "SELECT 1 FROM participants WHERE run_id=? AND ((role='coordinator' AND state!='accepted') OR (parent_id IS NOT NULL AND state NOT IN ('complete','dismissed')))",
                    [id],
                )?
            } else {
                db::exists(
                    &tx,
                    "SELECT 1 FROM participants WHERE run_id=? AND module=? AND (role='worker' OR parent_id IS NOT NULL) AND state NOT IN ('complete','dismissed')",
                    params![id, string(&owner, "module")],
                )?
            };
            require(
                !pending,
                "invalid_state",
                "Every required assignment must be resolved.",
            )?;
            set_state("accepted")?;
            if role == "integration" {
                tx.execute(
                    "UPDATE runs SET state='accepted',reason=? WHERE id=?",
                    params![reason, id],
                )?;
            }
        } else if event != "fail" {
            let target = d.to.as_deref().unwrap_or_default();
            let worker = db::participant(&tx, id, target)
                .map_err(|_| fail("scope_denied", "Choose a configured participant."))?;
            let integration = role == "integration";
            if integration {
                require(
                    event == "request_changes" && worker["role"] == "coordinator",
                    "scope_denied",
                    "Return corrections to a module coordinator.",
                )?;
                require(
                    worker["state"] == "accepted",
                    "invalid_state",
                    "Only an accepted module can be reopened.",
                )?;
            } else {
                require(
                    actor.is_some(),
                    "scope_denied",
                    "Route worker assignments and corrections through the module coordinator.",
                )?;
                require(
                    worker["role"] == "worker" && worker["module"] == owner["module"],
                    "scope_denied",
                    "Choose a worker in this module.",
                )?;
                require(
                    matches!(
                        string(&worker, "state"),
                        "idle" | "complete" | "failed" | "interrupted"
                    ),
                    "invalid_state",
                    "The worker is already scheduled.",
                )?;
                let rounds = worker["rounds"].as_u64().unwrap_or_default();
                require(
                    rounds
                        < db::field(&run, "limits_json")?["max_rounds"]
                            .as_u64()
                            .unwrap_or_default(),
                    "budget_exhausted",
                    "Worker round limit reached.",
                )?;
                require(
                    event != "request_changes" || rounds > 0,
                    "invalid_state",
                    "Review the first result before requesting changes.",
                )?;
            }
            let mut grants: Vec<String> = serde_json::from_str(string(&worker, "context_json"))?;
            for r in d.context {
                if !grants.contains(&r) {
                    grants.push(r);
                }
            }
            require(
                grants.len() <= 24,
                "invalid_context",
                "Choose up to 24 context records.",
            )?;
            tx.execute("UPDATE participants SET state='ready',context_json=?,prompt=CASE WHEN ? THEN prompt ELSE ? END,rounds=rounds+? WHERE id=?",params![json!(grants).to_string(),integration,reason,i64::from(!integration),target])?;
            set_state(if integration { "blocked" } else { "waiting" })?;
            let budget = delegation::budget(&tx, &run)?;
            require(
                budget["remaining_launches"].as_u64().unwrap_or_default()
                    >= delegation::pending_launches(&tx, id)?,
                "budget_exhausted",
                "Preserve capacity for the owners to return.",
            )?;
            tx.execute("UPDATE runs SET state='active' WHERE id=?", [id])?;
        }
    } else if event == "accept" {
        require(
            !db::exists(
                &tx,
                "SELECT 1 FROM participants WHERE run_id=? AND state NOT IN ('complete','accepted','dismissed')",
                [id],
            )?,
            "invalid_state",
            "Wait for every required result.",
        )?;
        tx.execute(
            "UPDATE runs SET state='accepted',reason=? WHERE id=?",
            params![reason, id],
        )?;
    }
    if event == "fail" {
        tx.execute(
            "UPDATE runs SET state='failed',reason=? WHERE id=?",
            params![reason, id],
        )?;
    }
    tx.execute("UPDATE runs SET revision=revision+1 WHERE id=?", [id])?;
    tx.execute("INSERT INTO decisions(run_id,participant_id,event,target,reason,created,revision) VALUES(?,?,?,?,?,?,?)",params![id,pid,event,d.to,reason,db::now(),d.revision+1])?;
    tx.commit()?;
    Ok(json!({"run":id,"event":event,"revision":d.revision+1}))
}
pub fn execute(home: &Home, actor: Option<&Actor>, cmd: Command) -> Result<Value> {
    if let Some(a) = actor {
        match &cmd {
            Command::Start(_)
            | Command::Recover { .. }
            | Command::Stop { .. }
            | Command::Resume { .. } => operator_only(actor)?,
            Command::Status { id } | Command::Wait { id, .. } | Command::Result { id, .. } => {
                a.check_run(id)?
            }
            Command::Decide(d) => a.check_run(&d.id)?,
            _ => {}
        }
    }
    match cmd {
        Command::Start(args) => start(home, args),
        Command::Status { id } => status(home, &id, actor),
        Command::List { limit } => {
            require(
                (1..=100).contains(&limit),
                "invalid_page",
                "Select up to 100 executions.",
            )?;
            if let Some(a) = actor {
                return Ok(json!({"runs":[status(home,string(&a.run,"id"),actor)?]}));
            }
            if !home.root.join("state.sqlite").exists() {
                return Ok(json!({"runs":[]}));
            }
            let conn = db::connect(home)?;
            Ok(
                json!({"runs":db::rows(&conn,"SELECT id,environment,work,kind,state,created,deadline,reason FROM runs WHERE ?1 IS NULL OR environment=?1 ORDER BY created DESC LIMIT ?2",params![home.environment,limit])?}),
            )
        }
        Command::Wait {
            id,
            seconds,
            after,
            unread,
        } => wait(home, &id, actor, seconds, after, unread),
        Command::Result {
            id,
            participant,
            attempt,
            offset,
            limit,
        } => result(
            home,
            &id,
            &participant,
            actor,
            attempt.as_deref(),
            offset,
            limit,
        ),
        Command::Stop { id, reason } => stop(home, &id, &reason),
        Command::Resume { id, reason } => resume(home, &id, &reason),
        Command::Recover {
            id,
            confirm_stopped,
        } => recover(home, &id, confirm_stopped),
        Command::Decide(d) => decide(home, actor, d),
        Command::Spawn(a) => delegation::spawn(home, actor, a),
        Command::Retry(f) => delegation::follow_up(home, actor, f, "retry"),
        Command::Revise(f) => delegation::follow_up(home, actor, f, "revise"),
        Command::Dismiss(f) => delegation::follow_up(home, actor, f, "dismiss"),
    }
}
