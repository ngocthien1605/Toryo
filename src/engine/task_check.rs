//! M19-A3 (AC-4, contract §1.2): the one validation of a new task, shared by `toryo task check`
//! (validates, creates nothing) and `toryo task create` (validates first, then makes the task), so
//! the two cannot drift. Every refusal is a [`Problem`] with its class; as many problems as can be
//! found are reported at once.
//!
//! What it checks: the TASK.md parse (title, acceptance ids, `## Proof exempt`), the task id and
//! that no task, run store, worktree or branch of that id exists, the configuration load and this
//! machine's admission of it (roles and profiles, the verify floor, environment gates, the
//! repository's Git filters, a `tool: xpp` toolchain). What it does not do: create anything, probe
//! the verify boundary (the probe writes a scratch folder), or the base-commit checks (they stay in
//! `create`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Result};
use serde_json::{json, Value};

use super::checks::{parse_acceptance_ids, task_id};
use super::store::{self, Store};
use super::task::{machine_admission, roles, run_store_dir, task_git, valid_task_id};
use crate::config::{expand_vars, Effective};
use crate::contract::{Problem, ProblemClass as C};
use crate::git::Loc;

/// What a `task check` / `task create` asks for (the shared flags of contract §1.2 / §1.3).
#[derive(Debug, Clone, Default)]
pub struct Request {
    pub file: PathBuf,
    pub id: Option<String>,
    /// `--repo`; `None`: `project.root` of the configuration.
    pub repo: Option<PathBuf>,
    /// `--attach`, in command-line order (M19-B1).
    pub attach: Vec<PathBuf>,
    /// `--plan-gate` as given (M19-C1): `human` or `auto`; `None`: `human`. A string, so that
    /// another value is a problem of class `plan_gate`, not a usage error.
    pub plan_gate: Option<String>,
    /// `--seat <role>=<profile>` as given, in order (M19-D1).
    pub seats: Vec<String>,
}

/// A request that passed: everything `create` needs.
#[derive(Debug, Clone)]
pub struct Checked {
    pub id: String,
    pub title: String,
    /// The TASK.md text, as read (the snapshot `create` freezes).
    pub text: String,
    /// The TASK.md path, absolute.
    pub file: PathBuf,
    /// The task's repository, absolute.
    pub repo: PathBuf,
    pub acceptance_ids: Vec<String>,
    /// The effective configuration the task is frozen with.
    pub cfg: Effective,
    pub planner: String,
    /// The implementer chain: primary first, then the fallbacks (R49).
    pub implementers: Vec<String>,
    pub reviewer: String,
    /// Toryo's own notes that do not refuse (contract §1.2 `warnings`).
    pub warnings: Vec<String>,
    /// The `--attach` paths, absolute, in order (M19-B1): `create` reads them again (edge case 22).
    pub attach: Vec<PathBuf>,
    /// What `check` found in them: the entries they would get.
    pub attachments: Vec<super::attachments::Entry>,
}

impl Checked {
    /// `{"planner", "implementer", "reviewer"}`: the effective profile of each seat (contract §1.2).
    pub fn seats_json(&self) -> Value {
        json!({
            "planner": self.planner,
            "implementer": self.implementers.first(),
            "reviewer": self.reviewer,
        })
    }

    /// The document of a passing `task check` (contract §1.2).
    pub fn check_json(&self) -> Value {
        json!({
            "contract": crate::contract::CONTRACT,
            "ok": true,
            "id": self.id,
            "title": self.title,
            "acceptance_ids": self.acceptance_ids,
            "attachments": self.attachments,
            "seats": self.seats_json(),
            "plan_gate": self.cfg.plan_gate.as_str(),
            "warnings": self.warnings,
        })
    }
}

/// A problem of class `class` from an error, in Toryo's words (the whole chain).
fn problem(class: C, e: &anyhow::Error) -> Problem {
    Problem::new(class, format!("{e:#}"))
}

/// The repository of the task: `--repo`, else `project.root`. In org chart mode they must be one
/// (M11-R8: the org chart, the role files and the skills are read from `project.root`).
fn repo_of(cfg: &Effective, given: Option<&Path>) -> Result<PathBuf> {
    let root = PathBuf::from(expand_vars(&cfg.repo.project.root)?);
    match given {
        Some(r)
            if cfg.team.is_some()
                && (std::fs::canonicalize(r).ok() != std::fs::canonicalize(&root).ok()
                    || !r.is_dir()) =>
        {
            bail!(
                "task create --repo {}: in org chart mode the task's repository must be project.root ({}) — the org chart, the role files and the skills are read from it; change project.root in {} or leave --repo out",
                r.display(),
                root.display(),
                cfg.repo_path.display()
            );
        }
        Some(r) => Ok(r.to_path_buf()),
        None => Ok(root),
    }
}

/// The TASK.md path: absolute, or as given when it exists from here, else inside the repository.
fn task_file(file: &Path, repo: Option<&Path>) -> Result<PathBuf> {
    let f = match repo {
        Some(r) if !(file.is_absolute() || file.exists()) => r.join(file),
        _ => file.to_path_buf(),
    };
    Ok(std::path::absolute(f)?)
}

/// The parsed TASK.md: (text, acceptance ids, title or `None`).
fn parse_task(file: &Path) -> Result<(String, Vec<String>, Option<String>)> {
    let text = crate::textfile::read_text(file)?;
    let ac = parse_acceptance_ids(&text)?;
    // M17-A2 (AC-5): `## Proof exempt` is checked now; the TASK.md snapshot freezes it
    super::redgreen::parse_proof_exempt(&text, &ac)?;
    let title = text
        .lines()
        .find(|l| l.starts_with("# "))
        .map(|l| l.trim_start_matches("# ").trim().to_string());
    Ok((text, ac, title))
}

/// The task id rules (M12-12 (c), M13-14, and `task create`'s narrower set).
fn id_problem(id: &str) -> Option<Problem> {
    if let Err(e) = valid_task_id(id) {
        return Some(problem(C::TaskId, &e));
    }
    if !id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Some(Problem::new(
            C::TaskId,
            format!("task id `{id}` may only contain letters, digits, `-` and `_`"),
        ));
    }
    None
}

/// What already holds the id `id`: a task row (also in another case, R23-17), its run store.
///
/// A row that holds the id (in this case or another) is the whole answer: its run store and
/// worktree are that task's — on Windows, where case does not tell folders apart, the other
/// case's too — so they are not reported again (R23-17: never "remove it" for a live task's
/// folder).
fn exists_in_store(store: Option<&Store>, id: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    if let Some(st) = store {
        let i = id.to_string();
        if st.read(move |tx| Ok(store::get_task(tx, &i).is_ok()))? {
            out.push(format!("task {id} already exists (`toryo task show {id}`)"));
            return Ok(out);
        }
        let i = id.to_string();
        if let Some(other) = st.read(move |tx| store::task_id_in_other_case(tx, &i))? {
            out.push(format!(
                "task {other} already exists and `{id}` differs from it only in case — they would share a lock file, a run store and a worktree on Windows; use another --id"
            ));
            return Ok(out);
        }
    }
    let rs = run_store_dir(id);
    if rs.exists() {
        out.push(format!(
            "run store {} already exists — remove it or use another --id",
            rs.display()
        ));
    }
    Ok(out)
}

/// What already holds the id in the repository: the worktree folder, the branch `toryo/<id>`.
fn exists_in_repo(cfg: &Effective, repo: &Path, id: &str) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let wt = PathBuf::from(expand_vars(&cfg.repo.project.worktrees_root)?).join(id);
    if wt.exists() {
        out.push(format!(
            "worktree {} already exists — use another --id",
            wt.display()
        ));
    }
    let g = task_git(cfg, repo)?;
    let repol = Loc::Discover(repo.to_path_buf());
    if !g
        .output(&repol, true, &["rev-parse", "--git-dir"])?
        .status
        .success()
    {
        bail!("{} is not a Git repository", repo.display());
    }
    let branch = format!("toryo/{id}");
    if g.output(
        &repol,
        true,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{branch}"),
        ],
    )?
    .status
    .success()
    {
        out.push(format!(
            "branch {branch} already exists in {}",
            repo.display()
        ));
    }
    Ok(out)
}

/// The shared validation (AC-4). `cfg`: the configuration load's result (its error is a
/// `config` problem). `store`: the task database, `None` when there is none yet (no task can
/// exist then). Nothing is created.
pub fn check(
    cfg: Result<Effective>,
    store: Option<&Store>,
    req: &Request,
) -> std::result::Result<Checked, Vec<Problem>> {
    let mut problems = Vec::new();
    let cfg = match cfg {
        Ok(c) => Some(c),
        Err(e) => {
            problems.push(problem(C::Config, &e));
            None
        }
    };
    // the repository: needed to find a relative TASK.md and for the repository checks
    let repo = match &cfg {
        Some(c) => {
            match repo_of(c, req.repo.as_deref()).and_then(|r| Ok(std::path::absolute(r)?)) {
                Ok(r) => Some(r),
                Err(e) => {
                    problems.push(problem(C::Config, &e));
                    None
                }
            }
        }
        None => req
            .repo
            .as_deref()
            .and_then(|r| std::path::absolute(r).ok()),
    };
    // the task file
    let file = task_file(&req.file, repo.as_deref());
    let parsed = match &file {
        Ok(f) => parse_task(f).map_err(|e| problem(C::TaskFile, &e)),
        Err(e) => Err(problem(C::TaskFile, e)),
    };
    let (text, ac, title) = match parsed {
        Ok(p) => (Some(p.0), p.1, p.2),
        Err(p) => {
            problems.push(p);
            (None, Vec::new(), None)
        }
    };
    // the id: from --id, else the TASK.md heading, else the file name
    let id = match (&text, &file) {
        (Some(t), Ok(f)) => Some(task_id(t, f, req.id.as_deref())),
        _ => req.id.clone(),
    };
    let mut id_ok = false;
    if let Some(id) = &id {
        match id_problem(id) {
            Some(p) => problems.push(p),
            None => id_ok = true,
        }
    }
    // a task row that holds the id: its folders and branch are that task's (R23-17)
    let mut taken = false;
    if let (true, Some(id)) = (id_ok, &id) {
        match exists_in_store(store, id) {
            Ok(found) => {
                taken = !found.is_empty();
                problems.extend(found.into_iter().map(|m| Problem::new(C::TaskExists, m)))
            }
            Err(e) => problems.push(problem(C::Config, &e)),
        }
    }
    // M19-B1 (AC-5, AC-8): the attachments
    let mut warnings = Vec::new();
    let attach: Vec<PathBuf> = req
        .attach
        .iter()
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.clone()))
        .collect();
    let mut attachments = Vec::new();
    match super::attachments::check(&attach) {
        Ok((entries, w)) => {
            attachments = entries;
            warnings.extend(w);
        }
        Err(found) => problems.extend(found.into_iter().map(|m| Problem::new(C::Attachment, m))),
    }
    if let (false, true, Some(id)) = (attach.is_empty(), id_ok, &id) {
        if let Some(m) = super::attachments::comma_problem(&run_store_dir(id)) {
            problems.push(Problem::new(C::Attachment, m));
        }
    }
    // M19-C1: the plan gate
    let plan_gate = match req.plan_gate.as_deref() {
        None => Some(crate::config::PlanGate::Human),
        Some(v) => {
            let g = crate::config::PlanGate::parse(v);
            if g.is_none() {
                problems.push(Problem::new(
                    C::PlanGate,
                    format!("--plan-gate {v:?}: the plan gate is `human` or `auto`"),
                ));
            }
            g
        }
    };
    // M19-D1 (AC-17, AC-18): the seat overrides, applied to the configuration
    let cfg = cfg.map(|mut c| {
        c.plan_gate = plan_gate.unwrap_or_default();
        let (seats, found) = seat_overrides(&c, &req.seats);
        problems.extend(found);
        c.seats = seats;
        c.apply_seats();
        c
    });
    // the configuration on this machine
    let mut seats = None;
    if let Some(c) = &cfg {
        match roles(c) {
            Ok(r) => seats = Some(r),
            Err(e) => problems.push(problem(C::Config, &e)),
        }
        // M19-D3 (AC-19, edge case 15): `reviewer-differs-from-builder` judges the seats as
        // overridden — only when `--seat` is given, so a task without it is checked as before
        if let (false, Some((_, imps, reviewer))) = (req.seats.is_empty(), &seats) {
            if let Some(m) = same_kind_seats(c, imps, reviewer) {
                match reviewer_level(c) {
                    crate::team::Level::Error => problems.push(Problem::new(C::Seat, m)),
                    crate::team::Level::Warn => warnings.push(m),
                    crate::team::Level::Off => {}
                }
            }
        }
        if let Err(e) = machine_admission(c) {
            problems.push(problem(C::Config, &e));
        }
        // R59 admission: a `tool: xpp` command needs MSBuild and the CI/CD packages here
        if let Err(e) = super::xpp::for_config(c) {
            problems.push(problem(C::Config, &e));
        }
        if let Err(e) = super::task::new_machine(c, None) {
            problems.push(problem(C::Config, &e));
        }
        for key in c.keys_without_effect() {
            warnings.push(Effective::no_effect_line(key));
        }
        if let (Some(r), true, false, Some(id)) = (&repo, id_ok, taken, &id) {
            match exists_in_repo(c, r, id) {
                Ok(found) => {
                    problems.extend(found.into_iter().map(|m| Problem::new(C::TaskExists, m)))
                }
                Err(e) => problems.push(problem(C::Config, &e)),
            }
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    let (
        Some(cfg),
        Some(repo),
        Ok(file),
        Some(text),
        Some(id),
        Some((planner, implementers, reviewer)),
    ) = (cfg, repo, file, text, id, seats)
    else {
        // every missing part above pushed its problem
        return Err(vec![Problem::new(
            C::Config,
            "the request could not be checked",
        )]);
    };
    Ok(Checked {
        title: title.unwrap_or_else(|| id.clone()),
        id,
        text,
        file,
        repo,
        acceptance_ids: ac,
        cfg,
        planner,
        implementers,
        reviewer,
        warnings,
        attach,
        attachments,
    })
}

/// M19-D1 (AC-17, AC-18): `--seat <role>=<profile>` → the overrides, and the problems (class
/// `seat`): a value without `=`, an unknown role, a role given twice, a profile the machine
/// config does not define, and an implementer override next to best-of-N `candidates`.
fn seat_overrides(cfg: &Effective, given: &[String]) -> (BTreeMap<String, String>, Vec<Problem>) {
    let (mut seats, mut problems) = (BTreeMap::new(), Vec::new());
    let mut bad = |m: String| problems.push(Problem::new(C::Seat, m));
    for g in given {
        let Some((role, profile)) = g.split_once('=') else {
            bad(format!("--seat {g:?}: write it as <role>=<profile>"));
            continue;
        };
        if !crate::config::SEAT_ROLES.contains(&role) {
            bad(format!(
                "--seat {g:?}: unknown role `{role}` — the seats are {}",
                crate::config::SEAT_ROLES.join(", ")
            ));
            continue;
        }
        if seats.contains_key(role) {
            bad(format!("--seat {g:?}: the {role} seat is given twice"));
            continue;
        }
        if cfg.profile(profile).is_err() {
            bad(format!(
                "--seat {g:?}: the machine config defines no profile `{profile}`"
            ));
            continue;
        }
        let candidates = cfg
            .repo
            .roles
            .get("implementer")
            .and_then(|r| r.candidates.as_ref())
            .is_some_and(|c| !c.is_empty());
        if role == "implementer" && candidates {
            bad(format!(
                "--seat {g:?}: the implementer seat has best-of-N `candidates` in this configuration — an override would leave them meaningless; remove `candidates` or leave out --seat implementer"
            ));
            continue;
        }
        seats.insert(role.to_string(), profile.to_string());
    }
    (seats, problems)
}

/// Z3 (XP): the check of `reviewer-differs-from-builder` on a task's seat overrides, for
/// `task config --reload` (the same rule as at create): `Err` at `error`, the warning at `warn`;
/// nothing for a task without `--seat` or at `off`.
pub fn seat_kinds(cfg: &Effective) -> Result<Option<String>> {
    if cfg.seats.is_empty() {
        return Ok(None);
    }
    let (_, imps, reviewer) = roles(cfg)?;
    Ok(match same_kind_seats(cfg, &imps, &reviewer) {
        Some(m) => match reviewer_level(cfg) {
            crate::team::Level::Error => anyhow::bail!("{m}"),
            crate::team::Level::Warn => Some(m),
            crate::team::Level::Off => None,
        },
        None => None,
    })
}

/// `checks.reviewer-differs-from-builder` of the org chart; `warn` without one (M11-C3).
fn reviewer_level(cfg: &Effective) -> crate::team::Level {
    cfg.team
        .as_ref()
        .map(|t| t.checks.reviewer_differs_from_builder)
        .unwrap_or(crate::team::Level::Warn)
}

/// M19-D3: the reviewer seat and the implementer's primary profile are of one kind — the reason
/// in Toryo's words, else `None`.
fn same_kind_seats(cfg: &Effective, implementers: &[String], reviewer: &str) -> Option<String> {
    let primary = implementers.first()?;
    let (a, b) = (cfg.profile(primary).ok()?, cfg.profile(reviewer).ok()?);
    (a.kind == b.kind).then(|| {
        format!(
            "reviewer-differs-from-builder: the implementer {primary} and the reviewer {reviewer} are both {:?} — give one of the seats a profile of another kind",
            a.kind
        )
    })
}

/// The class of an error of `create` after the check passed: `task_exists` for the last-moment
/// re-check of the run store and the worktree, `config` for everything else (XE).
pub fn problem_of(e: &anyhow::Error) -> Problem {
    let m = format!("{e:#}");
    match m.strip_prefix("task_exists: ") {
        Some(rest) => Problem::new(C::TaskExists, rest),
        None => Problem::new(C::Config, m),
    }
}

/// The document of a created task (contract §1.3).
pub fn created_json(
    c: &Checked,
    t: &store::TaskRow,
    base_ref: &str,
    attachments: &super::attachments::Manifest,
) -> Value {
    json!({
        "contract": crate::contract::CONTRACT,
        "id": t.id,
        "title": t.title,
        "state": t.state,
        "branch": t.branch,
        "base": base_ref,
        "base_sha": t.base_commit,
        "worktree": t.worktree,
        "run_store": t.run_store,
        "events_file": super::flight::events_path(t),
        "attachments": attachments.attachments,
        "seats": c.seats_json(),
        "plan_gate": c.cfg.plan_gate.as_str(),
    })
}

/// The problems as one error (for the callers that print text): one line each.
pub fn problems_error(problems: &[Problem]) -> anyhow::Error {
    let lines: Vec<String> = problems.iter().map(|p| p.message.clone()).collect();
    anyhow::anyhow!("{}", lines.join("\n"))
}
