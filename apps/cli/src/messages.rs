use crate::{Actor, Home, Input, db, fail, require};
use anyhow::Result;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

#[derive(clap::Subcommand)]
pub enum Command {
    Send {
        run: String,
        #[arg(long)]
        to: String,
        #[command(flatten)]
        input: Input,
    },
    Inbox {
        run: String,
        #[arg(long)]
        recipient: Option<String>,
        #[arg(long)]
        unread: bool,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    Read {
        id: String,
    },
    Ack {
        id: String,
    },
}
pub fn deliver(
    db: &Connection,
    id: &str,
    run: &str,
    sender: &str,
    recipient: &str,
    body: &str,
) -> Result<()> {
    db.execute(
        "INSERT INTO messages(id,run_id,sender,recipient,body,created) VALUES(?,?,?,?,?,?)",
        params![id, run, sender, recipient, body, db::now()],
    )?;
    Ok(())
}
pub fn execute(home: &Home, actor: Option<&Actor>, cmd: Command) -> Result<Value> {
    let db = db::connect(home)?;
    let tx = db::transaction(&db)?;
    let me = actor.map_or("operator", |a| &a.id);
    let ack = matches!(cmd, Command::Ack { .. });
    let output = match cmd {
        Command::Send { run, to, input } => {
            if let Some(actor) = actor {
                actor.check_run(&run)?;
            }
            db::run(&tx, &run)?;
            if to != "operator" {
                db::participant(&tx, &run, &to)?;
            }
            let id = db::id("m-");
            let text = input.read()?;
            require(
                text.chars().count() <= 16000,
                "invalid_message",
                "Messages are limited to 16000 characters.",
            )?;
            deliver(&tx, &id, &run, me, &to, text.trim())?;
            json!({"message":id,"recipient":to})
        }
        Command::Inbox {
            run,
            recipient,
            unread,
            limit,
        } => {
            let to = recipient.as_deref().unwrap_or(me);
            if let Some(actor) = actor {
                actor.check_run(&run)?;
                require(to == me, "scope_denied", "Read your own inbox.")?;
            }
            require(
                (1..=100).contains(&limit),
                "invalid_page",
                "Read up to 100 headers.",
            )?;
            json!({"messages":db::rows(&tx,"SELECT id,sender,recipient,created,notified,read_at,acknowledged FROM messages WHERE run_id=? AND recipient=? AND (NOT ? OR read_at IS NULL) ORDER BY created DESC LIMIT ?",params![run,to,unread,limit])?})
        }
        Command::Read { id } | Command::Ack { id } => {
            let read = || {
                db::find(&tx, "SELECT * FROM messages WHERE id=?", [&id])?
                    .ok_or_else(|| fail("not_found", "Message not found."))
            };
            let m = read()?;
            if let Some(actor) = actor {
                actor.check_run(crate::string(&m, "run_id"))?;
                require(
                    m["recipient"] == me,
                    "scope_denied",
                    "This message belongs to another participant.",
                )?;
            }
            require(
                !ack || !m["read_at"].is_null(),
                "not_read",
                "Read a message before acknowledging it.",
            )?;
            let field = if ack { "acknowledged" } else { "read_at" };
            tx.execute(
                &format!("UPDATE messages SET {field}=COALESCE({field},?) WHERE id=?"),
                params![db::now(), id],
            )?;
            let mut result = read()?;
            result["authority"] = json!("context_only");
            result
        }
    };
    tx.commit()?;
    Ok(output)
}
pub fn notifications(home: &Home, actor: &Actor, attempt: Option<&str>) -> Result<Vec<String>> {
    let db = db::connect(home)?;
    let tx = db::transaction(&db)?;
    let now = db::now();
    let deadline = format!("m-deadline-{}", attempt.unwrap_or_default());
    let ids=tx.prepare("SELECT id FROM messages WHERE run_id=? AND recipient=? AND read_at IS NULL AND (notified IS NULL OR notified<?) AND (id NOT LIKE 'm-deadline-%' OR id=?) ORDER BY id=? DESC,created LIMIT 5")?
 .query_map(params![crate::string(&actor.run,"id"),actor.id,now-60.,deadline,deadline],|r|r.get(0))?.collect::<rusqlite::Result<Vec<String>>>()?;
    for id in &ids {
        tx.execute(
            "UPDATE messages SET notified=? WHERE id=?",
            params![now, id],
        )?;
    }
    tx.commit()?;
    Ok(ids)
}
