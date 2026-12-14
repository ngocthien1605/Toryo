//! M19 Part C — the automatic plan gate (`docs/tasks/M19/TASK.md`, D-3; AC-12 … AC-16): the
//! `--plan-gate auto|human` flag, frozen with the task; the plan gate approved by Toryo with the
//! occurrence's digest; the final gate always a human's. Through the `toryo` binary with fake
//! agents only.
#![cfg(feature = "m0-kit")]

mod common;

use common::m17::run_out;
use common::*;
use serde_json::{json, Value};

/// `toryo task <cmd> --file TASK.md --id <id> <extra…> --json` → (code, document, stderr).
fn task_json(env: &Env, cmd: &str, id: &str, extra: &[&str]) -> (i32, Value, String) {
    let mut args = vec![
        "--color", "never", "task", cmd, "--file", "TASK.md", "--id", id,
    ];
    args.extend_from_slice(extra);
    args.push("--json");
    let (code, out, err) = run_out(env, &args);
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}\n{err}"));
    (code, v, err)
}

/// `task show <id> --json`.
fn show(env: &Env, id: &str) -> Value {
    let (code, out, err) = run_out(env, &["--color", "never", "task", "show", id, "--json"]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

/// The frozen configuration of task `id`, as `task config <id>` prints it.
fn frozen(env: &Env, id: &str) -> Value {
    let (code, out, err) = run_out(env, &["--color", "never", "task", "config", id]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

/// `task create --plan-gate auto`.
fn create_auto(env: &Env, id: &str) {
    let (code, v, err) = task_json(env, "create", id, &["--plan-gate", "auto"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["plan_gate"], "auto", "{v}");
}

// ── C1: the flag, frozen (AC-12) ────────────────────────────────────────────────────────────

/// AC-12: `--plan-gate auto` is checked, frozen with the task (its digest covers it) and shown
/// by `task check`, `task create` and `task show --json`.
#[test]
fn m19_ac12_plan_gate_auto_is_frozen_and_shown() {
    let env = setup("codex-openai");
    let (code, v, err) = task_json(&env, "check", "PG-1", &["--plan-gate", "auto"]);
    assert_eq!((code, v["ok"].clone()), (0, json!(true)), "{err}");
    assert_eq!(v["plan_gate"], "auto");
    create_auto(&env, "PG-1");
    assert_eq!(show(&env, "PG-1")["plan_gate"], "auto");
    assert_eq!(frozen(&env, "PG-1")["plan_gate"], "auto");
    // `human`, given or not: the same frozen configuration as before M19 (no key, AC-16)
    let (code, v, err) = task_json(&env, "create", "PG-2", &["--plan-gate", "human"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["plan_gate"], "human");
    create(&env, "PG-3");
    for id in ["PG-2", "PG-3"] {
        assert_eq!(show(&env, id)["plan_gate"], "human");
        assert!(frozen(&env, id).get("plan_gate").is_none(), "{id}");
    }
    assert_eq!(
        task(&env, "PG-2").config_sha256,
        task(&env, "PG-3").config_sha256
    );
    assert_ne!(
        task(&env, "PG-1").config_sha256,
        task(&env, "PG-3").config_sha256
    );
}

/// AC-12: any other value is a problem of class `plan_gate` (exit 1, nothing made) — the same
/// from `check` and `create`; it is not a usage error.
#[test]
fn m19_ac12_another_plan_gate_value_is_class_plan_gate() {
    let env = setup("codex-openai");
    for v in ["Auto", "yes", ""] {
        for cmd in ["check", "create"] {
            let (code, doc, err) = task_json(&env, cmd, "PG-X", &["--plan-gate", v]);
            assert_eq!(code, 1, "{cmd} {v:?}: {err}");
            let classes: Vec<&str> = doc["problems"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|p| p["class"].as_str())
                .collect();
            assert_eq!(classes, ["plan_gate"], "{cmd} {v:?}: {doc}");
        }
    }
    assert!(!task_exists(&env, "PG-X"));
}

fn task_exists(env: &Env, id: &str) -> bool {
    let i = id.to_string();
    db(env)
        .read(move |tx| toryo::engine::store::get_task(tx, &i))
        .is_ok()
}

/// AC-12: `task config --reload` keeps the task's plan gate — it is the task's, never the files'.
#[test]
fn m19_ac12_reload_keeps_the_plan_gate() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-R");
    // the task waits at a gate (with --plan-gate auto: the final one, C3)
    let s = script(
        &env,
        "r.json",
        json!({
            "planner": [turn(vec![plan()])],
            "implementer": [turn(vec![write("src/Calculator.psm1", DIVIDE), implementation()])],
            "reviewer": [turn(vec![approved()])],
        }),
    );
    let _ = toryo(&env, &["run", "PG-R", "--fake-agents", &s], &[]);
    assert!(task(&env, "PG-R").state.is_waiting());
    let before = task(&env, "PG-R").config_sha256;
    let text = std::fs::read_to_string(&env.config).unwrap();
    std::fs::write(
        &env.config,
        format!("{text}context:\n  budget_kb:\n    planner: 41\n"),
    )
    .unwrap();
    let (code, err) = toryo(&env, &["task", "config", "PG-R", "--reload"], &[]);
    assert_eq!(code, 0, "{err}");
    assert_ne!(task(&env, "PG-R").config_sha256, before, "{err}");
    let f = frozen(&env, "PG-R");
    assert_eq!(f["plan_gate"], "auto", "{f}");
    assert_eq!(f["repo"]["context"]["budget_kb"]["planner"], 41, "{f}");
    assert_eq!(show(&env, "PG-R")["plan_gate"], "auto");
}
