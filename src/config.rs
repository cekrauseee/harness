use crate::{Actor, Home, fail, files, operator_only, read_input, require, telemetry};
use anyhow::Result;
use serde_json::{Value, json};
use std::{env, fs, path::PathBuf};

#[derive(clap::Subcommand)]
pub enum Command {
    Show,
    Write {
        #[arg(long)]
        file: PathBuf,
        #[arg(long)]
        revision: String,
    },
    Limits {
        #[arg(long)]
        file: PathBuf,
    },
}
fn defaults() -> Value {
    json!({"version":1,"limits":{"seconds":3600,"attempt_seconds":1200,"concurrency":2,"max_attempts":12,"max_rounds":3}})
}
pub fn validate_limits(l: &Value) -> Result<()> {
    for (field, max) in [
        ("seconds", 86400),
        ("attempt_seconds", 86400),
        ("concurrency", 32),
        ("max_attempts", 1000),
        ("max_rounds", 100),
    ] {
        require(
            l[field].as_u64().is_some_and(|x| (1..=max).contains(&x)),
            "invalid_limits",
            format!("{field} must be an integer between 1 and {max}."),
        )?;
    }
    require(
        l["attempt_seconds"].as_u64() <= l["seconds"].as_u64()
            && l.get("max_retries")
                .is_none_or(|n| n.as_u64().is_some_and(|n| n <= 1000)),
        "invalid_limits",
        "Check the execution deadline and optional retry allowance.",
    )
}
fn validate(value: &Value) -> Result<()> {
    require(
        value.is_object(),
        "invalid_config",
        "Configuration must be an object.",
    )?;
    require(
        value["version"] == 1,
        "unsupported_version",
        "Unsupported configuration version.",
    )?;
    if let Some(adapters) = value.get("managed_adapters") {
        require(
            adapters.as_object().is_some_and(|map| {
                map.iter().all(|(host, path)| {
                    telemetry::is_identifier(host)
                        && !matches!(host.as_str(), "codex" | "claude")
                        && path.as_str().is_some_and(|p| {
                            !p.contains('\0') && std::path::Path::new(p).is_absolute()
                        })
                })
            }),
            "invalid_config",
            "Map distinct adapter names to absolute executable paths. The built-in names codex and claude are reserved.",
        )?;
    }
    validate_limits(&value["limits"])
}
impl Home {
    pub fn new(
        root: Option<PathBuf>,
        environment: Option<String>,
        work: Option<String>,
    ) -> Result<Self> {
        let root = root
            .or_else(|| env::var_os("HARNESS_ROOT").map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("~/.harness"));
        Ok(Self {
            root: files::absolute(&root)?,
            environment: environment.or_else(|| crate::variable("HARNESS_ENVIRONMENT")),
            work: work.or_else(|| crate::variable("HARNESS_WORK")),
        })
    }
    pub fn scoped(&self, env: &str, work: Option<&str>) -> Self {
        Self {
            root: self.root.clone(),
            environment: Some(env.into()),
            work: work.map(String::from),
        }
    }
    pub fn environment(&self) -> Result<&str> {
        let name = self.environment.as_deref().ok_or_else(|| {
            fail(
                "missing_environment",
                "Select an environment with --environment.",
            )
        })?;
        files::identifier(name)?;
        require(
            files::inside(&self.root, &format!("environments/{name}/environment.md"))?.is_file(),
            "not_found",
            "Environment not found.",
        )?;
        Ok(name)
    }
    pub fn work(&self, env: &str) -> Result<Option<&str>> {
        if let Some(name) = &self.work {
            files::identifier(name)?;
            require(
                files::inside(
                    &self.root,
                    &format!("environments/{env}/work/{name}/work.md"),
                )?
                .is_file(),
                "not_found",
                "Work not found.",
            )?;
        }
        Ok(self.work.as_deref())
    }
    pub fn ensure(&self) -> Result<()> {
        let path = self.root.join("config.json");
        if !path.try_exists()? {
            let _lock = files::lock(&self.root, "config.json")?;
            if !path.try_exists()? {
                files::write_json(&path, &defaults())?;
            }
        }
        Ok(())
    }
    pub fn config(&self) -> Result<Value> {
        let path = self.root.join("config.json");
        require(
            path.is_file(),
            "not_initialized",
            "Run harness setup first.",
        )?;
        let value = files::read_json(&path)?;
        validate(&value)?;
        Ok(value)
    }
}
pub fn execute(home: &Home, actor: Option<&Actor>, cmd: Command) -> Result<Value> {
    let path = home.root.join("config.json");
    match cmd {
        Command::Show => {
            let _lock = files::lock(&home.root, "config.json")?;
            Ok(json!({"settings":home.config()?,"revision":files::revision(&fs::read(path)?)}))
        }
        Command::Write { file, revision } => {
            operator_only(actor)?;
            let value: Value = serde_json::from_str(&read_input(&file)?)?;
            validate(&value)?;
            require(
                value.get("profiles").is_none() && value.get("defaults").is_none(),
                "obsolete_config",
                "Use per-assignment selections.",
            )?;
            home.ensure()?;
            let _lock = files::lock(&home.root, "config.json")?;
            require(
                revision == files::revision(&fs::read(&path)?),
                "conflict",
                "Configuration changed. Read it again.",
            )?;
            files::write_json(&path, &value)?;
            Ok(json!({"settings":value,"revision":files::revision(&fs::read(path)?)}))
        }
        Command::Limits { file } => {
            operator_only(actor)?;
            let limits: Value = serde_json::from_str(&read_input(&file)?)?;
            validate_limits(&limits)?;
            home.ensure()?;
            let _lock = files::lock(&home.root, "config.json")?;
            let mut value = home.config()?;
            value["limits"] = limits;
            files::write_json(&path, &value)?;
            Ok(json!({"limits":value["limits"]}))
        }
    }
}
