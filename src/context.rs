//! Scoped Markdown records, resource bindings and memory.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use anyhow::Result;
use chrono::Utc;
use clap::{Args, Subcommand};
use rusqlite::params;
use serde_json::{Value, json};

use crate::{Actor, Home, Input, Page, db, fail, files, operator_only, require};

#[derive(Subcommand)]
pub enum Environment {
    Ensure {
        id: String,
        #[arg(long)]
        title: Option<String>,
    },
    List(Page),
    Show {
        id: String,
    },
    Archive {
        id: String,
    },
}

#[derive(Subcommand)]
pub enum Work {
    Create {
        id: String,
        #[arg(long)]
        title: String,
        #[arg(long)]
        purpose: String,
    },
    List(Page),
    Show {
        id: String,
    },
    Archive {
        id: String,
    },
}

#[derive(Subcommand)]
pub enum Resource {
    List,
    Add {
        id: String,
        #[arg(long)]
        location: String,
        #[arg(long, default_value = "directory", value_parser = [
            "directory", "repository", "worktree", "url", "branch", "pull-request"
        ])]
        kind: String,
        #[arg(long)]
        owned: bool,
    },
    Remove {
        id: String,
    },
}

#[derive(Subcommand)]
pub enum Record {
    Read {
        path: String,
        #[arg(long, default_value_t = 0)]
        offset: usize,
        #[arg(long, default_value_t = 12000)]
        limit: usize,
    },
    Write {
        path: String,
        #[arg(long)]
        revision: Option<String>,
        #[command(flatten)]
        input: Input,
    },
    Delete {
        path: String,
        #[arg(long)]
        revision: String,
    },
    List(RecordSearch),
    Search(RecordSearch),
}

#[derive(Args)]
pub struct RecordSearch {
    #[arg(long)]
    prefix: String,
    #[arg(long, default_value = "")]
    query: String,
    #[command(flatten)]
    page: Page,
}

#[derive(Subcommand)]
pub enum Memory {
    Capture {
        #[arg(long)]
        title: String,
        #[arg(long, default_value = "")]
        source: String,
        #[arg(long)]
        global: bool,
        #[command(flatten)]
        input: Input,
    },
    Put {
        id: String,
        #[arg(long)]
        revision: Option<String>,
        #[arg(long)]
        global: bool,
        #[command(flatten)]
        input: Input,
    },
    Search(MemorySearch),
    List(MemorySearch),
}

#[derive(Args)]
pub struct MemorySearch {
    #[arg(long, default_value = "")]
    query: String,
    #[arg(long)]
    captures: bool,
    #[arg(long)]
    global: bool,
    #[command(flatten)]
    page: Page,
}

pub fn paginate(page: &Page, items: Vec<Value>) -> Value {
    let end = page.offset.saturating_add(page.limit);
    let next = (items.len() > end).then_some(end);
    let slice = items
        .into_iter()
        .skip(page.offset)
        .take(page.limit)
        .collect::<Vec<_>>();
    json!({"items": slice, "next_offset": next})
}

pub fn children(directory: &Path) -> Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(directory) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut paths = Vec::new();
    for entry in entries {
        let entry = entry?;
        if !entry.file_type()?.is_symlink() {
            paths.push(entry.path());
        }
    }
    paths.sort();
    Ok(paths)
}

fn list_context(
    home: &Home,
    actor: Option<&Actor>,
    env: Option<&str>,
    page: Page,
) -> Result<Value> {
    page.validate()?;
    let (kind, prefix) = match env {
        Some(env) => ("work", format!("environments/{env}/work")),
        None => ("environment", "environments".to_owned()),
    };
    let mut items = Vec::new();
    for path in children(&files::inside(&home.root, &prefix)?)? {
        let Some(id) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if actor.is_some_and(|a| a.run[kind] != id) {
            continue;
        }
        let document = path.join(format!("{kind}.md"));
        if document.is_file() && !document.is_symlink() {
            let content = fs::read_to_string(document)?;
            let title = content.lines().next().unwrap_or_default();
            items.push(json!({"id": id, "title": title.strip_prefix("# ").unwrap_or(title)}));
            if items.len() > page.offset + page.limit {
                break;
            }
        }
    }
    Ok(paginate(&page, items))
}

pub fn environment(home: &Home, actor: Option<&Actor>, command: Environment) -> Result<Value> {
    match command {
        Environment::List(page) => list_context(home, actor, None, page),
        Environment::Show { id } => {
            files::identifier(&id)?;
            require(
                actor.is_none_or(|a| a.run["environment"] == id),
                "scope_denied",
                "The environment is outside the assigned context.",
            )?;
            read_record(
                home,
                &format!("environments/{id}/environment.md"),
                actor,
                0,
                12000,
            )
        }
        Environment::Ensure { id, title } => {
            operator_only(actor)?;
            files::identifier(&id)?;
            home.ensure()?;
            let relative = format!("environments/{id}/environment.md");
            let _guard = files::lock(&home.root, &format!("environment:{id}"))?;
            let created = !files::inside(&home.root, &relative)?.exists();
            if created {
                let title = title.as_deref().filter(|s| !s.is_empty()).unwrap_or(&id);
                let content = format!(
                    "# {title}\n\n## Purpose\n\nDescribe this environment's scope and shared context.\n"
                );
                files::put_document(&home.root, &relative, &content, None)?;
            }
            let mut data = read_record(home, &relative, actor, 0, 12000)?;
            data["created"] = json!(created);
            data["environment"] = json!(id);
            Ok(data)
        }
        Environment::Archive { id } => {
            operator_only(actor)?;
            home.scoped(&id, None).environment()?;
            archive(home, &id, None)
        }
    }
}

pub fn work(home: &Home, actor: Option<&Actor>, command: Work) -> Result<Value> {
    let env = home.environment()?;
    match command {
        Work::List(page) => list_context(home, actor, Some(env), page),
        Work::Create { id, title, purpose } => {
            operator_only(actor)?;
            files::identifier(&id)?;
            require(
                !purpose.trim().is_empty(),
                "invalid_work",
                "A work record needs a recognizable purpose.",
            )?;
            files::put_document(
                &home.root,
                &format!("environments/{env}/work/{id}/work.md"),
                &format!("# {title}\n\n## Purpose\n\n{purpose}\n"),
                None,
            )
        }
        Work::Show { id } => {
            files::identifier(&id)?;
            require(
                actor.is_none_or(|a| a.run["work"] == id),
                "scope_denied",
                "The work is outside the assigned context.",
            )?;
            read_record(
                home,
                &format!("environments/{env}/work/{id}/work.md"),
                actor,
                0,
                12000,
            )
        }
        Work::Archive { id } => {
            operator_only(actor)?;
            home.scoped(env, Some(&id)).work(env)?;
            archive(home, env, Some(&id))
        }
    }
}

fn archive(home: &Home, env: &str, work: Option<&str>) -> Result<Value> {
    let (kind, id, relative) = match work {
        Some(id) => ("work", id, format!("environments/{env}/work/{id}")),
        None => ("environment", env, format!("environments/{env}")),
    };
    let source = files::inside(&home.root, &relative)?;
    let _guard = files::lock(&home.root, &format!("archive:{}", source.display()))?;
    let conn = db::connect(home)?;
    let transaction = db::transaction(&conn)?;
    let active = db::exists(
        &transaction,
        "SELECT 1 FROM runs WHERE environment=?1 AND (?2 IS NULL OR work=?2)
         AND state IN ('active','waiting','interrupted')",
        params![env, work],
    )?;
    require(
        !active,
        "in_use",
        "An execution still references this context.",
    )?;
    if work.is_none() {
        let repositories = files::inside(&home.root, &format!("{relative}/code/repositories"))?;
        for repo in children(&repositories)? {
            let area = repo.join("worktrees");
            require(
                !area.is_symlink()
                    && (!area.exists() || (area.is_dir() && fs::read_dir(&area)?.next().is_none())),
                "in_use",
                "The environment still contains worktree files.",
            )?;
        }
    }
    let stamp = Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let archived = format!("archive/{kind}/{env}-{id}-{stamp}");
    let destination = files::inside(&home.root, &archived)?;
    files::mkdir(&home.root.join("archive").join(kind))?;
    fs::rename(source, destination)?;
    transaction.commit()?;
    Ok(json!({"archived": archived}))
}

pub fn resource(home: &Home, actor: Option<&Actor>, command: Resource) -> Result<Value> {
    let env = home.environment()?;
    let path = files::inside(&home.root, &format!("environments/{env}/resources.json"))?;
    let _guard = if matches!(command, Resource::List) {
        None
    } else {
        operator_only(actor)?;
        Some(files::lock(&home.root, &path.to_string_lossy())?)
    };
    let mut data = if path.exists() {
        files::read_json(&path)?
    } else {
        json!({})
    };
    let resources = data
        .as_object_mut()
        .ok_or_else(|| fail("invalid_json", "Expected a resource map."))?;
    let (id, operation) = match command {
        Resource::List => {
            if let Some(actor) = actor {
                resources.retain(|_, r| r["location"] == actor.participant["cwd"]);
            }
            return Ok(json!({"resources": resources}));
        }
        Resource::Remove { id } => {
            files::identifier(&id)?;
            require(
                resources.remove(&id).is_some(),
                "not_found",
                format!("Resource not found: {id}."),
            )?;
            (id, "remove")
        }
        Resource::Add {
            id,
            mut location,
            kind,
            owned,
        } => {
            files::identifier(&id)?;
            require(
                !location.is_empty(),
                "invalid_resource",
                "A resource needs a location.",
            )?;
            if matches!(kind.as_str(), "directory" | "repository" | "worktree") {
                let dir = files::absolute(Path::new(&location))?;
                require(
                    dir.is_dir(),
                    "not_found",
                    "The resource directory does not exist.",
                )?;
                location = dir.to_string_lossy().into_owned();
            }
            let mut resource = json!({"kind": kind, "location": location, "owned": owned});
            if let Some(work) = home.work(env)? {
                resource["work"] = json!(work);
            }
            resources.insert(id.clone(), resource);
            (id, "add")
        }
    };
    files::write_json(&path, &data)?;
    Ok(json!({"resource": id, "operation": operation}))
}

// Files in a checkout may also be Markdown. Exclude the entire tree, even on
// filesystems that resolve mixed-case spellings of the reserved directories.
fn worktree_path(relative: &str) -> bool {
    let mut parts = relative.split('/');
    parts.next() == Some("environments")
        && parts.nth(1).is_some_and(|s| s.eq_ignore_ascii_case("code"))
        && parts
            .next()
            .is_some_and(|s| s.eq_ignore_ascii_case("repositories"))
        && parts
            .nth(1)
            .is_some_and(|s| s.eq_ignore_ascii_case("worktrees"))
}

fn context_path(home: &Home, relative: &str) -> Result<PathBuf> {
    let path = files::inside(&home.root, relative)?;
    require(
        matches!(
            relative.split('/').next(),
            Some("environments" | "memory" | "archive")
        ) && !worktree_path(relative),
        "invalid_path",
        "Use a context or memory path outside worktree files.",
    )?;
    Ok(path)
}

pub fn record_path(
    home: &Home,
    relative: &str,
    actor: Option<&Actor>,
    write: bool,
) -> Result<PathBuf> {
    let path = context_path(home, relative)?;
    require(
        path.extension().is_some_and(|ext| ext == "md"),
        "invalid_path",
        "Use a Markdown record.",
    )?;
    if let Some(actor) = actor {
        actor.check_record(relative, write)?;
    }
    Ok(path)
}

pub fn read_record(
    home: &Home,
    relative: &str,
    actor: Option<&Actor>,
    offset: usize,
    limit: usize,
) -> Result<Value> {
    let path = record_path(home, relative, actor, false)?;
    require(
        path.is_file(),
        "not_found",
        format!("Record not found: {relative}."),
    )?;
    require(
        (1..=40000).contains(&limit),
        "invalid_page",
        "Read at most 40000 characters at a time.",
    )?;
    let text = fs::read_to_string(path)?;
    let mut chars = text.chars().skip(offset);
    let content: String = chars.by_ref().take(limit).collect();
    let next = chars.next().map(|_| offset + limit);
    Ok(
        json!({"path": relative, "revision": files::revision(text.as_bytes()), "content": content, "next_offset": next}),
    )
}

fn write_record(
    home: &Home,
    relative: &str,
    actor: Option<&Actor>,
    content: &str,
    revision: Option<&str>,
) -> Result<Value> {
    home.ensure()?;
    record_path(home, relative, actor, true)?;
    files::put_document(&home.root, relative, content, revision)
}

pub(crate) fn search(
    home: &Home,
    actor: Option<&Actor>,
    prefix: &str,
    query: &str,
    page: Page,
) -> Result<Value> {
    page.validate()?;
    let base = context_path(home, prefix)?;
    let needle = query.to_lowercase();
    let mut items = Vec::new();
    let mut paths = if base.is_dir() {
        vec![base]
    } else {
        Vec::new()
    };
    while let Some(path) = paths.pop() {
        let Some(relative) = path.strip_prefix(&home.root)?.to_str() else {
            continue;
        };
        if path.is_dir() {
            if !worktree_path(relative) {
                paths.extend(children(&path)?.into_iter().rev());
            }
            continue;
        }
        if !relative.ends_with(".md")
            || !path.is_file()
            || record_path(home, relative, actor, false).is_err()
        {
            continue;
        }
        let text = fs::read_to_string(&path)?;
        if !needle.is_empty() && !text.to_lowercase().contains(&needle) {
            continue;
        }
        let mut lines = text.lines();
        let title = lines.next().unwrap_or_default();
        let excerpt = if needle.is_empty() {
            String::new()
        } else {
            lines
                .find(|line| line.to_lowercase().contains(&needle))
                .unwrap_or_default()
                .chars()
                .take(240)
                .collect()
        };
        items.push(json!({
            "path": relative,
            "title": title.strip_prefix("# ").unwrap_or(title),
            "excerpt": excerpt,
        }));
        if items.len() > page.offset + page.limit {
            break;
        }
    }
    Ok(paginate(&page, items))
}

pub fn record(home: &Home, actor: Option<&Actor>, command: Record) -> Result<Value> {
    match command {
        Record::Read {
            path,
            offset,
            limit,
        } => read_record(home, &path, actor, offset, limit),
        Record::Write {
            path,
            input,
            revision,
        } => write_record(home, &path, actor, &input.read()?, revision.as_deref()),
        Record::Delete { path, revision } => {
            let target = record_path(home, &path, actor, true)?;
            let name = target.file_name().unwrap_or_default().to_string_lossy();
            require(
                !name.eq_ignore_ascii_case("environment.md")
                    && !name.eq_ignore_ascii_case("work.md"),
                "invalid_operation",
                "Archive an environment or work through its module.",
            )?;
            let _guard = files::lock(&home.root, &path)?;
            require(target.is_file(), "not_found", "The record does not exist.")?;
            require(
                files::revision(&fs::read(&target)?) == revision,
                "conflict",
                "The record changed before deletion.",
            )?;
            fs::remove_file(target)?;
            Ok(json!({"deleted": path}))
        }
        Record::Search(args) | Record::List(args) => {
            search(home, actor, &args.prefix, &args.query, args.page)
        }
    }
}

pub fn memory(home: &Home, actor: Option<&Actor>, command: Memory) -> Result<Value> {
    let scope = |global| -> Result<String> {
        if global {
            Ok("memory".to_owned())
        } else {
            Ok(format!("environments/{}/memory", home.environment()?))
        }
    };
    match command {
        Memory::Capture {
            title,
            source,
            global,
            input,
        } => {
            let date = Utc::now().format("%Y%m%d");
            let key = format!("{date}-{}", &db::id("")[..10]);
            let path = format!("{}/captures/{key}.md", scope(global)?);
            let mut content = format!("# {title}\n\n{}\n", input.read()?);
            if !source.is_empty() {
                content.push_str(&format!("\n## Source\n\n{source}\n"));
            }
            write_record(home, &path, actor, &content, None)
        }
        Memory::Put {
            id,
            revision,
            global,
            input,
        } => {
            files::identifier(&id)?;
            let path = format!("{}/knowledge/{id}.md", scope(global)?);
            write_record(home, &path, actor, &input.read()?, revision.as_deref())
        }
        Memory::Search(args) | Memory::List(args) => {
            let section = if args.captures {
                "captures"
            } else {
                "knowledge"
            };
            let prefix = format!("{}/{section}", scope(args.global)?);
            search(home, actor, &prefix, &args.query, args.page)
        }
    }
}
