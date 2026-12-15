//! M19 Part A and Z1 — the rustshot contract v1 (`docs/contracts/rustshot-v1.md`), driven through
//! the real `toryo` binary: every command, key, type and exit code it names.

mod common;

#[cfg(feature = "m0-kit")]
use serde_json::json;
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
        (
            "missing attachment",
            s(&[
                "--file",
                "TASK.md",
                "--id",
                "AT-1",
                "--attach",
                "no-such.png",
            ]),
            "attachment",
            "",
        ),
        (
            "unknown seat role",
            s(&[
                "--file",
                "TASK.md",
                "--id",
                "SE-1",
                "--seat",
                "builder=claude-max",
            ]),
            "seat",
            "unknown role",
        ),
        (
            "bad plan gate",
            s(&["--file", "TASK.md", "--id", "PG-1", "--plan-gate", "maybe"]),
            "plan_gate",
            "human",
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
    for id in ["NA-1", "NF-1", "AT-1", "SE-1", "PG-1"] {
        assert!(traces(&env, id).is_empty(), "{id}");
    }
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
    for id in ["NA-1", "NF-1", "AT-1", "SE-1", "PG-1"] {
        assert!(traces(&env, id).is_empty(), "{id}");
    }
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

// ── Z1: conformance, one test per section of the contract ─────────────────────────────────

/// A PNG of a few bytes in the fixture's root.
#[cfg(feature = "m0-kit")]
fn png(env: &common::Env, name: &str) -> String {
    let p = env.root.join(name);
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(name.as_bytes());
    std::fs::write(&p, b).unwrap();
    p.display().to_string()
}

/// The attachment entry of contract §1.2: index, file, media_type, bytes, sha256, nothing else.
#[cfg(feature = "m0-kit")]
fn attachment_entry_is_conformant(a: &Value, index: u64) {
    assert_eq!(a["index"], index, "{a}");
    assert_eq!(a["file"], format!("att-{index}.png"), "{a}");
    assert_eq!(a["media_type"], "image/png", "{a}");
    assert!(a["bytes"].as_u64().is_some_and(|b| b > 0), "{a}");
    let sha = a["sha256"].as_str().unwrap();
    assert!(
        sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()),
        "{a}"
    );
    assert_eq!(a.as_object().unwrap().len(), 5, "{a}");
}

/// Contract §1.2: the passing `task check` document — every key with its type.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_contract_s1_2_the_check_document() {
    let env = common::setup("codex-openai");
    let a = png(&env, "a.png");
    let (code, out, err) = json_cmd(
        &env,
        &[
            "task",
            "check",
            "--file",
            "TASK.md",
            "--id",
            "C2-1",
            "--attach",
            &a,
            "--seat",
            "reviewer=claude-max",
            "--plan-gate",
            "auto",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let v = one_doc(&out);
    let keys: std::collections::BTreeSet<&str> =
        v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "acceptance_ids",
            "attachments",
            "contract",
            "id",
            "ok",
            "plan_gate",
            "seats",
            "title",
            "warnings"
        ]
        .into_iter()
        .collect(),
        "{v}"
    );
    assert_eq!(
        (v["contract"].clone(), v["ok"].clone()),
        (json!(1), json!(true))
    );
    assert_eq!(v["id"], "C2-1");
    assert!(v["title"].is_string());
    assert_eq!(v["acceptance_ids"], json!(["AC-1", "AC-2", "AC-3"]));
    attachment_entry_is_conformant(&v["attachments"][0], 1);
    for seat in ["planner", "implementer", "reviewer"] {
        assert!(v["seats"][seat].is_string(), "{v}");
    }
    assert_eq!(v["plan_gate"], "auto");
    assert!(v["warnings"].is_array());
}

/// Contract §1.3: the created-task document — every key with its type; `base_sha` is the commit
/// of `base`, `events_file` is in the run store, and the attachments are what was copied.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_contract_s1_3_the_created_task_document() {
    let env = common::setup("codex-openai");
    let a = png(&env, "a.png");
    let (code, out, err) = json_cmd(
        &env,
        &[
            "task",
            "create",
            "--file",
            "TASK.md",
            "--id",
            "C3-1",
            "--attach",
            &a,
            "--plan-gate",
            "auto",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let v = one_doc(&out);
    let keys: std::collections::BTreeSet<&str> =
        v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        [
            "attachments",
            "base",
            "base_sha",
            "branch",
            "contract",
            "events_file",
            "id",
            "plan_gate",
            "run_store",
            "seats",
            "state",
            "title",
            "worktree"
        ]
        .into_iter()
        .collect(),
        "{v}"
    );
    assert_eq!(v["state"], "New");
    assert_eq!(v["branch"], "toryo/C3-1");
    assert_eq!(v["base"], "main");
    let sha = common::git(&env.repo, &["rev-parse", "main"]);
    assert_eq!(v["base_sha"], sha.trim());
    let rs = std::path::PathBuf::from(v["run_store"].as_str().unwrap());
    assert!(rs.is_dir(), "{v}");
    assert!(
        std::path::Path::new(v["events_file"].as_str().unwrap()).starts_with(&rs),
        "{v}"
    );
    assert!(std::path::Path::new(v["worktree"].as_str().unwrap()).is_dir());
    attachment_entry_is_conformant(&v["attachments"][0], 1);
    assert!(rs.join("attachments").join("att-1.png").is_file());
    assert_eq!(v["plan_gate"], "auto");
    assert_eq!(v["seats"]["implementer"], "codex-openai");
}

/// Contract §1.5, §1.7, §2, §3: a `plan_gate: auto` task run to its final gate — `task show`
/// carries the new keys and `gates[]` with its seven fields; `approve --gate final --expect
/// <first 12 hex of the open gate's subject_digest>` decides it; `events_file` is JSON Lines with
/// `seq`, `ts` and `type`; every state shown is one of §3's.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_contract_s1_5_s1_7_s2_s3_a_task_through_its_gates() {
    use common::*;
    let env = setup("codex-openai");
    let (code, _, err) = json_cmd(
        &env,
        &[
            "task",
            "create",
            "--file",
            "TASK.md",
            "--id",
            "C5-1",
            "--plan-gate",
            "auto",
        ],
    );
    assert_eq!(code, 0, "{err}");
    let s = script(
        &env,
        "c5.json",
        json!({
            "planner": [turn(vec![plan()])],
            "implementer": [turn(vec![write("src/Calculator.psm1", DIVIDE), implementation()])],
            "reviewer": [turn(vec![approved()])],
        }),
    );
    let (code, err) = toryo(&env, &["run", "C5-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    let show = || {
        let (code, out, err) = json_cmd(&env, &["task", "show", "C5-1"]);
        assert_eq!(code, 0, "{err}");
        one_doc(&out)
    };
    let v = show();
    assert_eq!(v["state"], "WaitingFinalApproval");
    assert_eq!(v["plan_gate"], "auto");
    assert_eq!(v["attachments"], json!([]));
    assert_eq!(v["seats"]["reviewer"], "claude-max");
    let gates = v["gates"].as_array().unwrap();
    for g in gates {
        for k in [
            "gate",
            "occurrence",
            "status",
            "subject_digest",
            "reason",
            "requested_at",
            "resolved_at",
        ] {
            assert!(g.get(k).is_some(), "gates[] lacks `{k}`: {g}");
        }
    }
    let open = gates.iter().find(|g| g["status"] == "open").unwrap();
    assert_eq!(open["gate"], "final");
    let digest = open["subject_digest"].as_str().unwrap();
    // §1.7: a wrong --expect is refused, the right one approves
    let (code, err) = toryo(
        &env,
        &[
            "approve",
            "C5-1",
            "--gate",
            "final",
            "--expect",
            "000000000000",
        ],
        &[],
    );
    assert_ne!(code, 0, "{err}");
    assert_eq!(show()["state"], "WaitingFinalApproval");
    let (code, err) = toryo(
        &env,
        &[
            "approve",
            "C5-1",
            "--gate",
            "final",
            "--expect",
            &digest[..12],
        ],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    let (code, err) = toryo(&env, &["run", "C5-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(show()["state"], "Completed");
    // §2: JSON Lines, each with seq, ts and type; seq strictly increasing
    let text = std::fs::read_to_string(show()["events_file"].as_str().unwrap()).unwrap();
    let mut last = 0u64;
    for l in text.lines() {
        let e: Value = serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}"));
        let seq = e["seq"].as_u64().unwrap();
        assert!(seq > last, "{l}");
        last = seq;
        assert!(e["ts"].is_string() && e["type"].is_string(), "{l}");
    }
    assert!(text.contains("\"gate_auto_approved\""), "{text}");
    // §3: every state the log shows is one of the contract's
    let states = [
        "New",
        "Planning",
        "WaitingPlanApproval",
        "Implementing",
        "Checkpointing",
        "Verifying",
        "Fixing",
        "Reviewing",
        "WaitingFinalApproval",
        "Escalated",
        "Paused",
        "Completed",
        "Cancelled",
        "Failed",
    ];
    for l in text.lines() {
        let e: Value = serde_json::from_str(l).unwrap();
        if e["type"] == "state_changed" {
            for k in ["from", "to"] {
                let s = e[k].as_str().unwrap();
                assert!(states.contains(&s), "{s}: {l}");
            }
        }
    }
}

/// Contract §0.4: `3` is `task_active` — a decision on a task a running `run` holds (the M10
/// behaviour, `engine_e2e`, seen through the contract's eyes).
#[cfg(feature = "m0-kit")]
#[test]
fn m19_contract_s0_4_task_active_exits_3() {
    use common::*;
    let env = setup("codex-openai");
    create(&env, "C0-1");
    let s = script(&env, "c0.json", json!({"planner": [turn(vec![hang()])]}));
    let mut child = spawn(&env, &["run", "C0-1", "--fake-agents", &s], "c0.log");
    wait_until("the plan stage to run", 60, || {
        attempts(&env, "C0-1")
            .iter()
            .any(|a| a.stage == "plan" && a.status == toryo::engine::store::AttemptStatus::Running)
    });
    let (code, err) = toryo(
        &env,
        &["reject", "C0-1", "--gate", "plan", "--reason", "x"],
        &[],
    );
    let (scode, serr) = toryo(&env, &["stop", "C0-1"], &[]);
    let _ = child.wait();
    assert_eq!(code, 3, "{err}");
    assert!(err.contains("task_active"), "{err}");
    assert_eq!(scode, 0, "{serr}");
}

/// AC-21: the contract file is byte-identical to the owner's copy (commit e3e574b, plus the owner's amendment 1 of 2026-12-15) — no session
/// edits it (D-5). On Windows a checkout must not convert its line endings: the hash is of the
/// committed bytes, so CRLF is turned back into LF before hashing.
#[test]
fn m19_ac21_the_contract_file_is_the_owners_copy() {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/contracts/rustshot-v1.md");
    let bytes = std::fs::read(&p).unwrap();
    let text = String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    assert_eq!(
        toryo::engine::task::sha256_hex(text.as_bytes()),
        "459cfd538b06248f80cbd970ffd98ed86122c3f8e0e3a100b6c44f8e0ec05d1b"
    );
}

/// Contract §5 (amendment 1): a human-gated task through every decision — the event lines'
/// envelope and per-type fields (§5.2), `VERIFY_RESULT.json` (§5.3), no `base_sha` in `task
/// show` (§5.4) and what runs after each decision (§5.5). `task cleanup` keeps the branch, and a
/// `verify_command` without an exit code leaves `exit` out: contract proposals P-2 and P-3.
#[cfg(feature = "m0-kit")]
#[test]
fn m19_contract_s5_amendment_1_shapes_and_decisions() {
    use common::*;
    let env = setup("codex-openai");
    let (code, out, err) = json_cmd(
        &env,
        &["task", "create", "--file", "TASK.md", "--id", "C6-1"],
    );
    assert_eq!(code, 0, "{err}");
    let created = one_doc(&out);
    assert!(
        created["base_sha"].as_str().is_some_and(|s| s.len() == 40),
        "{created}"
    );
    let s = script(
        &env,
        "c6.json",
        json!({
            "planner": [turn(vec![plan()]), turn(vec![plan()])],
            "implementer": [turn(vec![write("src/Calculator.psm1", DIVIDE), implementation()])],
            "reviewer": [turn(vec![approved()])],
        }),
    );
    let show = || {
        let (code, out, err) = json_cmd(&env, &["task", "show", "C6-1"]);
        assert_eq!(code, 0, "{err}");
        one_doc(&out)
    };
    let open_digest = |gate: &str| -> String {
        let v = show();
        let g = v["gates"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["status"] == "open" && g["gate"] == gate)
            .unwrap_or_else(|| panic!("no open {gate} gate: {v}"))
            .clone();
        g["subject_digest"].as_str().unwrap()[..12].to_string()
    };
    let events = || -> Vec<Value> {
        let text = std::fs::read_to_string(show()["events_file"].as_str().unwrap()).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    };
    let (code, err) = toryo(&env, &["run", "C6-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(show()["state"], "WaitingPlanApproval");
    // §5.4: `task show` has no base_sha
    assert!(show().get("base_sha").is_none(), "{}", show());

    // §5.5 reject: records the rejection; the task waits, with no owner, for its revision
    let (code, err) = toryo(
        &env,
        &[
            "reject",
            "C6-1",
            "--gate",
            "plan",
            "--reason",
            "smaller steps",
        ],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    let v = show();
    assert_eq!(v["state"], "Planning", "{v}");
    assert!(v["active_owner"].is_null(), "{v}");
    let (code, err) = toryo(&env, &["run", "C6-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(show()["state"], "WaitingPlanApproval");

    // §5.5 approve plan (human gate): records the approval, does not drive the task
    let before = events().len();
    let d = open_digest("plan");
    let (code, err) = toryo(
        &env,
        &["approve", "C6-1", "--gate", "plan", "--expect", &d],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    let v = show();
    assert_eq!(v["state"], "Implementing", "{v}");
    assert!(v["active_owner"].is_null(), "{v}");
    assert!(
        events()[before..]
            .iter()
            .all(|e| e["type"] != "stage_started"),
        "approve ran a stage"
    );

    // §5.5 resume: recovers and drives the task itself, up to the next gate
    let (code, err) = toryo(&env, &["resume", "C6-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(show()["state"], "WaitingFinalApproval", "{err}");

    // §5.3: VERIFY_RESULT.json — pass and commands[] (name, exit, ms, output_tail)
    let t = task(&env, "C6-1");
    let vr: Value =
        serde_json::from_slice(&std::fs::read(t.artifacts().join("VERIFY_RESULT.json")).unwrap())
            .unwrap();
    assert!(vr["pass"].is_boolean(), "{vr}");
    let cmds = vr["commands"].as_array().unwrap();
    assert!(!cmds.is_empty(), "{vr}");
    for c in cmds {
        assert!(c["name"].is_string(), "{c}");
        assert!(c["exit"].is_i64() || c["exit"].is_null(), "{c}");
        assert!(c["ms"].is_u64(), "{c}");
        assert!(c["output_tail"].is_string(), "{c}");
    }

    // §5.5 approve final: completes the task; nothing runs after it
    let d = open_digest("final");
    let (code, err) = toryo(
        &env,
        &["approve", "C6-1", "--gate", "final", "--expect", &d],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    let v = show();
    assert_eq!(v["state"], "Completed", "{v}");
    let decided: Vec<&str> = v["gates"]
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["status"].as_str().unwrap())
        .collect();
    assert!(
        decided.contains(&"rejected") && decided.contains(&"approved"),
        "{v}"
    );

    // §5.2: every line has the envelope; the fields rustshot relies on, by type
    let all = events();
    let mut seen = std::collections::BTreeSet::new();
    for e in &all {
        assert_eq!(e["v"], 1, "{e}");
        assert!(e["seq"].is_u64() && e["ts"].is_string(), "{e}");
        assert_eq!(e["task"], "C6-1", "{e}");
        assert!(e["generation"].is_i64(), "{e}");
        let ty = e["type"].as_str().unwrap();
        seen.insert(ty.to_string());
        let need: &[&str] = match ty {
            "state_changed" => &["from", "to", "event"],
            "stage_started" => &["stage", "attempt"],
            "stage_finished" => &["stage", "attempt", "status"],
            "verify_command" => &["name", "timed_out", "ok"],
            "gate_opened" => &["gate", "occurrence"],
            "gate_auto_approved" => &["gate", "occurrence", "subject_digest"],
            "run_ended" => &["state", "next_action"],
            _ => &[],
        };
        for k in need {
            assert!(e.get(*k).is_some(), "`{ty}` lacks `{k}`: {e}");
        }
        if ty == "stage_finished" {
            let st = e["status"].as_str().unwrap();
            assert!(
                ["running", "succeeded", "failed", "interrupted", "cancelled"].contains(&st),
                "{e}"
            );
        }
        if ty == "verify_command" {
            // P-3: `exit` is an integer when present; a command without an exit code omits it
            assert!(e.get("exit").is_none_or(|x| x.is_i64()), "{e}");
        }
        if ty == "gate_opened" {
            assert!(
                ["plan", "final"].contains(&e["gate"].as_str().unwrap()),
                "{e}"
            );
        }
        assert!(
            ![
                "task_created",
                "gate_approved",
                "gate_rejected",
                "resumed",
                "task_cleaned"
            ]
            .contains(&ty),
            "§5.2 says there is no `{ty}` event"
        );
    }
    for ty in [
        "state_changed",
        "stage_started",
        "stage_finished",
        "verify_command",
        "gate_opened",
        "run_ended",
    ] {
        assert!(seen.contains(ty), "no `{ty}` event in {seen:?}");
    }

    // §5.5 cleanup: the worktree is removed; the branch is kept (contract proposal P-2)
    let (code, err) = toryo(&env, &["task", "cleanup", "C6-1"], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(!t.worktree.exists());
    let o = std::process::Command::new("git")
        .args(["-C"])
        .arg(&env.repo)
        .args(["rev-parse", "--verify", "--quiet", "refs/heads/toryo/C6-1"])
        .output()
        .unwrap();
    assert!(o.status.success(), "the branch toryo/C6-1 is kept");
}
