//! Finite process ownership. The supervisor never retries or selects a model.
use crate::{
    Home, db, delegation, fail, files, messages,
    providers::{self, Outcome},
    require, runs, sessions, string, workflows,
};
use anyhow::{Context, Result};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{
    env,
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    process::{self, Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

const TICK: Duration = Duration::from_millis(80);
fn isolate(cmd: &mut Command) -> &mut Command {
    // SAFETY: after fork call only async-signal-safe setsid and inspect errno.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() < 0 {
                Err(io::Error::last_os_error())
            } else {
                Ok(())
            }
        })
    }
}
fn child(home: &Home, op: &str, id: &str) -> Result<Command> {
    let mut cmd = Command::new(env::current_exe()?);
    isolate(&mut cmd)
        .arg("--root")
        .arg(&home.root)
        .args([op, id])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}
pub fn launch_supervisor(home: &Home, id: &str) -> Result<()> {
    if let Err(e) = child(home, "supervise", id)?.spawn() {
        db::connect(home)?.execute("UPDATE runs SET state='interrupted',reason=?,revision=revision+1 WHERE id=? AND state='active'",params![format!("Supervisor launch failed. {e}"),id])?;
        return Err(e.into());
    }
    Ok(())
}
fn ps(args: &[&str]) -> Result<String> {
    let mut child = Command::new("ps")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .context("Cannot execute ps")?;
    let mut stdout = child.stdout.take().unwrap();
    let reader = thread::spawn(move || {
        let mut s = String::new();
        stdout.read_to_string(&mut s).map(|_| s)
    });
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(status) = child.try_wait()? {
            let text = reader
                .join()
                .map_err(|_| fail("process_inspection_failed", "Could not read ps."))??;
            if status.success() || args[0] == "-p" && text.trim().is_empty() {
                return Ok(text);
            }
            return Err(fail(
                "process_inspection_failed",
                "Cannot inspect process group using ps.",
            ));
        }
        if Instant::now() >= until {
            let _ = child.kill();
            let _ = child.wait();
            return Err(fail(
                "process_inspection_failed",
                "Timed out waiting for ps.",
            ));
        }
        thread::sleep(Duration::from_millis(4));
    }
}
fn identity(pid: i32) -> Result<Option<String>> {
    let text = ps(&["-p", &pid.to_string(), "-o", "lstart="])?;
    Ok((!text.trim().is_empty()).then(|| text.trim().to_owned()))
}
fn required_identity(pid: i32) -> Result<String> {
    identity(pid)?.ok_or_else(|| {
        fail(
            "process_inspection_failed",
            "Cannot verify process identity. Check that the host permits ps before resuming.",
        )
    })
}
pub fn supervisor_alive(run: &Value) -> Result<bool> {
    let Some(pid) = run["supervisor_pid"].as_i64() else {
        return Ok(false);
    };
    Ok(identity(pid as i32)?.is_some_and(|s| run["supervisor_identity"] == s))
}
fn signal_group(group: i32, signal: i32) -> Result<()> {
    require(group > 1, "ambiguous_process", "Invalid process group.")?;
    // SAFETY: negative pgid addresses the session created for this attempt only.
    if unsafe { libc::kill(-group, signal) } < 0 {
        let e = io::Error::last_os_error();
        if e.raw_os_error() != Some(libc::ESRCH)
            && !(e.raw_os_error() == Some(libc::EPERM) && members(group)?.is_empty())
        {
            return Err(e.into());
        }
    }
    Ok(())
}
fn members(group: i32) -> Result<Vec<i32>> {
    let text = ps(&["-axo", "pid=,pgid=,stat="])?;
    Ok(text
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pid = fields.next()?.parse().ok()?;
            let pgid: i32 = fields.next()?.parse().ok()?;
            (pgid == group && !fields.next()?.starts_with('Z')).then_some(pid)
        })
        .collect())
}
fn owned_group(group: i32, attempt: &Value) -> Result<bool> {
    let live = members(group)?;
    if live.is_empty() {
        return Ok(false);
    }
    require(
        attempt["identity"].is_string()
            && identity(group)?.is_none_or(|s| s == attempt["identity"]),
        "ambiguous_process",
        "The recorded process identity changed.",
    )?;
    for pid in live {
        // SAFETY: getsid only reads the session id of the observed process.
        let sid = unsafe { libc::getsid(pid) };
        if sid == -1 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
            continue;
        }
        require(
            sid == group,
            "ambiguous_process",
            "A group member is outside the owned session.",
        )?;
    }
    Ok(true)
}
fn terminate(group: i32, attempt: &Value) -> Result<()> {
    if !owned_group(group, attempt)? {
        return Ok(());
    }
    signal_group(group, libc::SIGTERM)?;
    thread::sleep(Duration::from_millis(180));
    if owned_group(group, attempt)? {
        signal_group(group, libc::SIGKILL)?;
    }
    let until = Instant::now() + Duration::from_secs(2);
    while owned_group(group, attempt)? {
        require(
            Instant::now() < until,
            "process_stop_failed",
            "Verify whether the owned group has stopped.",
        )?;
        thread::sleep(Duration::from_millis(20));
    }
    Ok(())
}
pub fn stop_attempts(home: &Home, id: &str, reason: &str) -> Result<()> {
    let _lock = files::lock(&home.root, &format!("launch:{id}"))?;
    let db = db::connect(home)?;
    let attempts = db::rows(
        &db,
        "SELECT * FROM attempts WHERE run_id=? AND state IN ('running','reserved','ambiguous')",
        [id],
    )?;
    let mut problem = None;
    for attempt in attempts {
        let pid = attempt["pid"].as_i64();
        let stopped = pid.map(|pid| terminate(pid as i32, &attempt)).transpose();
        let state = if pid.is_none() || stopped.is_err() {
            "ambiguous"
        } else {
            "interrupted"
        };
        let mut detail = reason.to_owned();
        if let Err(e) = stopped {
            detail = e.to_string();
            problem = Some(e);
        }
        db.execute("UPDATE attempts SET state=?,ended=?,reason=? WHERE id=? AND state IN ('running','reserved','ambiguous')",params![state,db::now(),detail,string(&attempt,"id")])?;
    }
    db.execute(
        "DELETE FROM pending_wakes WHERE recipient IN (SELECT id FROM participants WHERE run_id=?)",
        [id],
    )?;
    if let Some(e) = problem {
        return Err(e);
    }
    Ok(())
}
fn interrupt(home: &Home, id: &str, reason: &str, state: &str) -> Result<()> {
    let conn = db::connect(home)?;
    let tx = db::transaction(&conn)?;
    tx.execute("UPDATE participants SET state='interrupted',next_state=NULL WHERE run_id=? AND state IN ('running','ready','waiting')",[id])?;
    tx.execute("UPDATE runs SET state=?,reason=?,supervisor_pid=NULL,supervisor_identity=NULL,revision=revision+1 WHERE id=? AND state NOT IN ('accepted','cancelled','failed','expired')",params![state,reason,id])?;
    tx.commit()?;
    Ok(())
}
pub fn guard(home: &Home, id: &str, pid: i32, expected: &str) -> Result<()> {
    let conn = db::connect(home)?;
    loop {
        let run = db::run(&conn, id)?;
        if run["supervisor_pid"] != pid || run["supervisor_identity"] != expected {
            return Ok(());
        }
        let lost = identity(pid).ok().flatten().as_deref() != Some(expected);
        let expired = deadline(&run) <= db::now();
        if lost || expired {
            let reason = if lost {
                "Supervisor lost"
            } else {
                "Execution deadline reached"
            };
            let state = if lost { "interrupted" } else { "expired" };
            match stop_attempts(home, id, reason) {
                Ok(()) => interrupt(home, id, reason, state)?,
                Err(e) => interrupt(
                    home,
                    id,
                    &format!("{reason}. Cleanup requires inspection. {e}"),
                    "interrupted",
                )?,
            }
            return Ok(());
        }
        if !runs::active(string(&run, "state")) {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(350));
    }
}
fn deadline(value: &Value) -> f64 {
    value["deadline"].as_f64().unwrap_or_default()
}
struct Job {
    attempt: Value,
    participant: Value,
    run: Value,
}
impl Job {
    fn id(&self) -> &str {
        string(&self.attempt, "id")
    }
    fn run_id(&self) -> &str {
        string(&self.run, "id")
    }
    fn pid(&self) -> &str {
        string(&self.participant, "id")
    }
}
fn reserve(conn: &Connection, id: &str) -> Result<Option<Job>> {
    let tx = db::transaction(conn)?;
    let run = db::run(&tx, id)?;
    if !runs::active(string(&run, "state")) {
        return Ok(None);
    }
    let now = db::now();
    if now >= deadline(&run) {
        tx.execute("UPDATE runs SET state='expired',reason='Execution deadline reached',revision=revision+1 WHERE id=?",[id])?;
        tx.commit()?;
        return Ok(None);
    }
    let limits = db::field(&run, "limits_json")?;
    workflows::advance(&tx, &run)?;
    let running: u64 = tx.query_row(
        "SELECT count(*) FROM attempts WHERE run_id=? AND state IN ('reserved','running')",
        [id],
        |r| r.get(0),
    )?;
    if running >= limits["concurrency"].as_u64().unwrap_or_default() {
        tx.commit()?;
        return Ok(None);
    }
    // Start queued children before spending spare slots on interim turns.
    // An already yielded lead can respond while its parent is running.
    let candidates = db::rows(
        &tx,
        "SELECT p.id,p.state FROM participants p LEFT JOIN participants owner ON owner.id=p.parent_id
         WHERE p.run_id=? AND (
            (p.state='ready' AND (p.parent_id IS NULL OR owner.state='waiting'))
            OR (p.state='waiting' AND (p.parent_id IS NULL OR owner.state IN ('waiting','running'))
                AND EXISTS (SELECT 1 FROM pending_wakes WHERE recipient=p.id))
         ) AND NOT EXISTS (SELECT 1 FROM attempts a WHERE a.run_id=p.run_id AND a.participant_id=p.id
                           AND a.state IN ('reserved','running','ambiguous'))
         ORDER BY (p.state='ready' AND (p.parent_id IS NOT NULL OR (p.role='worker' AND ?!='task'))) DESC,
                  p.state='waiting' DESC,p.parent_id IS NULL,p.id",
        params![id, string(&run, "kind")],
    )?;
    let remaining = if candidates.is_empty() {
        0
    } else {
        delegation::budget(&tx, &run)?["remaining_launches"]
            .as_u64()
            .unwrap_or_default()
    };
    let pending = if candidates.iter().any(|p| p["state"] == "waiting") {
        delegation::pending_launches(&tx, id)?
    } else {
        0
    };
    let mut next = None;
    for candidate in candidates {
        let pid = string(&candidate, "id");
        let p = db::participant(&tx, id, pid)?;
        let interim = candidate["state"] == "waiting" && delegation::live_children(&tx, pid)?;
        if candidate["state"] == "waiting" {
            // A waiting owner already has one launch reserved. An interim
            // turn must leave that launch intact for the final join.
            if !delegation::is_lead(&run, &p) || remaining < pending + u64::from(interim) {
                continue;
            }
        }
        next = Some((p, interim));
        break;
    }
    let Some((p, interim)) = next else {
        if running == 0 && run["state"] != "waiting" {
            tx.execute(
                "UPDATE runs SET state='waiting',revision=revision+1 WHERE id=?",
                [id],
            )?;
        }
        tx.commit()?;
        return Ok(None);
    };
    if remaining == 0 {
        tx.execute("UPDATE runs SET state='failed',reason='Shared attempt limit reached',revision=revision+1 WHERE id=?",[id])?;
        tx.commit()?;
        return Ok(None);
    }
    let key = db::id("a-");
    let pid = string(&p, "id");
    let until = deadline(&run)
        .min(now + limits["attempt_seconds"].as_f64().unwrap_or_default())
        .min(
            now + db::field(&p, "profile_json")?["seconds"]
                .as_f64()
                .unwrap_or(f64::INFINITY),
        );
    // Empty legacy path preserves v1 schema compatibility without creating any log.
    tx.execute("INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path) VALUES(?,?,?,'reserved',?,?,'')",params![key,id,pid,now,until])?;
    tx.execute(
        "UPDATE participants SET state='running',next_state=? WHERE id=?",
        params![interim.then_some("waiting"), pid],
    )?;
    tx.execute("DELETE FROM pending_wakes WHERE recipient=?", [pid])?;
    tx.execute(
        "UPDATE runs SET state='active',revision=revision+1 WHERE id=?",
        [id],
    )?;
    tx.commit()?;
    Ok(Some(Job {
        run,
        participant: p,
        attempt: json!({"id":key,"deadline":until,"created":now}),
    }))
}
fn warn(conn: &Connection, job: &Job) -> Result<bool> {
    let left = deadline(&job.attempt) - db::now();
    let span = deadline(&job.attempt) - job.attempt["created"].as_f64().unwrap_or_default();
    if left <= 0. || left > 60f64.min(span / 5.) {
        return Ok(false);
    }
    let tx = db::transaction(conn)?;
    if tx.execute("INSERT OR IGNORE INTO messages(id,run_id,sender,recipient,body,created) SELECT ?,run_id,'runtime',participant_id,?,? FROM attempts WHERE id=? AND state='running'",params![format!("m-deadline-{}",job.id()),"Deadline approaching. Preserve evidence and return unresolved work to the owner. This notice grants no extra time.",db::now(),job.id()])?>0{
  tx.execute("UPDATE runs SET revision=revision+1 WHERE id=?",[job.run_id()])?;
 }
    tx.commit()?;
    Ok(true)
}

fn finish(
    conn: &Connection,
    job: &Job,
    code: i32,
    reason: Option<&str>,
    output: Outcome,
) -> Result<()> {
    let tx = db::transaction(conn)?;
    let run = db::run(&tx, job.run_id())?;
    let participant = db::participant(&tx, job.run_id(), job.pid())?;
    let interrupted = matches!(
        string(&run, "state"),
        "cancelled" | "expired" | "interrupted"
    );
    let state = if interrupted {
        "interrupted"
    } else if code == 0 && reason.is_none() {
        "complete"
    } else {
        "failed"
    };
    let profile = db::field(&participant, "profile_json")?;
    let usage = output.usage.map(|u| u.to_string());
    tx.execute("UPDATE attempts SET state=?,ended=?,exit_code=?,reason=?,usage_json=? WHERE id=? AND state IN ('reserved','running')",params![state,db::now(),code,reason,usage,job.id()])?;
    if providers::persistent(&run)?
        && let Some(native) = &output.session
    {
        sessions::attach_attempt(&tx, job.id(), string(&profile, "provider"), native)?;
    }
    let controller = matches!(string(&participant, "role"), "coordinator" | "integration");
    let next = if interrupted {
        "interrupted"
    } else if let Some(s) = participant["next_state"].as_str() {
        s
    } else if state == "complete" && controller {
        "waiting"
    } else if state == "complete" && !delegation::settled(&tx, job.pid())? {
        "failed"
    } else {
        state
    };
    tx.execute(
        "UPDATE participants SET state=?,next_state=NULL WHERE id=?",
        params![next, job.pid()],
    )?;
    if state != "complete" || !matches!(next, "waiting" | "ready") {
        tx.execute("DELETE FROM pending_wakes WHERE recipient=?", [job.pid()])?;
    }
    let recipient = delegation::recipient(&tx, &participant)?;
    // The final answer is the delivered message. Never persist the provider transcript.
    if !output.message.trim().is_empty() {
        messages::deliver(
            &tx,
            &format!("m-result-{}", job.id()),
            job.run_id(),
            job.pid(),
            &recipient,
            &output.message,
        )?;
    }
    if !controller && matches!(next, "complete" | "failed") && runs::active(string(&run, "state")) {
        delegation::wake(&tx, &recipient)?;
    }
    tx.execute(
        "UPDATE runs SET revision=revision+1 WHERE id=?",
        [job.run_id()],
    )?;
    tx.commit()?;
    Ok(())
}
struct Active {
    child: Child,
    job: Job,
    result: mpsc::Receiver<Result<Outcome>>,
    outcome: Option<Result<Outcome>>,
    warned: bool,
}
fn release(
    home: &Home,
    conn: &Connection,
    job: &Job,
    command: &mut Command,
) -> Result<Option<Child>> {
    let _lock = files::lock(&home.root, &format!("launch:{}", job.run_id()))?;
    let tx = db::transaction(conn)?;
    if !db::exists(
        &tx,
        "SELECT 1 FROM attempts a JOIN runs r ON a.run_id=r.id WHERE a.id=? AND a.state='reserved' AND r.state IN ('active','waiting') AND a.deadline>?",
        params![job.id(), db::now()],
    )? {
        tx.execute("UPDATE attempts SET state='interrupted',ended=?,reason='Launch revoked' WHERE id=? AND state='reserved'",params![db::now(),job.id()])?;
        tx.execute("UPDATE participants SET state='interrupted',next_state=NULL WHERE id=? AND state='running'",[job.pid()])?;
        tx.commit()?;
        return Ok(None);
    }
    let mut process = isolate(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let pid = process.id() as i32;
    let recorded = (|| -> Result<()> {
        let identity = required_identity(pid)?;
        tx.execute("UPDATE attempts SET state='running',pid=?,identity=?,started=? WHERE id=? AND state='reserved'",params![pid,identity,db::now(),job.id()])?;
        tx.commit()?;
        Ok(())
    })();
    if let Err(e) = recorded {
        let _ = signal_group(pid, libc::SIGKILL);
        let _ = process.wait();
        return Err(e);
    }
    Ok(Some(process))
}
fn launch(home: &Home, conn: &Connection, job: Job) -> Result<Option<Active>> {
    let spawn = || -> Result<_> {
        let tokens =
            files::read_json(&runs::directory(home, job.run_id()).join("credentials.json"))?;
        let token = tokens[job.pid()]
            .as_str()
            .ok_or_else(|| fail("invalid_identity", "Missing assignment credential."))?;
        let mut cmd = providers::command(home, &job.run, &job.participant, job.id(), token)?;
        let brief = providers::prompt(home, &job.run, &job.participant, &job.attempt)?;
        let profile = db::field(&job.participant, "profile_json")?;
        let persist = providers::persistent(&job.run)?;
        Ok((
            release(home, conn, &job, &mut cmd)?,
            brief,
            string(&profile, "provider").to_owned(),
            persist,
        ))
    };
    let (child, brief, host, persist) = match spawn() {
        Ok(data) => data,
        Err(e) => {
            finish(conn, &job, -1, Some(&e.to_string()), Outcome::default())?;
            return Ok(None);
        }
    };
    let Some(mut child) = child else {
        return Ok(None);
    };
    let (send, result) = mpsc::channel();
    let stdout = child.stdout.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let data = Home {
        root: home.root.clone(),
        environment: None,
        work: None,
    };
    let key = job.id().to_owned();
    thread::spawn(move || {
        let out = providers::consume(&host, stdout, |native| {
            if persist && let Ok(db) = db::connect(&data) {
                let _ = sessions::attach_attempt(&db, &key, &host, native);
            }
        });
        let _ = send.send(out);
    });
    // Even a child which never reads stdin must stay subject to the deadline.
    let authorized = db::exists(
        conn,
        "SELECT 1 FROM attempts a JOIN runs r ON r.id=a.run_id WHERE a.id=? AND a.state='running' AND a.deadline>? AND r.state='active'",
        params![job.id(), db::now()],
    )?;
    if authorized {
        thread::spawn(move || {
            let _ = stdin.write_all(brief.as_bytes());
        });
    }
    Ok(Some(Active {
        child,
        job,
        result,
        outcome: None,
        warned: false,
    }))
}
impl Active {
    fn poll(&mut self, conn: &Connection) -> Result<bool> {
        if !self.warned {
            self.warned = warn(conn, &self.job)?;
        }
        let mut status = self.child.try_wait()?;
        // A provider can close its output before exiting.
        if self.outcome.is_none() {
            self.outcome = self.result.try_recv().ok();
        }
        let early = self.outcome.as_ref();
        let reason = if early.is_some_and(|v| v.as_ref().is_ok_and(|o| o.overflow)) {
            Some("Attempt output limit reached")
        } else if status.is_none() && db::now() >= deadline(&self.job.attempt) {
            Some("Attempt deadline reached")
        } else if early.is_some_and(Result::is_err) {
            Some("Provider output unavailable")
        } else {
            None
        };
        let pid = self.child.id() as i32;
        if status.is_none() && reason.is_some() {
            signal_group(pid, libc::SIGTERM)?;
            let until = Instant::now() + Duration::from_millis(200);
            while Instant::now() < until && status.is_none() {
                thread::sleep(Duration::from_millis(10));
                status = self.child.try_wait()?;
            }
            if status.is_none() {
                signal_group(pid, libc::SIGKILL)?;
                status = Some(self.child.wait()?);
            }
        }
        if let Some(status) = status {
            signal_group(pid, libc::SIGKILL)?;
            let outcome = self
                .outcome
                .take()
                .or_else(|| self.result.recv_timeout(Duration::from_secs(2)).ok())
                .and_then(Result::ok);
            let reason = if outcome.is_none() {
                Some("Provider output unavailable")
            } else if outcome.as_ref().is_some_and(|o| o.overflow) {
                Some("Attempt output limit reached")
            } else {
                reason
            };
            finish(
                conn,
                &self.job,
                status.code().unwrap_or(-1),
                reason,
                outcome.unwrap_or_default(),
            )?;
            return Ok(true);
        }
        Ok(false)
    }
}
pub fn supervise(home: &Home, id: &str) -> Result<()> {
    supervise_with(home, id, |pid, stamp| {
        child(home, "guard", id)?
            .arg(pid.to_string())
            .arg(stamp)
            .spawn()
            .context("Process guard unavailable")
    })
}
fn supervise_with(
    home: &Home,
    id: &str,
    start_guard: impl FnOnce(i32, &str) -> Result<Child>,
) -> Result<()> {
    let _lock = files::lock(&home.root, &format!("supervisor:{id}"))?;
    let conn = db::connect(home)?;
    if !runs::active(string(&db::run(&conn, id)?, "state")) {
        return Ok(());
    }
    let stop = Arc::new(AtomicBool::new(false));
    for sig in [libc::SIGTERM, libc::SIGINT] {
        signal_hook::flag::register(sig, stop.clone())?;
    }
    let mut guard = None;
    let mut active = Vec::<Active>::new();
    let outcome = (|| -> Result<()> {
        let pid = process::id() as i32;
        let stamp = required_identity(pid)?;
        conn.execute(
            "UPDATE runs SET supervisor_pid=?,supervisor_identity=? WHERE id=?",
            params![pid, stamp, id],
        )?;
        guard = Some(start_guard(pid, &stamp)?);
        loop {
            let run = db::run(&conn, id)?;
            if !runs::active(string(&run, "state")) {
                // The integration owner records acceptance just before returning its final reply.
                if run["state"] == "accepted" {
                    let until = Instant::now() + Duration::from_millis(250);
                    while let Some(entry) = active.last_mut() {
                        if entry.poll(&conn)? {
                            active.pop();
                        } else if Instant::now() >= until {
                            break;
                        } else {
                            thread::sleep(Duration::from_millis(10));
                        }
                    }
                }
                break;
            }
            require(
                !stop.load(Ordering::Relaxed),
                "interrupted",
                "Supervisor stopped.",
            )?;
            if guard.as_mut().unwrap().try_wait()?.is_some() {
                if !runs::active(string(&db::run(&conn, id)?, "state")) {
                    break;
                }
                return Err(fail(
                    "guard_lost",
                    "The process guard stopped unexpectedly.",
                ));
            }
            let mut i = 0;
            while i < active.len() {
                if active[i].poll(&conn)? {
                    active.swap_remove(i);
                } else {
                    i += 1;
                }
            }
            if let Some(job) = reserve(&conn, id)?
                && let Some(entry) = launch(home, &conn, job)?
            {
                active.push(entry);
            }
            thread::sleep(if active.is_empty() {
                Duration::from_millis(120)
            } else {
                TICK
            });
        }
        Ok(())
    })();
    let stopped = stop_attempts(home, id, "Execution stopped");
    for mut entry in active {
        if entry.child.try_wait()?.is_none() {
            let _ = signal_group(entry.child.id() as i32, libc::SIGKILL);
        }
        let _ = entry.child.wait();
    }
    if let Some(mut child) = guard {
        let _ = child.kill();
        let _ = child.wait();
    }
    if let Err(e) = outcome.and(stopped) {
        interrupt(home, id, &format!("{e:#}"), "interrupted")?;
    }
    conn.execute(
        "UPDATE participants SET state=CASE WHEN next_state='accepted' THEN 'accepted' ELSE 'interrupted' END, next_state=NULL
         WHERE run_id=? AND state IN ('running','ready','waiting') AND EXISTS
         (SELECT 1 FROM runs WHERE id=participants.run_id AND state IN ('accepted','failed','expired','cancelled'))",
        [id],
    )?;
    conn.execute(
        "UPDATE runs SET supervisor_pid=NULL,supervisor_identity=NULL WHERE id=?",
        [id],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_run(root: &std::path::Path) -> Result<(Home, Connection)> {
        let home = Home::new(Some(root.to_owned()), None, None)?;
        let conn = db::connect(&home)?;
        conn.execute(
            "INSERT INTO runs(id,environment,kind,state,created,deadline,limits_json,definition_json,authorization)
             VALUES('r-test','app','task','active',?,?,?,'{}','fixture')",
            params![db::now(), db::now() + 60., home.config()?["limits"].to_string()],
        )?;
        conn.execute(
            "INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
             VALUES('r-test.task.worker','r-test','task','worker','{}','[]',?,'ready','test','fixture')",
            [root.to_string_lossy().as_ref()],
        )?;
        Ok((home, conn))
    }

    const OWNER: &str = "r-test.task.worker";

    fn enqueue(conn: &Connection, recipient: &str) -> Result<()> {
        let id = db::id("m-");
        messages::deliver(conn, &id, "r-test", "operator", recipient, "Update")?;
        conn.execute(
            "INSERT INTO pending_wakes(recipient,message_id) VALUES(?,?)",
            params![recipient, id],
        )?;
        Ok(())
    }

    fn waiting_owner(conn: &Connection, concurrency: u64, launches: u64) -> Result<()> {
        conn.execute(
            "UPDATE runs SET limits_json=json_set(limits_json,'$.concurrency',?,'$.max_attempts',?)",
            params![concurrency, launches],
        )?;
        conn.execute("UPDATE participants SET state='waiting'", [])?;
        conn.execute(
            "INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt,parent_id)
             SELECT 'child',run_id,module,'helper','{}','[]',cwd,'ready','child','fixture',id FROM participants WHERE id=?",
            [OWNER],
        )?;
        enqueue(conn, OWNER)
    }

    #[test]
    fn queued_child_and_final_return_survive_blocked_wakes() -> Result<()> {
        for (concurrency, launches) in [(1, 3), (2, 2)] {
            let tmp = tempfile::tempdir()?;
            let (_, conn) = ready_run(tmp.path())?;
            waiting_owner(&conn, concurrency, launches)?;
            let child = reserve(&conn, "r-test")?.unwrap();
            assert_eq!(child.pid(), "child");
            assert!(reserve(&conn, "r-test")?.is_none());
            assert_eq!(db::participant(&conn, "r-test", OWNER)?["state"], "waiting");
            assert!(db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
            finish(&conn, &child, 0, None, Outcome::default())?;
            let owner = reserve(&conn, "r-test")?.unwrap();
            assert_eq!(owner.pid(), OWNER);
            assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        }
        Ok(())
    }

    #[test]
    fn last_child_during_interim_turn_schedules_one_final_join() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (_, conn) = ready_run(tmp.path())?;
        waiting_owner(&conn, 3, 4)?;
        enqueue(&conn, OWNER)?;
        let child = reserve(&conn, "r-test")?.unwrap();
        let interim = reserve(&conn, "r-test")?.unwrap();
        assert_eq!(interim.pid(), OWNER);
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        enqueue(&conn, OWNER)?;
        finish(&conn, &child, 0, None, Outcome::default())?;
        assert!(reserve(&conn, "r-test")?.is_none());
        assert_eq!(delegation::pending_launches(&conn, "r-test")?, 1);
        finish(&conn, &interim, 0, None, Outcome::default())?;
        assert_eq!(db::participant(&conn, "r-test", OWNER)?["state"], "ready");
        let join = reserve(&conn, "r-test")?.unwrap();
        assert_eq!(join.pid(), OWNER);
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        finish(&conn, &join, 0, None, Outcome::default())?;
        assert!(reserve(&conn, "r-test")?.is_none());
        Ok(())
    }

    fn workflow_run(root: &std::path::Path, launches: u64) -> Result<(Home, Connection)> {
        let (home, conn) = ready_run(root)?;
        conn.execute(
            "UPDATE runs SET kind='develop',definition_json=?,limits_json=json_set(limits_json,'$.max_attempts',?)",
            params![json!({"modules":[{"id":"a"},{"id":"b","depends_on":["a"]}]}).to_string(),launches],
        )?;
        conn.execute_batch(
            "UPDATE participants SET id='a',module='a',role='coordinator';
             INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
             VALUES('wa','r-test','a','worker','{}','[]','.','idle','wa','fixture'),
                   ('b','r-test','b','coordinator','{}','[]','.','idle','b','fixture'),
                   ('wb','r-test','b','worker','{}','[]','.','idle','wb','fixture'),
                   ('integration','r-test','integration','integration','{}','[]','.','idle','integration','fixture');",
        )?;
        Ok((home, conn))
    }

    fn actor(conn: &Connection, id: &str) -> Result<crate::Actor> {
        Ok(crate::Actor {
            id: id.into(),
            participant: db::participant(conn, "r-test", id)?,
            run: db::run(conn, "r-test")?,
        })
    }

    fn run_as(home: &Home, owner: &crate::Actor, args: &[&str]) -> Result<Value> {
        use clap::Parser;
        let cli =
            crate::Cli::try_parse_from(["harness", "run"].into_iter().chain(args.iter().copied()))?;
        let crate::Command::Run(command) = cli.command else {
            unreachable!()
        };
        runs::execute(home, Some(owner), command)
    }

    fn decide(home: &Home, conn: &Connection, job: &Job, target: Option<&str>) -> Result<()> {
        let owner = actor(conn, job.pid())?;
        let revision = owner.run["revision"].to_string();
        let mut args = vec![
            "decide",
            "r-test",
            "--revision",
            &revision,
            "--reason",
            "fixture",
            "--event",
        ];
        match target {
            Some(worker) => args.extend(["delegate", "--to", worker]),
            None => args.push("accept"),
        }
        run_as(home, &owner, &args)?;
        Ok(())
    }

    fn reserve_expected(conn: &Connection, id: &str) -> Result<Job> {
        let job = reserve(conn, "r-test")?.unwrap();
        assert_eq!(job.pid(), id);
        Ok(job)
    }

    #[test]
    fn configured_worker_and_dependent_controllers_keep_their_launches() -> Result<()> {
        for launches in [7, 8] {
            let tmp = tempfile::tempdir()?;
            let (home, conn) = workflow_run(tmp.path(), launches)?;
            for (module, worker) in [("a", "wa"), ("b", "wb")] {
                let owner = reserve_expected(&conn, module)?;
                decide(&home, &conn, &owner, Some(worker))?;
                finish(&conn, &owner, 0, None, Outcome::default())?;
                let child = reserve_expected(&conn, worker)?;
                enqueue(&conn, module)?;
                if module == "a" && launches == 8 {
                    let interim = reserve_expected(&conn, module)?;
                    finish(&conn, &interim, 0, None, Outcome::default())?;
                    enqueue(&conn, module)?;
                }
                assert!(reserve(&conn, "r-test")?.is_none());
                finish(&conn, &child, 0, None, Outcome::default())?;
                let join = reserve_expected(&conn, module)?;
                decide(&home, &conn, &join, None)?;
                finish(&conn, &join, 0, None, Outcome::default())?;
            }
            let integration = reserve_expected(&conn, "integration")?;
            decide(&home, &conn, &integration, None)?;
            finish(&conn, &integration, 0, None, Outcome::default())?;
            let run = db::run(&conn, "r-test")?;
            assert_eq!(run["state"], "accepted");
            assert_eq!(delegation::budget(&conn, &run)?["remaining_launches"], 0);
        }
        Ok(())
    }

    #[test]
    fn configured_reassignment_precedes_an_interim_wake_in_another_module() -> Result<()> {
        for state in ["failed", "interrupted"] {
            let tmp = tempfile::tempdir()?;
            let (home, conn) = workflow_run(tmp.path(), 9)?;
            conn.execute("UPDATE runs SET definition_json=json_remove(definition_json,'$.modules[1].depends_on')", [])?;
            let assign = |module: &str, worker: &str| -> Result<Job> {
                let owner = reserve_expected(&conn, module)?;
                decide(&home, &conn, &owner, Some(worker))?;
                finish(&conn, &owner, 0, None, Outcome::default())?;
                reserve_expected(&conn, worker)
            };
            let wa = assign("a", "wa")?;
            let wb = assign("b", "wb")?;
            assert_eq!(delegation::pending_launches(&conn, "r-test")?, 3);
            finish(&conn, &wb, 1, None, Outcome::default())?;
            if state == "interrupted" {
                // Model the persisted worker state after recovery.
                conn.execute(
                    "UPDATE participants SET state='interrupted' WHERE id='wb'",
                    [],
                )?;
            }
            enqueue(&conn, "a")?;
            assert_eq!(delegation::pending_launches(&conn, "r-test")?, 5);
            let retry = assign("b", "wb")?;
            finish(&conn, &retry, 0, None, Outcome::default())?;
            finish(&conn, &wa, 0, None, Outcome::default())?;
            for id in ["a", "b", "integration"] {
                let join = reserve_expected(&conn, id)?;
                decide(&home, &conn, &join, None)?;
                finish(&conn, &join, 0, None, Outcome::default())?;
            }
            let run = db::run(&conn, "r-test")?;
            assert_eq!(run["state"], "accepted");
            assert_eq!(delegation::budget(&conn, &run)?["remaining_launches"], 0);
        }
        Ok(())
    }

    #[test]
    fn exhausted_configured_workers_do_not_reserve_another_round() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (_, conn) = workflow_run(tmp.path(), 7)?;
        conn.execute("UPDATE participants SET state='failed',rounds=(SELECT json_extract(limits_json,'$.max_rounds') FROM runs) WHERE id='wb'", [])?;
        assert_eq!(delegation::pending_launches(&conn, "r-test")?, 5);
        Ok(())
    }

    #[test]
    fn configured_workers_share_one_return_when_assigned_together() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (home, conn) = workflow_run(tmp.path(), 8)?;
        conn.execute("INSERT INTO participants(id,run_id,module,role,profile_json,context_json,cwd,state,token_hash,prompt)
                      VALUES('wa2','r-test','a','worker','{}','[]','.','idle','wa2','fixture')", [])?;
        assert_eq!(delegation::pending_launches(&conn, "r-test")?, 8);
        let owner = reserve(&conn, "r-test")?.unwrap();
        for worker in ["wa", "wa2"] {
            decide(&home, &conn, &owner, Some(worker))?;
            assert_eq!(delegation::pending_launches(&conn, "r-test")?, 7);
        }
        finish(&conn, &owner, 0, None, Outcome::default())?;
        assert_eq!(delegation::pending_launches(&conn, "r-test")?, 7);
        Ok(())
    }

    #[test]
    fn configured_delegation_preserves_downstream_workers() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (home, conn) = workflow_run(tmp.path(), 6)?;
        let owner = reserve(&conn, "r-test")?.unwrap();
        let error = decide(&home, &conn, &owner, Some("wa")).unwrap_err();
        assert_eq!(error.downcast::<crate::Fault>()?.code, "budget_exhausted");
        assert_eq!(db::participant(&conn, "r-test", "wa")?["state"], "idle");
        Ok(())
    }

    #[test]
    fn dynamic_spawn_preserves_configured_assignment_and_return() -> Result<()> {
        for spare in [false, true] {
            let tmp = tempfile::tempdir()?;
            let (home, conn) = workflow_run(tmp.path(), 8 + u64::from(spare))?;
            let owner = reserve(&conn, "r-test")?.unwrap();
            let a = actor(&conn, owner.pid())?;
            assert_eq!(delegation::can_spawn(&conn, &a.run, &a.participant)?, spare);
            files::write_json(
                &runs::directory(&home, "r-test").join("credentials.json"),
                &json!({}),
            )?;
            let result = run_as(
                &home,
                &a,
                &[
                    "spawn",
                    "r-test",
                    "--text",
                    "check",
                    "--provider",
                    "codex",
                    "--model",
                    "fixture",
                    "--effort",
                    "high",
                    "--reason",
                    "fixture",
                ],
            );
            if spare {
                result?;
                assert_eq!(delegation::pending_launches(&conn, "r-test")?, 8);
                finish(&conn, &owner, 0, None, Outcome::default())?;
                assert_eq!(delegation::pending_launches(&conn, "r-test")?, 8);
            } else {
                assert_eq!(
                    result.unwrap_err().downcast::<crate::Fault>()?.code,
                    "budget_exhausted"
                );
            }
        }
        Ok(())
    }

    #[test]
    fn dynamic_spawn_reuses_interim_task_return() -> Result<()> {
        for spare in [false, true] {
            let tmp = tempfile::tempdir()?;
            let (_, conn) = ready_run(tmp.path())?;
            waiting_owner(&conn, 3, 3 + u64::from(spare))?;
            let child = reserve(&conn, "r-test")?.unwrap();
            assert_eq!(child.pid(), "child");
            let interim = reserve(&conn, "r-test")?.unwrap();
            let lead = actor(&conn, interim.pid())?;
            assert_eq!(
                delegation::can_spawn(&conn, &lead.run, &lead.participant)?,
                spare
            );
        }
        Ok(())
    }

    #[test]
    fn failed_interim_attempt_clears_wakes_but_preserves_messages_and_join() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (_, conn) = ready_run(tmp.path())?;
        waiting_owner(&conn, 2, 4)?;
        let child = reserve(&conn, "r-test")?.unwrap();
        let interim = reserve(&conn, "r-test")?.unwrap();
        enqueue(&conn, OWNER)?;
        finish(&conn, &interim, 1, None, Outcome::default())?;
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        assert_eq!(
            conn.query_row(
                "SELECT COUNT(*) FROM messages WHERE recipient=?",
                [OWNER],
                |r| r.get::<_, u64>(0)
            )?,
            2
        );
        assert!(reserve(&conn, "r-test")?.is_none());
        finish(&conn, &child, 1, None, Outcome::default())?;
        let join = reserve(&conn, "r-test")?.unwrap();
        finish(&conn, &join, 0, None, Outcome::default())?;
        assert_eq!(db::participant(&conn, "r-test", OWNER)?["state"], "failed");
        Ok(())
    }

    #[test]
    fn waiting_lead_can_resume_under_a_running_parent_only_after_recovery() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (_, conn) = ready_run(tmp.path())?;
        waiting_owner(&conn, 2, 4)?;
        conn.execute(
            "UPDATE participants SET role='lead',state='waiting' WHERE id='child'",
            [],
        )?;
        let parent = reserve(&conn, "r-test")?.unwrap();
        assert_eq!(parent.pid(), OWNER);
        enqueue(&conn, "child")?;
        conn.execute(
            "INSERT INTO attempts(id,run_id,participant_id,state,created,deadline,output_path)
             VALUES('prior','r-test','child','ambiguous',0,1,'')",
            [],
        )?;
        assert!(reserve(&conn, "r-test")?.is_none());
        conn.execute("UPDATE attempts SET state='complete' WHERE id='prior'", [])?;
        let lead = reserve(&conn, "r-test")?.unwrap();
        assert_eq!(lead.pid(), "child");
        finish(&conn, &lead, 0, None, Outcome::default())?;
        assert_eq!(
            db::participant(&conn, "r-test", OWNER)?["next_state"],
            "ready"
        );
        Ok(())
    }

    #[test]
    fn cancellation_revokes_a_reservation_before_launch() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (home, conn) = ready_run(tmp.path())?;
        let job = reserve(&conn, "r-test")?.unwrap();
        enqueue(&conn, OWNER)?;
        conn.execute("UPDATE runs SET state='cancelled' WHERE id='r-test'", [])?;
        let mut command = Command::new(tmp.path().join("must-not-launch"));
        assert!(release(&home, &conn, &job, &mut command)?.is_none());
        stop_attempts(&home, "r-test", "cancelled")?;
        assert!(!db::exists(&conn, "SELECT 1 FROM pending_wakes", [])?);
        let row = db::find(&conn, "SELECT * FROM attempts WHERE id=?", [job.id()])?.unwrap();
        assert_eq!(row["state"], "interrupted");
        assert!(row["started"].is_null() && row["pid"].is_null());
        assert_eq!(
            db::participant(&conn, "r-test", "r-test.task.worker")?["state"],
            "interrupted"
        );
        Ok(())
    }

    #[test]
    fn a_guard_startup_failure_requires_recovery_before_work() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let (home, conn) = ready_run(tmp.path())?;
        supervise_with(&home, "r-test", |_, _| anyhow::bail!("guard unavailable"))?;
        let run = db::run(&conn, "r-test")?;
        assert_eq!(run["state"], "interrupted");
        assert_eq!(run["reason"], "guard unavailable");
        assert!(run["supervisor_pid"].is_null() && run["supervisor_identity"].is_null());
        assert!(!db::exists(&conn, "SELECT 1 FROM attempts", [])?);
        Ok(())
    }
}
