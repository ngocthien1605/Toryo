//! M19 Part C — the automatic plan gate (`docs/tasks/M19/TASK.md`, D-3; AC-12 … AC-16): the
//! `--plan-gate auto|human` flag, frozen with the task; the plan gate approved by Toryo with the
//! occurrence's digest; the final gate always a human's. Through the `toryo` binary with fake
//! agents only.
#![cfg(feature = "m0-kit")]

mod common;

use common::m17::run_out;
use common::*;
use serde_json::{json, Value};
use toryo::engine::PipelineState as St;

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

// ── C2–C5: the automatic plan gate (AC-13 … AC-16) ──────────────────────────────────────────

/// The happy script: a plan, an implementation, an approving review.
fn happy(env: &Env, name: &str) -> String {
    script(
        env,
        name,
        json!({
            "planner": [turn(vec![plan()])],
            "implementer": [turn(vec![write("src/Calculator.psm1", DIVIDE), implementation()])],
            "reviewer": [turn(vec![approved()])],
        }),
    )
}

/// `(gate, occurrence, status, approved_by)` of every approval row of task `id`.
fn approvals(env: &Env, id: &str) -> Vec<(String, u32, String, Option<String>)> {
    let i = id.to_string();
    db(env)
        .read(move |tx| {
            let mut st = tx.prepare(
                "SELECT gate, occurrence, status, approved_by FROM approvals WHERE task_id = ?1 ORDER BY requested_at, gate, occurrence",
            )?;
            let rows = st.query_map([i], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?;
            Ok(rows.collect::<Result<Vec<_>, _>>()?)
        })
        .unwrap()
}

/// The `gate_auto_approved` events of task `id`.
fn auto_events(env: &Env, id: &str) -> Vec<Value> {
    common::m17::events(env, id)
        .into_iter()
        .filter(|e| e["type"] == "gate_auto_approved")
        .collect()
}

/// AC-13, AC-14: a valid plan opens the plan gate; Toryo approves it with that occurrence's
/// digest (approver `auto (plan_gate)`), writes `gate_auto_approved` and runs on in the same run —
/// to the final gate, which waits for a human. `watch` and `status` show the approval.
#[test]
fn m19_ac13_ac14_auto_approves_the_plan_and_waits_at_the_final_gate() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-A");
    let s = happy(&env, "a.json");
    let (code, err) = toryo(&env, &["run", "PG-A", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    let t = task(&env, "PG-A");
    assert_eq!(t.state, St::WaitingFinalApproval, "{err}");
    let ap = approvals(&env, "PG-A");
    assert_eq!(
        ap,
        vec![
            (
                "plan".into(),
                1,
                "approved".into(),
                Some("auto (plan_gate)".into())
            ),
            ("final".into(), 2, "open".into(), None),
        ]
    );
    let doc = show(&env, "PG-A");
    let plan_gate = doc["gates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["gate"] == "plan")
        .unwrap()
        .clone();
    let ev = auto_events(&env, "PG-A");
    assert_eq!(ev.len(), 1, "{ev:?}");
    assert_eq!(ev[0]["gate"], "plan");
    assert_eq!(ev[0]["occurrence"], 1);
    assert_eq!(
        ev[0]["subject_digest"], plan_gate["subject_digest"],
        "{doc}"
    );
    assert!(err.contains("plan gate approved automatically"), "{err}");
    // DECISIONS.md names the approver
    let d = std::fs::read_to_string(t.artifacts().join("DECISIONS.md")).unwrap();
    assert!(d.contains("by auto (plan_gate)"), "{d}");
    // watch (the event log) and status show it
    let (code, out, werr) = run_out(&env, &["--color", "never", "watch", "PG-A", "--no-follow"]);
    assert_eq!(code, 0, "{werr}");
    assert!(
        format!("{out}{werr}").contains("plan gate approved automatically"),
        "{out}{werr}"
    );
    let st = status_out(&env, "PG-A");
    assert!(st.contains("approved automatically"), "{st}");
    // the final gate is a human's: a second run still waits
    let (code, err) = toryo(&env, &["run", "PG-A", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-A").state, St::WaitingFinalApproval);
    assert_eq!(auto_events(&env, "PG-A").len(), 1);
}

/// AC-15: a crash after the plan gate opened and before Toryo approved it — `resume` approves it
/// automatically and runs on, without a human.
#[test]
fn m19_ac15_resume_approves_a_plan_gate_a_crash_left_open() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-C");
    let s = happy(&env, "c.json");
    let (code, err) = toryo(
        &env,
        &["run", "PG-C", "--fake-agents", &s],
        &[("TORYO_TEST_CRASH_AT", "plan_gate:before_auto_approve")],
    );
    assert_eq!(code, 86, "{err}");
    assert_eq!(task(&env, "PG-C").state, St::WaitingPlanApproval);
    assert_eq!(approvals(&env, "PG-C")[0].2, "open");
    let (code, err) = toryo(&env, &["resume", "PG-C", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-C").state, St::WaitingFinalApproval, "{err}");
    assert_eq!(
        approvals(&env, "PG-C")[0].3.as_deref(),
        Some("auto (plan_gate)")
    );
    assert_eq!(auto_events(&env, "PG-C").len(), 1);
}

/// AC-16: `--yes` keeps its own path (both gates, approved by the user running it) and a task
/// without the new flags waits at the plan gate as before.
#[test]
fn m19_ac16_yes_and_a_task_without_the_flag_behave_as_before() {
    let env = setup("codex-openai");
    create(&env, "PG-H");
    let s = happy(&env, "h.json");
    let (code, err) = toryo(&env, &["run", "PG-H", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-H").state, St::WaitingPlanApproval);
    // resume does not approve it either
    let (code, err) = toryo(&env, &["resume", "PG-H", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-H").state, St::WaitingPlanApproval);
    assert!(auto_events(&env, "PG-H").is_empty());
    for (id, flags) in [("PG-Y", vec![]), ("PG-YA", vec!["--plan-gate", "auto"])] {
        let (code, _, err) = task_json(&env, "create", id, &flags);
        assert_eq!(code, 0, "{err}");
        let (code, err) = toryo(&env, &["run", id, "--yes", "--fake-agents", &s], &[]);
        assert_eq!(code, 0, "{err}");
        assert_eq!(task(&env, id).state, St::Completed, "{err}");
        assert!(auto_events(&env, id).is_empty(), "{id}");
        assert!(
            approvals(&env, id)
                .iter()
                .all(|a| a.2 == "approved" && a.3.as_deref() != Some("auto (plan_gate)")),
            "{id}"
        );
    }
}

/// Edge case 17: `toryo run A B` with two `plan_gate: auto` tasks — each child approves its own
/// plan gate.
#[test]
fn m19_ec17_multi_run_each_child_approves_its_own_plan_gate() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-M1");
    create_auto(&env, "PG-M2");
    let s = happy(&env, "m.json");
    let (code, err) = toryo(&env, &["run", "PG-M1", "PG-M2", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    for id in ["PG-M1", "PG-M2"] {
        assert_eq!(
            task(&env, id).state,
            St::WaitingFinalApproval,
            "{id}: {err}"
        );
        let ev = auto_events(&env, id);
        assert_eq!(ev.len(), 1, "{id}");
        assert_eq!(ev[0]["task"], id, "{ev:?}");
    }
}

/// Edge case 18: a plan that fails its schema after the correction turn escalates as today, and
/// no gate opens.
#[test]
fn m19_ec18_an_invalid_plan_escalates_and_opens_no_gate() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-S");
    let bad = || {
        turn(vec![
            json!({"kind":"complete","structured":{"not":"a plan"}}),
        ])
    };
    let s = script(
        &env,
        "s.json",
        json!({ "planner": [bad(), bad(), bad(), bad()] }),
    );
    let (code, err) = toryo(&env, &["run", "PG-S", "--fake-agents", &s], &[]);
    assert_eq!(code, 1, "{err}");
    assert_eq!(task(&env, "PG-S").state, St::Escalated, "{err}");
    assert!(approvals(&env, "PG-S").is_empty());
    assert!(auto_events(&env, "PG-S").is_empty());
}

/// Edge case 19: `reject --gate plan` and the automatic approval — the first decision wins, the
/// other is refused with today's message. A reject that comes first (the gate a crash left open)
/// sends the plan back; the revision's new occurrence is approved automatically. A reject after
/// the automatic approval is refused: no plan gate is open.
#[test]
fn m19_ec19_reject_and_the_automatic_approval_first_decision_wins() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-J");
    let s = script(
        &env,
        "j.json",
        json!({
            "planner": [turn(vec![plan()]), turn(vec![plan()])],
            "implementer": [turn(vec![write("src/Calculator.psm1", DIVIDE), implementation()])],
            "reviewer": [turn(vec![approved()])],
        }),
    );
    let (code, err) = toryo(
        &env,
        &["run", "PG-J", "--fake-agents", &s],
        &[("TORYO_TEST_CRASH_AT", "plan_gate:before_auto_approve")],
    );
    assert_eq!(code, 86, "{err}");
    // the human's reject comes first
    let (code, err) = toryo(
        &env,
        &["reject", "PG-J", "--gate", "plan", "--reason", "cover zero"],
        &[],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-J").state, St::Planning);
    let (code, err) = toryo(&env, &["run", "PG-J", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "PG-J").state, St::WaitingFinalApproval, "{err}");
    let plans: Vec<_> = approvals(&env, "PG-J")
        .into_iter()
        .filter(|a| a.0 == "plan")
        .collect();
    assert_eq!(
        plans,
        vec![
            ("plan".into(), 1, "rejected".into(), None),
            (
                "plan".into(),
                2,
                "approved".into(),
                Some("auto (plan_gate)".into())
            ),
        ]
    );
    // the automatic approval came first: a reject now is refused, as today
    let (code, err) = toryo(
        &env,
        &["reject", "PG-J", "--gate", "plan", "--reason", "too late"],
        &[],
    );
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("no open Plan gate"), "{err}");
    assert_eq!(task(&env, "PG-J").state, St::WaitingFinalApproval);
}

/// `task show --json` and `status` of a task whose run store `task cleanup` removed (its frozen
/// configuration and attachments with it) still work: `plan_gate` falls back to `human`,
/// `attachments` to `[]` (XI).
#[test]
fn m19_show_and_status_after_cleanup_still_work() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-K");
    let (code, err) = toryo(&env, &["task", "cleanup", "PG-K", "--force"], &[]);
    assert_eq!(code, 0, "{err}");
    assert!(!task(&env, "PG-K").run_store.exists());
    let doc = show(&env, "PG-K");
    assert_eq!(doc["plan_gate"], "human", "{doc}");
    assert_eq!(doc["attachments"], json!([]), "{doc}");
    let st = status_out(&env, "PG-K");
    assert!(st.contains("PG-K") && st.contains("Cancelled"), "{st}");
}

/// Z3 review: a plan changed on disk while an automatic plan gate was left open (a crash before
/// the approval) is never approved: `resume`'s recovery escalates `artifact_tampered` before the
/// run loop reaches the automatic approval, and no `gate_auto_approved` is written.
#[test]
fn m19_a_failed_automatic_approval_escalates_and_approves_nothing() {
    let env = setup("codex-openai");
    create_auto(&env, "PG-T");
    let s = happy(&env, "t.json");
    let (code, err) = toryo(
        &env,
        &["run", "PG-T", "--fake-agents", &s],
        &[("TORYO_TEST_CRASH_AT", "plan_gate:before_auto_approve")],
    );
    assert_eq!(code, 86, "{err}");
    // every stored version of the plan artifact is changed on disk
    assert!(
        tamper(&task(&env, "PG-T").run_store, "plan") > 0,
        "no stored plan found"
    );
    let (code, err) = toryo(&env, &["resume", "PG-T", "--fake-agents", &s], &[]);
    assert_eq!(code, 1, "{err}");
    let t = task(&env, "PG-T");
    assert_eq!(t.state, St::Escalated, "{err}");
    let reason = t.machine.reason().unwrap_or("").to_string();
    assert!(
        reason.starts_with("artifact_tampered") || reason.starts_with("subject_changed"),
        "{reason}"
    );
    assert!(auto_events(&env, "PG-T").is_empty());
    assert!(approvals(&env, "PG-T").iter().all(|a| a.2 != "approved"));
}

/// Appends a byte to every stored version of the artifact `logical` of a run store (and to its
/// view `<logical>.json`); the number of files changed.
fn tamper(run_store: &std::path::Path, logical: &str) -> usize {
    let mut stack = vec![run_store.to_path_buf()];
    let mut changed = 0;
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let parent = |q: &std::path::Path| q.file_name().map(|n| n.to_os_string());
            if p.is_dir() {
                stack.push(p);
            } else if (p.parent().and_then(parent) == Some(logical.into())
                && p.parent().and_then(|q| q.parent()).and_then(parent) == Some("artifacts".into()))
                || p.file_name() == Some(format!("{logical}.json").as_ref())
            {
                let mut b = std::fs::read(&p).unwrap();
                b.extend_from_slice(b" ");
                std::fs::write(&p, b).unwrap();
                changed += 1;
            }
        }
    }
    changed
}

/// Z3 review: one task whose frozen configuration no longer matches its SHA-256 does not stop
/// `status` for every task, nor `task show` for itself: its plan gate is unknown (`null`, and an
/// inert line in `status`), the other tasks are listed as before (XN).
#[test]
fn m19_a_tampered_frozen_configuration_does_not_stop_status_or_show() {
    let env = setup("codex-openai");
    create(&env, "PG-1");
    create_auto(&env, "PG-2");
    assert!(tamper(&task(&env, "PG-2").run_store, "config") > 0);
    let (code, out, err) = run_out(&env, &["status"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("PG-1") && out.contains("PG-2"), "{out}");
    assert!(out.contains("plan gate: unknown"), "{out}");
    let (code, out, err) = run_out(&env, &["task", "show", "PG-2", "--json"]);
    assert_eq!(code, 0, "{err}");
    let doc: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(doc["plan_gate"], Value::Null, "{doc}");
    assert_eq!(doc["id"], "PG-2", "{doc}");
}

/// Z3 review: the human summary of `task check` names the plan gate it would freeze.
#[test]
fn m19_task_check_text_names_the_plan_gate() {
    let env = setup("codex-openai");
    for (flags, want) in [
        (vec!["--plan-gate", "auto"], "plan gate auto"),
        (vec![], "plan gate human"),
    ] {
        let mut args = vec![
            "--color", "never", "task", "check", "--file", "TASK.md", "--id", "PG-X",
        ];
        args.extend_from_slice(&flags);
        let (code, _, err) = run_out(&env, &args);
        assert_eq!(code, 0, "{err}");
        assert!(err.contains(want), "{want}: {err}");
    }
}
