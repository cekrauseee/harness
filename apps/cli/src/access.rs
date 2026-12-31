//! Bind commands to a managed identity. The local OS user remains trusted.
use crate::{Home, db, fail, files, require, string, variable};
use anyhow::Result;
use serde_json::Value;

pub struct Actor {
    pub id: String,
    pub participant: Value,
    pub run: Value,
}
pub fn operator_only(actor: Option<&Actor>) -> Result<()> {
    require(
        actor.is_none(),
        "scope_denied",
        "This operation belongs to the supervising operator.",
    )
}
impl Actor {
    pub fn current(home: &Home) -> Result<Option<Self>> {
        let vars = (
            variable("HARNESS_RUN"),
            variable("HARNESS_ACTOR"),
            variable("HARNESS_ACTOR_TOKEN"),
        );
        if vars == (None, None, None) {
            return Ok(None);
        }
        let invalid = || {
            fail(
                "invalid_identity",
                "Managed execution identity could not be verified.",
            )
        };
        let (Some(run), Some(id), Some(token)) = vars else {
            return Err(invalid());
        };
        let db = db::connect(home)?;
        let participant = db::participant(&db, &run, &id).map_err(|_| invalid())?;
        require(
            participant["token_hash"] == files::revision(token.as_bytes()),
            "invalid_identity",
            "Managed identity mismatch.",
        )?;
        Ok(Some(Self {
            id,
            participant,
            run: db::run(&db, &run)?,
        }))
    }
    pub fn bind(&self, home: &mut Home) -> Result<()> {
        let env = string(&self.run, "environment");
        let work = self.run["work"].as_str();
        require(
            home.environment.as_deref().is_none_or(|e| e == env)
                && home.work.as_deref().is_none_or(|w| Some(w) == work),
            "scope_denied",
            "Stay within the assigned scope.",
        )?;
        *home = home.scoped(env, work);
        Ok(())
    }
    pub fn check_run(&self, id: &str) -> Result<()> {
        require(
            self.run["id"] == id,
            "scope_denied",
            "This execution is outside the participant's scope.",
        )
    }
    pub fn check_record(&self, path: &str, write: bool) -> Result<()> {
        if write {
            require(
                db::field(&self.participant, "profile_json")?["read_only"] != true,
                "scope_denied",
                "Read-only assignment.",
            )?;
        }
        let env = string(&self.run, "environment");
        let mut allowed = path.starts_with("memory/")
            || path.starts_with(&format!("environments/{env}/memory/"))
            || path == format!("environments/{env}/environment.md");
        if let Some(work) = self.run["work"].as_str() {
            let base = format!("environments/{env}/work/{work}");
            allowed |= path == format!("{base}/work.md")
                || path.starts_with(&format!("{base}/artifacts/{}/", self.id));
        }
        let context = db::field(&self.participant, "context_json")?;
        require(
            allowed
                || context
                    .as_array()
                    .is_some_and(|refs| refs.iter().any(|r| r == path)),
            "scope_denied",
            "Request the missing context from the owner.",
        )
    }
}
