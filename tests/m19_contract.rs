//! M19 Part A and Z1 — the rustshot contract v1 (`docs/contracts/rustshot-v1.md`), driven through
//! the real `toryo` binary: every command, key, type and exit code it names.

mod common;

use serde_json::Value;
use std::process::Command;

/// Run `toryo` with only the given arguments (no fixture) → (exit code, stdout, stderr).
fn bare(args: &[&str]) -> (i32, String, String) {
    let o = Command::new(env!("CARGO_BIN_EXE_toryo"))
        .args(args)
        .output()
        .unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

/// The one JSON document on stdout (contract §0.3): it parses as a whole.
fn one_doc(out: &str) -> Value {
    serde_json::from_str(out).unwrap_or_else(|e| panic!("not one JSON document ({e}): {out}"))
}

/// AC-1 (contract §1.1): `toryo contract --json` prints the four keys with their types and exits 0.
#[test]
fn m19_ac01_contract_json_prints_number_version_commit_and_features() {
    let (code, out, err) = bare(&["--color", "never", "contract", "--json"]);
    assert_eq!(code, 0, "{err}");
    let v = one_doc(&out);
    assert_eq!(v["contract"], 1);
    assert_eq!(v["version"], env!("CARGO_PKG_VERSION"));
    assert!(v["commit"].as_str().is_some_and(|c| !c.is_empty()), "{v}");
    assert_eq!(
        v["features"],
        serde_json::json!(["attach", "plan_gate", "seat", "task_check"])
    );
    assert_eq!(v.as_object().unwrap().len(), 4, "{v}");
}

/// EC-20: a clap usage error with `--json` exits 2, clap's text on stderr, nothing on stdout.
#[test]
fn m19_ec20_a_usage_error_with_json_exits_2_with_nothing_on_stdout() {
    for args in [
        &["contract", "--json", "--bogus"][..],
        &["task", "check", "--json"][..],
        &["task", "create", "--json"][..],
    ] {
        let (code, out, err) = bare(args);
        assert_eq!(code, 2, "{args:?}: {err}");
        assert!(out.is_empty(), "{args:?}: {out}");
        assert!(
            err.contains("Usage:") || err.contains("error:"),
            "{args:?}: {err}"
        );
    }
}

/// AC-2 (contract §0.2, §1.5, §1.6, §1.8): `status`, `task list`, `task show` and `doctor` print
/// `"contract": 1`; the keys rustshot relies on are all still there.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac02_every_json_document_carries_contract_1() {
    use common::*;
    let env = setup("codex-openai");
    create(&env, "CT-1");
    let doc = |args: &[&str]| {
        let o = command(&env, args, &[]).output().unwrap();
        assert!(
            o.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        one_doc(&String::from_utf8_lossy(&o.stdout))
    };
    for args in [
        &["status", "--json"][..],
        &["task", "list", "--json"][..],
        &["status", "CT-1", "--json"][..],
    ] {
        let v = doc(args);
        assert_eq!(v["contract"], 1, "{args:?}: {v}");
        assert_eq!(v["tasks"][0]["id"], "CT-1", "{args:?}: {v}");
    }
    let v = doc(&["task", "show", "CT-1", "--json"]);
    assert_eq!(v["contract"], 1, "{v}");
    for k in [
        "id",
        "title",
        "state",
        "fix_cycle",
        "max_fix_cycles",
        "spent_tokens",
        "budget_tokens",
        "active_owner",
        "next_action",
        "red_green",
        "candidates",
        "worktree",
        "branch",
        "run_store",
        "events_file",
        "gates",
    ] {
        assert!(v.get(k).is_some(), "task show --json lacks `{k}`: {v}");
    }
    // doctor exits 1 on a FAIL line (no real CLI here): the document is printed either way
    let o = command(&env, &["doctor", "--json"], &[]).output().unwrap();
    let v = one_doc(&String::from_utf8_lossy(&o.stdout));
    assert_eq!(v["contract"], 1, "{v}");
    assert!(v["checks"].as_array().is_some_and(|c| !c.is_empty()), "{v}");
    for args in [
        &["dashboard", "--json"][..],
        &["config", "show", "--json"][..],
    ] {
        assert_eq!(doc(args)["contract"], 1, "{args:?}");
    }
}

/// `toryo … task check|create <args> --json` in the fixture → (exit code, stdout, stderr).
#[cfg(feature = "m0-kit")]
fn json_cmd(env: &common::Env, args: &[&str]) -> (i32, String, String) {
    let mut all = vec!["--color", "never"];
    all.extend_from_slice(args);
    all.push("--json");
    let o = common::command(env, &all, &[]).output().unwrap();
    (
        o.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&o.stdout).to_string(),
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

/// What a task id leaves behind: a row, a run store, a worktree, a branch (and the database).
#[cfg(feature = "m0-kit")]
fn traces(env: &common::Env, id: &str) -> Vec<String> {
    let mut out = Vec::new();
    if env.data.join("toryo.db").exists() {
        let i = id.to_string();
        if common::db(env)
            .call(move |tx| Ok(toryo::engine::store::get_task(tx, &i).is_ok()))
            .unwrap()
        {
            out.push("row".into());
        }
    }
    if env.data.join("runs").join(id).exists() {
        out.push("run store".into());
    }
    if common::wt(env, id).exists() {
        out.push("worktree".into());
    }
    if !common::git(&env.repo, &["branch", "--list", &format!("toryo/{id}")])
        .trim()
        .is_empty()
    {
        out.push("branch".into());
    }
    out
}

/// AC-4 (contract §1.2): a passing `task check` prints the §1.2 document and makes nothing — no
/// run store, worktree, branch, row, and not even the task database when there was none.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac04_task_check_passes_and_creates_nothing() {
    let env = common::setup("codex-openai");
    let (code, out, err) = json_cmd(
        &env,
        &["task", "check", "--file", "TASK.md", "--id", "CK-1"],
    );
    assert_eq!(code, 0, "{err}");
    let v = one_doc(&out);
    assert_eq!(v["contract"], 1);
    assert_eq!(v["ok"], true);
    assert_eq!(v["id"], "CK-1");
    assert!(v["title"].as_str().is_some_and(|t| !t.is_empty()), "{v}");
    assert_eq!(
        v["acceptance_ids"],
        serde_json::json!(["AC-1", "AC-2", "AC-3"])
    );
    assert_eq!(v["attachments"], serde_json::json!([]));
    assert_eq!(
        v["seats"],
        serde_json::json!({"planner": "claude-max", "implementer": "codex-openai", "reviewer": "claude-max"})
    );
    assert_eq!(v["plan_gate"], "human");
    assert!(v["warnings"].is_array(), "{v}");
    assert!(
        traces(&env, "CK-1").is_empty(),
        "{:?}",
        traces(&env, "CK-1")
    );
    assert!(
        !env.data.join("toryo.db").exists(),
        "task check made the database"
    );
    // human lines go to stderr
    assert!(err.contains("check passed: CK-1"), "{err}");
}

/// The refusal fixtures of `task check` and `task create`: (name, extra args, class, words).
#[cfg(feature = "m0-kit")]
fn refusals(env: &common::Env) -> Vec<(&'static str, Vec<String>, &'static str, &'static str)> {
    std::fs::write(
        env.root.join("NOAC.md"),
        "# NA-1 — no criteria\n\nNothing.\n",
    )
    .unwrap();
    let s = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    vec![
        (
            "no acceptance criteria",
            s(&["--file", "NOAC.md", "--id", "NA-1"]),
            "task_file",
            "",
        ),
        (
            "missing task file",
            s(&["--file", "NOPE.md", "--id", "NF-1"]),
            "task_file",
            "",
        ),
        (
            "bad id",
            s(&["--file", "TASK.md", "--id", "a..b"]),
            "task_id",
            "is not a task id",
        ),
        (
            "existing id",
            s(&["--file", "TASK.md", "--id", "EX-1"]),
            "task_exists",
            "already exists",
        ),
    ]
}

/// AC-4, edge case 16: each refusal fixture gives its class; a refused check makes nothing.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ec16_task_check_refusals_have_their_class() {
    let env = common::setup("codex-openai");
    common::create(&env, "EX-1");
    for (name, args, class, words) in refusals(&env) {
        let mut a = vec!["task", "check"];
        a.extend(args.iter().map(String::as_str));
        let (code, out, err) = json_cmd(&env, &a);
        assert_eq!(code, 1, "{name}: {err}");
        let v = one_doc(&out);
        assert_eq!(v["contract"], 1, "{name}");
        assert_eq!(v["ok"], false, "{name}");
        let p = v["problems"].as_array().unwrap();
        assert!(
            p.iter()
                .any(|p| p["class"] == class
                    && p["message"].as_str().is_some_and(|m| m.contains(words))),
            "{name}: no `{class}` problem with `{words}`: {v}"
        );
    }
    assert!(traces(&env, "NA-1").is_empty() && traces(&env, "NF-1").is_empty());
}

/// AC-4: a configuration that does not load is class `config`.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac04_a_broken_configuration_is_class_config() {
    let env = common::setup("codex-openai");
    std::fs::write(&env.config, "version: 1\nnot: [valid\n").unwrap();
    let (code, out, err) = json_cmd(
        &env,
        &["task", "check", "--file", "TASK.md", "--id", "BC-1"],
    );
    assert_eq!(code, 1, "{err}");
    let v = one_doc(&out);
    assert_eq!(v["problems"][0]["class"], "config", "{v}");
}

/// AC-3 (contract §1.3): `task create --json` prints exactly the §1.3 document on stdout (human
/// lines on stderr) and exits 0.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac03_task_create_json_prints_the_created_task() {
    let env = common::setup("codex-openai");
    let (code, out, err) = json_cmd(
        &env,
        &["task", "create", "--file", "TASK.md", "--id", "CJ-1"],
    );
    assert_eq!(code, 0, "{err}");
    let v = one_doc(&out);
    let t = common::task(&env, "CJ-1");
    assert_eq!(v["contract"], 1);
    assert_eq!(v["id"], "CJ-1");
    assert_eq!(v["title"], t.title.as_str());
    assert_eq!(v["state"], "New");
    assert_eq!(v["branch"], "toryo/CJ-1");
    assert_eq!(v["base"], "main");
    assert_eq!(v["base_sha"], t.base_commit.as_str());
    assert_eq!(v["worktree"], serde_json::json!(t.worktree));
    assert_eq!(v["run_store"], serde_json::json!(t.run_store));
    let events = v["events_file"].as_str().unwrap();
    assert!(events.ends_with("events.jsonl"), "{v}");
    assert_eq!(v["attachments"], serde_json::json!([]));
    assert_eq!(v["seats"]["implementer"], "codex-openai");
    assert_eq!(v["plan_gate"], "human");
    assert!(err.contains("created CJ-1"), "{err}");
    assert!(!out.contains("created"), "human text on stdout: {out}");
}

/// AC-3, X28: a `task create --json` that fails after it made the worktree prints the problems
/// document, exits 1, and leaves nothing behind; the same command then works.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac03_a_failed_create_json_prints_problems_and_leaves_nothing() {
    let env = common::setup("codex-openai");
    let mut all = vec![
        "--color", "never", "task", "create", "--file", "TASK.md", "--id", "CF-1", "--json",
    ];
    let o = common::command(
        &env,
        &all,
        &[("TORYO_TEST_FAIL_AT", "create:after_worktree")],
    )
    .output()
    .unwrap();
    assert_eq!(o.status.code(), Some(1));
    let v = one_doc(&String::from_utf8_lossy(&o.stdout));
    assert_eq!(v["contract"], 1);
    assert_eq!(v["ok"], false);
    assert!(!v["problems"].as_array().unwrap().is_empty(), "{v}");
    assert!(
        traces(&env, "CF-1").is_empty(),
        "{:?}",
        traces(&env, "CF-1")
    );
    all.retain(|a| *a != "--json");
    let (code, err) = common::toryo(&env, &all[2..], &[]);
    assert_eq!(code, 0, "{err}");
}

/// AC-4: `task check` and `task create --json` give the same problem class for every refusal
/// fixture, and the refused create leaves nothing.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_ac04_check_and_create_refuse_with_the_same_class() {
    let env = common::setup("codex-openai");
    common::create(&env, "EX-1");
    for (name, args, class, _) in refusals(&env) {
        let classes = |cmd: &str| {
            let mut a = vec!["task", cmd];
            a.extend(args.iter().map(String::as_str));
            let (code, out, err) = json_cmd(&env, &a);
            assert_eq!(code, 1, "{name} ({cmd}): {err}");
            let v = one_doc(&out);
            v["problems"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| p["class"].as_str().unwrap().to_string())
                .collect::<Vec<_>>()
        };
        let (check, create) = (classes("check"), classes("create"));
        assert_eq!(check, create, "{name}");
        assert!(check.iter().any(|c| c == class), "{name}: {check:?}");
    }
    assert!(traces(&env, "NA-1").is_empty() && traces(&env, "NF-1").is_empty());
}

/// R23-17 kept by the shared validation (A3): an id taken in another case is refused by the task
/// row alone. On Windows the live task's run store and worktree also answer to the other case;
/// they are that task's folders, never reported as leftovers to "remove". Simulated here with
/// folders of the other case, as a case-insensitive file system shows them.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_a_case_collision_is_one_task_exists_problem_without_remove_it() {
    let env = common::setup("codex-openai");
    common::create(&env, "Case-1");
    std::fs::create_dir_all(env.data.join("runs").join("CASE-1")).unwrap();
    std::fs::create_dir_all(env.root.join("wts").join("CASE-1")).unwrap();
    for cmd in ["check", "create"] {
        let (code, out, err) =
            json_cmd(&env, &["task", cmd, "--file", "TASK.md", "--id", "CASE-1"]);
        assert_eq!(code, 1, "{cmd}: {err}");
        let v = one_doc(&out);
        let problems = v["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{cmd}: {v}");
        assert_eq!(problems[0]["class"], "task_exists");
        let m = problems[0]["message"].as_str().unwrap();
        assert!(
            m.contains("task Case-1 already exists") && m.contains("only in case"),
            "{m}"
        );
        assert!(!err.contains("remove it"), "{cmd}: {err}");
    }
}
