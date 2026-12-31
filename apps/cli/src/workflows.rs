//! Compatibility path for saved development and review graphs.
use crate::{
    Actor, Home, config, context, db, fail, files, operator_only, providers, read_input, require,
    string,
};
use anyhow::Result;
use serde_json::{Value, json};
use std::{collections::HashSet, fs, path::PathBuf};
#[derive(clap::Subcommand)]
pub enum Command {
    Template {
        #[arg(long,value_parser=["develop","review"])]
        mode: String,
        #[arg(long)]
        module: String,
        #[arg(long)]
        resource: String,
        #[arg(long)]
        context: Vec<String>,
    },
    Create {
        id: String,
        #[arg(long)]
        file: PathBuf,
    },
    Write {
        id: String,
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        revision: Option<String>,
    },
    Validate {
        #[arg(long)]
        file: PathBuf,
    },
    Read {
        id: String,
    },
}
fn invalid() -> anyhow::Error {
    fail(
        "invalid_workflow",
        "Check graph structure, resources, dependencies and required edges.",
    )
}
fn valid(ok: bool) -> Result<()> {
    if ok { Ok(()) } else { Err(invalid()) }
}
fn template(
    home: &Home,
    mode: &str,
    module: &str,
    resource: &str,
    context: &[String],
) -> Result<Value> {
    files::identifier(module)?;
    let config = home.config()?;
    Ok(
        json!({"definition":{"version":1,"mode":mode,"limits":config["limits"],
 "integration":{"selection":null,"resource":resource,"context":context},
 "modules":[{"id":module,"depends_on":[],"resource":resource,"entry":"coordinator","nodes":{
 "coordinator":{"role":"coordinator","selection":null,"context":context},
 "worker":{"role":"worker","selection":null,"context":context}},
 "edges":[{"from":"coordinator","event":"delegate","to":"worker"},{"from":"coordinator","event":"request_changes","to":"worker"},
 {"from":"worker","event":"result","to":"coordinator"},{"from":"coordinator","event":"accept","to":"accepted"}]}]}}),
    )
}
pub fn resources(home: &Home, env: &str) -> Result<Value> {
    let path = files::inside(&home.root, &format!("environments/{env}/resources.json"))?;
    if path.try_exists()? {
        files::read_json(&path)
    } else {
        Ok(json!({}))
    }
}
pub fn local(resource: &Value) -> bool {
    matches!(
        string(resource, "kind"),
        "repository" | "directory" | "worktree"
    ) && resource["location"].is_string()
}
pub fn validate(home: &Home, definition: &Value, env: &str) -> Result<()> {
    valid(
        definition["version"] == 1 && matches!(string(definition, "mode"), "review" | "develop"),
    )?;
    config::validate_limits(&definition["limits"])?;
    let modules = definition["modules"].as_array().ok_or_else(invalid)?;
    valid((1..=32).contains(&modules.len()))?;
    let resources = resources(home, env)?;
    let config = home.config()?;
    let validate_node = |node: &Value| -> Result<()> {
        valid(node.is_object() && node.get("read_only").is_none_or(Value::is_boolean))?;
        require(
            node.get("profile").is_none(),
            "obsolete_workflow",
            "Replace named profiles with explicit selections.",
        )?;
        providers::validate(&node["selection"], &config["managed_adapters"])?;
        if let Some(grants) = node.get("context") {
            let refs = grants.as_array().ok_or_else(invalid)?;
            valid(refs.len() <= 24)?;
            for item in refs {
                let path = item.as_str().ok_or_else(invalid)?;
                require(
                    context::record_path(home, path, None, false)?.is_file(),
                    "not_found",
                    "Context record not found.",
                )?;
                require(
                    path.starts_with("memory/")
                        || path.starts_with(&format!("environments/{env}/")),
                    "scope_denied",
                    "Choose records in the selected environment.",
                )?;
            }
        }
        Ok(())
    };
    let mut ids = HashSet::new();
    for m in modules {
        valid(m.is_object() && local(&resources[string(m, "resource")]))?;
        let id = string(m, "id");
        files::identifier(id)?;
        valid(id != "integration" && ids.insert(id))?;
        let nodes = m["nodes"].as_object().ok_or_else(invalid)?;
        let owner = string(m, "entry");
        valid(
            (2..=17).contains(&nodes.len())
                && nodes.get(owner).is_some_and(|n| n["role"] == "coordinator"),
        )?;
        let mut edges = HashSet::from([(owner, "accept", "accepted")]);
        for (key, node) in nodes {
            files::identifier(key)?;
            validate_node(node)?;
            if key != owner {
                valid(node["role"] == "worker")?;
                edges.extend([
                    (owner, "delegate", key.as_str()),
                    (owner, "request_changes", key.as_str()),
                    (key.as_str(), "result", owner),
                ]);
            }
        }
        for edge in m["edges"].as_array().ok_or_else(invalid)? {
            valid(edges.remove(&(
                string(edge, "from"),
                string(edge, "event"),
                string(edge, "to"),
            )))?;
        }
        valid(edges.is_empty() && m.get("depends_on").is_none_or(Value::is_array))?;
    }
    let mut done = HashSet::new();
    while done.len() < modules.len() {
        let before = done.len();
        for m in modules {
            if m["depends_on"].as_array().is_none_or(|deps| {
                deps.iter()
                    .all(|d| d.as_str().is_some_and(|name| done.contains(name)))
            }) {
                done.insert(string(m, "id"));
            }
        }
        valid(before != done.len())?;
    }
    let integration = &definition["integration"];
    validate_node(integration)?;
    valid(local(&resources[string(integration, "resource")]))
}
fn path(home: &Home, id: &str) -> Result<PathBuf> {
    let env = home.environment()?;
    let work = home
        .work(env)?
        .ok_or_else(|| fail("missing_work", "Choose a work record."))?;
    files::identifier(id)?;
    files::inside(
        &home.root,
        &format!("environments/{env}/work/{work}/workflows/{id}.json"),
    )
}
pub fn get(home: &Home, id: &str) -> Result<Value> {
    let path = path(home, id)?;
    require(path.is_file(), "not_found", "Workflow not found.")?;
    let bytes = fs::read(path)?;
    Ok(
        json!({"definition":serde_json::from_slice::<Value>(&bytes)?,"revision":files::revision(&bytes)}),
    )
}
pub fn execute(home: &Home, actor: Option<&Actor>, cmd: Command) -> Result<Value> {
    if let Command::Read { id } = cmd {
        require(
            actor.is_none_or(|a| a.participant["role"] == "integration"),
            "scope_denied",
            "Only integration can read the whole graph.",
        )?;
        return get(home, &id);
    }
    operator_only(actor)?;
    let (id, file, revision) = match cmd {
        Command::Template {
            mode,
            module,
            resource,
            context,
        } => return template(home, &mode, &module, &resource, &context),
        Command::Create { id, file } => (id, file, None),
        Command::Write { id, file, revision } => (id, file, revision),
        Command::Validate { file } => {
            validate(
                home,
                &serde_json::from_str(&read_input(&file)?)?,
                home.environment()?,
            )?;
            return Ok(json!({"valid":true}));
        }
        Command::Read { .. } => unreachable!(),
    };
    let path = path(home, &id)?;
    let value = serde_json::from_str(&read_input(&file)?)?;
    validate(home, &value, home.environment()?)?;
    let _lock = files::lock(&home.root, &path.to_string_lossy())?;
    let current = if path.try_exists()? {
        Some(files::revision(&fs::read(&path)?))
    } else {
        None
    };
    require(
        current == revision,
        "conflict",
        "Read the latest workflow revision.",
    )?;
    files::write_json(&path, &value)?;
    Ok(json!({"path":path.strip_prefix(&home.root)?,"revision":files::revision(&fs::read(path)?)}))
}
pub fn advance(db: &rusqlite::Connection, run: &Value) -> Result<()> {
    if run["kind"] == "task" {
        return Ok(());
    }
    let id = string(run, "id");
    let definition = db::field(run, "definition_json")?;
    let modules = definition["modules"].as_array().ok_or_else(invalid)?;
    let accepted = db::rows(
        db,
        "SELECT module FROM participants WHERE run_id=? AND role='coordinator' AND state='accepted'",
        [id],
    )?;
    for m in modules {
        if m["depends_on"].as_array().is_none_or(|deps| {
            deps.iter()
                .all(|d| accepted.iter().any(|a| a["module"] == *d))
        }) {
            db.execute("UPDATE participants SET state='ready' WHERE run_id=? AND module=? AND role='coordinator' AND state='idle'",[id,string(m,"id")])?;
        }
    }
    if modules.len() == accepted.len() {
        db.execute("UPDATE participants SET state='ready' WHERE run_id=? AND role='integration' AND state IN ('idle','blocked')",[id])?;
    }
    Ok(())
}
