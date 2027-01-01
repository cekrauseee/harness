use crate::{Actor, Home, Input, db, delegation, fail, require, runs, string};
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

fn direct_route(
    db: &Connection,
    run: &Value,
    sender: Option<&Value>,
    recipient: Option<&Value>,
) -> Result<bool> {
    match (sender, recipient) {
        (Some(sender), Some(recipient)) => Ok(delegation::recipient(db, sender)?
            == string(recipient, "id")
            || delegation::recipient(db, recipient)? == string(sender, "id")),
        (Some(participant), None) | (None, Some(participant)) => {
            Ok(participant["parent_id"].is_null() && delegation::is_lead(run, participant))
        }
        (None, None) => Ok(true),
    }
}

fn wake_eligible(
    db: &Connection,
    run: &Value,
    sender: Option<&Value>,
    recipient: &Value,
) -> Result<bool> {
    let now = db::now();
    if !runs::active(string(run, "state"))
        || run["deadline"].as_f64().unwrap_or_default() <= now
        || !delegation::is_lead(run, recipient)
        || !matches!(string(recipient, "state"), "waiting" | "running")
        || matches!(string(recipient, "next_state"), "accepted" | "blocked")
    {
        return Ok(false);
    }
    let Some(sender) = sender else {
        return Ok(true);
    };
    Ok(sender["state"] == "running"
        && db::exists(
            db,
            "SELECT 1 FROM attempts WHERE run_id=? AND participant_id=? AND state='running' AND deadline>?",
            params![string(run, "id"), string(sender, "id"), now],
        )?)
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
            let execution = db::run(&tx, &run)?;
            let sender = actor
                .map(|a| db::participant(&tx, &run, &a.id))
                .transpose()?;
            let recipient = (to != "operator")
                .then(|| db::participant(&tx, &run, &to))
                .transpose()?;
            require(
                me == to || direct_route(&tx, &execution, sender.as_ref(), recipient.as_ref())?,
                "scope_denied",
                "Send messages through your direct owner or assignment.",
            )?;
            let id = db::id("m-");
            let text = input.read()?;
            require(
                text.chars().count() <= 16000,
                "invalid_message",
                "Messages are limited to 16000 characters.",
            )?;
            deliver(&tx, &id, &run, me, &to, text.trim())?;
            if me != to {
                tx.execute("UPDATE runs SET revision=revision+1 WHERE id=?", [&run])?;
                if let Some(recipient) = &recipient
                    && wake_eligible(&tx, &execution, sender.as_ref(), recipient)?
                {
                    tx.execute(
                        "INSERT INTO pending_wakes(recipient,message_id) VALUES(?,?)",
                        params![to, id],
                    )?;
                }
            }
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
            if actor.is_some() && !ack {
                tx.execute(
                    "DELETE FROM pending_wakes WHERE recipient=? AND message_id=?",
                    params![me, id],
                )?;
            }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Fault;

    const RUN: &str = "r-test";
    const ROOT: &str = "r-test.task.worker";

    fn setup(kind: &str) -> Result<(tempfile::TempDir, Home, Connection)> {
        let tmp = tempfile::tempdir()?;
        let home = Home::new(Some(tmp.path().to_owned()), None, None)?;
        let conn = db::connect(&home)?;
        conn.execute(
            "INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
             VALUES(?,'test',?,'active',?,?,'{}','{}','test')",
            params![RUN, kind, db::now(), db::now() + 60.],
        )?;
        Ok((tmp, home, conn))
    }

    fn participant(
        conn: &Connection,
        id: &str,
        module: &str,
        role: &str,
        state: &str,
        parent: Option<&str>,
    ) -> Result<Actor> {
        conn.execute(
            "INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt,parent_id)
             VALUES(?,?,?,?,'{}','[]','.',?,'test','test',?)",
            params![id, RUN, module, role, state, parent],
        )?;
        Ok(Actor {
            id: id.into(),
            participant: db::participant(conn, RUN, id)?,
            run: db::run(conn, RUN)?,
        })
    }

    fn send(home: &Home, actor: Option<&Actor>, to: &str) -> Result<String> {
        let result = execute(
            home,
            actor,
            Command::Send {
                run: RUN.into(),
                to: to.into(),
                input: Input {
                    text: Some("Context".into()),
                    file: None,
                },
            },
        )?;
        Ok(string(&result, "message").to_owned())
    }

    fn has_wake(conn: &Connection, message: &str) -> Result<bool> {
        db::exists(
            conn,
            "SELECT 1 FROM pending_wakes WHERE message_id=?",
            [message],
        )
    }

    fn assert_denied(result: Result<String>) {
        assert_eq!(
            result.unwrap_err().downcast::<Fault>().unwrap().code,
            "scope_denied"
        );
    }

    #[test]
    fn task_routes_preserve_self_mail_and_reject_skipped_levels() -> Result<()> {
        let (_tmp, home, conn) = setup("task")?;
        let root = participant(&conn, ROOT, "task", "worker", "waiting", None)?;
        let lead = participant(&conn, "lead", "task", "lead", "waiting", Some(ROOT))?;
        let side = participant(&conn, "side", "task", "helper", "waiting", Some(ROOT))?;
        let helper = participant(&conn, "helper", "task", "helper", "waiting", Some("lead"))?;

        for (sender, to) in [
            (None, "lead"),
            (Some(&lead), "operator"),
            (Some(&helper), ROOT),
            (Some(&root), "helper"),
            (Some(&side), "lead"),
            (Some(&lead), "side"),
        ] {
            assert_denied(send(&home, sender, to));
        }
        assert!(!db::exists(&conn, "SELECT 1 FROM messages", [])?);
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        assert_eq!(db::run(&conn, RUN)?["revision"], 0);

        send(&home, None, "operator")?;
        send(&home, Some(&root), ROOT)?;
        assert_eq!(db::run(&conn, RUN)?["revision"], 0);
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);

        let id = send(&home, None, ROOT)?;
        assert!(has_wake(&conn, &id)?);
        for (sender, to) in [
            (&root, "operator"),
            (&root, "lead"),
            (&lead, ROOT),
            (&helper, "lead"),
        ] {
            assert!(!has_wake(&conn, &send(&home, Some(sender), to)?)?);
        }
        assert_eq!(db::run(&conn, RUN)?["revision"], 5);
        Ok(())
    }

    #[test]
    fn workflow_routes_follow_configured_owners_and_allow_operator_escalation() -> Result<()> {
        let (_tmp, home, conn) = setup("develop")?;
        let integration = participant(
            &conn,
            "integrator",
            "integration",
            "integration",
            "waiting",
            None,
        )?;
        let module = participant(&conn, "module", "app", "coordinator", "waiting", None)?;
        let worker = participant(&conn, "worker", "app", "worker", "running", None)?;
        let orphan = participant(&conn, "orphan", "missing", "worker", "waiting", None)?;
        conn.execute(
            "INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
             VALUES('a-worker',?,'worker','running',?,?,'unused')",
            params![RUN, db::now(), db::now() + 60.],
        )?;

        for (sender, to) in [
            (None, "worker"),
            (None, "orphan"),
            (Some(&orphan), "operator"),
            (Some(&worker), "operator"),
            (Some(&worker), "integrator"),
        ] {
            assert_denied(send(&home, sender, to));
        }
        assert!(has_wake(&conn, &send(&home, None, "module")?)?);
        assert!(has_wake(&conn, &send(&home, None, "integrator")?)?);
        for (sender, to) in [
            (&module, "operator"),
            (&integration, "module"),
            (&module, "integrator"),
        ] {
            send(&home, Some(sender), to)?;
        }
        assert!(has_wake(&conn, &send(&home, Some(&worker), "module")?)?);
        conn.execute(
            "UPDATE participants SET state='running' WHERE id='module'",
            [],
        )?;
        conn.execute(
            "INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
             VALUES('a-module',?,'module','running',?,?,'unused')",
            params![RUN, db::now(), db::now() + 60.],
        )?;
        assert!(!has_wake(&conn, &send(&home, Some(&module), "worker")?)?);
        assert_eq!(db::run(&conn, RUN)?["revision"], 7);
        Ok(())
    }

    #[test]
    fn only_live_attempts_can_wake_within_the_run_deadline() -> Result<()> {
        let (_tmp, home, conn) = setup("task")?;
        participant(&conn, ROOT, "task", "worker", "waiting", None)?;
        let lead = participant(&conn, "lead", "task", "lead", "running", Some(ROOT))?;
        conn.execute(
            "INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
             VALUES('a-lead',?,'lead','reserved',?,?,'unused')",
            params![RUN, db::now(), db::now() + 60.],
        )?;
        assert!(!has_wake(&conn, &send(&home, Some(&lead), ROOT)?)?);
        conn.execute("UPDATE attempts SET state='running' WHERE id='a-lead'", [])?;
        assert!(has_wake(&conn, &send(&home, Some(&lead), ROOT)?)?);
        conn.execute(
            "UPDATE participants SET state='complete' WHERE id='lead'",
            [],
        )?;
        assert!(!has_wake(&conn, &send(&home, Some(&lead), ROOT)?)?);
        conn.execute(
            "UPDATE participants SET state='running' WHERE id='lead'",
            [],
        )?;
        conn.execute("UPDATE attempts SET deadline=0 WHERE id='a-lead'", [])?;
        assert!(!has_wake(&conn, &send(&home, Some(&lead), ROOT)?)?);
        conn.execute("UPDATE runs SET state='cancelled' WHERE id=?", [RUN])?;
        assert!(!has_wake(&conn, &send(&home, None, ROOT)?)?);
        conn.execute(
            "UPDATE runs SET state='active',deadline=0 WHERE id=?",
            [RUN],
        )?;
        assert!(!has_wake(&conn, &send(&home, None, ROOT)?)?);
        assert_eq!(db::run(&conn, RUN)?["revision"], 6);
        assert_eq!(db::rows(&conn, "SELECT * FROM messages", [])?.len(), 6);
        Ok(())
    }

    #[test]
    fn managed_read_before_yield_consumes_only_its_event() -> Result<()> {
        let (_tmp, home, conn) = setup("task")?;
        let root = participant(&conn, ROOT, "task", "worker", "running", None)?;
        let first = send(&home, None, ROOT)?;
        let second = send(&home, None, ROOT)?;
        assert!(has_wake(&conn, &first)?);
        assert!(has_wake(&conn, &second)?);

        let inbox = execute(
            &home,
            None,
            Command::Inbox {
                run: RUN.into(),
                recipient: Some(ROOT.into()),
                unread: true,
                limit: 20,
            },
        )?;
        assert_eq!(inbox["messages"].as_array().unwrap().len(), 2);
        execute(&home, None, Command::Read { id: first.clone() })?;
        execute(&home, None, Command::Ack { id: first.clone() })?;
        assert!(has_wake(&conn, &first)?);
        let read = execute(&home, Some(&root), Command::Read { id: first.clone() })?;
        assert_eq!(read["authority"], "context_only");
        assert!(!has_wake(&conn, &first)?);
        assert!(has_wake(&conn, &second)?);

        for state in ["accepted", "blocked"] {
            conn.execute(
                "UPDATE participants SET next_state=? WHERE id=?",
                [state, ROOT],
            )?;
            assert!(!has_wake(&conn, &send(&home, None, ROOT)?)?);
        }
        for sender in ["runtime", "provider"] {
            deliver(&conn, sender, RUN, sender, ROOT, "Internal context")?;
            assert!(!has_wake(&conn, sender)?);
        }
        assert_eq!(db::run(&conn, RUN)?["revision"], 4);
        Ok(())
    }
}
