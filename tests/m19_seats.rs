//! M19 Part D — per-task seats (`docs/tasks/M19/TASK.md`, D-4; AC-17 … AC-20): `--seat
//! <role>=<profile>` for one task, frozen with it; the fallback chain, the best-of-N refusal,
//! `reviewer-differs-from-builder` and the R51 evidence check judge the overridden seats. Through
//! the `toryo` binary with fake agents only.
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

fn show(env: &Env, id: &str) -> Value {
    let (code, out, err) = run_out(env, &["--color", "never", "task", "show", id, "--json"]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

fn frozen(env: &Env, id: &str) -> Value {
    let (code, out, err) = run_out(env, &["--color", "never", "task", "config", id]);
    assert_eq!(code, 0, "{err}");
    serde_json::from_str(&out).unwrap()
}

/// The classes of a failed document's problems.
fn classes(v: &Value) -> Vec<String> {
    v["problems"]
        .as_array()
        .unwrap_or_else(|| panic!("{v}"))
        .iter()
        .filter_map(|p| p["class"].as_str().map(str::to_string))
        .collect()
}

/// The machine config of the fixture with a third profile, `codex-b`.
fn with_codex_b(env: &Env) {
    std::fs::write(
        &env.machine,
        format!("{MACHINE_PROFILES}  codex-b: {{ kind: codex, billing: subscription, exe: codex-not-installed }}\n{MACHINE_FLOOR}"),
    )
    .unwrap();
}

/// AC-17, edge case 21: the effective profile of each seat is frozen and shown as `seats` by
/// `task check`, `task create` and `task show`; a task without `--seat` shows its configured
/// profiles and keeps the M17 configuration (no `seats` key).
#[test]
fn m19_ac17_a_seat_override_is_frozen_and_shown() {
    let env = setup("codex-openai");
    let seat = [
        "--seat",
        "reviewer=codex-openai",
        "--seat",
        "planner=codex-openai",
    ];
    let (code, v, err) = task_json(&env, "check", "ST-1", &seat);
    assert_eq!(code, 0, "{err}");
    let want = json!({"planner": "codex-openai", "implementer": "codex-openai", "reviewer": "codex-openai"});
    assert_eq!(v["seats"], want, "{v}");
    let (code, v, err) = task_json(&env, "create", "ST-1", &seat);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["seats"], want, "{v}");
    assert_eq!(show(&env, "ST-1")["seats"], want);
    let f = frozen(&env, "ST-1");
    assert_eq!(
        f["seats"],
        json!({"planner": "codex-openai", "reviewer": "codex-openai"}),
        "{f}"
    );
    assert_eq!(f["repo"]["roles"]["planner"]["profile"], "codex-openai");
    let t = task(&env, "ST-1");
    assert_eq!(
        (t.planner.as_str(), t.reviewer.as_str()),
        ("codex-openai", "codex-openai")
    );
    // without --seat: the configured profiles, and no `seats` in the frozen configuration
    create(&env, "ST-2");
    assert_eq!(
        show(&env, "ST-2")["seats"],
        json!({"planner": "claude-max", "implementer": "codex-openai", "reviewer": "claude-max"})
    );
    assert!(frozen(&env, "ST-2").get("seats").is_none());
}

/// AC-17: an unknown role, a role given twice, a profile the machine config lacks and a value
/// without `=` are refused with class `seat`, the same by `check` and `create`, nothing made.
#[test]
fn m19_ac17_bad_seats_are_class_seat() {
    let env = setup("codex-openai");
    for seat in [
        vec!["--seat", "builder=codex-openai"],
        vec![
            "--seat",
            "reviewer=codex-openai",
            "--seat",
            "reviewer=claude-max",
        ],
        vec!["--seat", "reviewer=no-such-profile"],
        vec!["--seat", "reviewer"],
    ] {
        for cmd in ["check", "create"] {
            let (code, v, err) = task_json(&env, cmd, "ST-X", &seat);
            assert_eq!(code, 1, "{cmd} {seat:?}: {err}");
            assert_eq!(classes(&v), ["seat"], "{cmd} {seat:?}: {v}");
        }
    }
    let (code, _, err) = run_out(&env, &["task", "show", "ST-X"]);
    assert_ne!(code, 0, "{err}");
}

/// AC-18: an implementer override replaces the primary profile and keeps the configured fallback
/// chain, without that profile.
#[test]
fn m19_ac18_an_implementer_override_keeps_the_fallback_chain_without_it() {
    let env = setup("codex-openai");
    with_codex_b(&env);
    let text = std::fs::read_to_string(&env.config).unwrap();
    std::fs::write(
        &env.config,
        text.replace(
            "implementer: { profile: codex-openai }",
            "implementer: { profile: codex-openai, fallback: [codex-b, claude-max] }",
        ),
    )
    .unwrap();
    let (code, _, err) = task_json(&env, "create", "ST-F", &["--seat", "implementer=codex-b"]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "ST-F").implementers, ["codex-b", "claude-max"]);
    let (code, _, err) = task_json(
        &env,
        "create",
        "ST-G",
        &["--seat", "implementer=claude-max"],
    );
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "ST-G").implementers, ["claude-max", "codex-b"]);
}

/// AC-18: `--seat implementer=…` with best-of-N `candidates` is refused with class `seat`; the
/// other seats may still be overridden.
#[test]
fn m19_ac18_an_implementer_override_with_candidates_is_refused() {
    let env = common::m17::setup_bon("[codex-openai, codex-openai]", "", &[]);
    for cmd in ["check", "create"] {
        let (code, v, err) = task_json(&env, cmd, "ST-B", &["--seat", "implementer=claude-max"]);
        assert_eq!(code, 1, "{cmd}: {err}");
        assert_eq!(classes(&v), ["seat"], "{v}");
        assert!(
            v["problems"][0]["message"]
                .as_str()
                .unwrap()
                .contains("candidates"),
            "{v}"
        );
    }
    let (code, _, err) = task_json(&env, "check", "ST-B", &["--seat", "planner=codex-openai"]);
    assert_eq!(code, 0, "{err}");
}

/// The org chart fixture with `reviewer-differs-from-builder: <level>` (Codex implements,
/// Claude reviews).
fn org(level: &str) -> Env {
    let org = ORGCHART.replace("IMPLEMENTER", "codex-openai")
        + &format!("checks:\n  reviewer-differs-from-builder: {level}\n");
    setup_orgchart("codex-openai", "", &[(".toryo/toryo-orgchart.yaml", &org)])
}

/// AC-19, edge case 15: `--seat implementer=X` where X is also the reviewer's profile —
/// `error` refuses at check and create (class `seat`), `warn` adds a warning to `warnings`, `off`
/// says nothing.
#[test]
fn m19_ec15_reviewer_differs_from_builder_judges_the_overridden_seats() {
    let seat = ["--seat", "implementer=claude-max"];
    let env = org("error");
    // the configured seats differ: no problem without the override
    let (code, _, err) = task_json(&env, "check", "ST-E", &[]);
    assert_eq!(code, 0, "{err}");
    for cmd in ["check", "create"] {
        let (code, v, err) = task_json(&env, cmd, "ST-E", &seat);
        assert_eq!(code, 1, "{cmd}: {err}");
        assert_eq!(classes(&v), ["seat"], "{v}");
        assert!(
            v["problems"][0]["message"]
                .as_str()
                .unwrap()
                .contains("reviewer-differs-from-builder"),
            "{v}"
        );
    }
    let env = org("warn");
    // `task create --json` keeps the shape of contract §1.3: the warning is a human line
    let (code, _, err) = task_json(&env, "create", "ST-W", &seat);
    assert_eq!(code, 0, "{err}");
    assert!(err.contains("reviewer-differs-from-builder"), "{err}");
    let (code, v, err) = task_json(&env, "check", "ST-W2", &seat);
    assert_eq!(code, 0, "{err}");
    let w: Vec<&str> = v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        w.iter()
            .any(|w| w.contains("reviewer-differs-from-builder")),
        "{v}"
    );
    let env = org("off");
    let (code, v, err) = task_json(&env, "check", "ST-O", &seat);
    assert_eq!(code, 0, "{err}");
    assert!(
        !v["warnings"].to_string().contains("reviewer-differs"),
        "{v}"
    );
}

/// Edge case 14: `task config --reload` after the configured implementer changed — the task keeps
/// its `--seat` override.
#[test]
fn m19_ec14_reload_keeps_the_seat_override() {
    let env = setup("codex-openai");
    with_codex_b(&env);
    let (code, _, err) = task_json(
        &env,
        "create",
        "ST-R",
        &["--seat", "implementer=claude-max"],
    );
    assert_eq!(code, 0, "{err}");
    let s = script(&env, "r.json", json!({"planner": [turn(vec![plan()])]}));
    let (code, err) = toryo(&env, &["run", "ST-R", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "ST-R").state, St::WaitingPlanApproval);
    let text = std::fs::read_to_string(&env.config).unwrap();
    std::fs::write(
        &env.config,
        text.replace(
            "implementer: { profile: codex-openai }",
            "implementer: { profile: codex-b }",
        ),
    )
    .unwrap();
    let (code, err) = toryo(&env, &["task", "config", "ST-R", "--reload"], &[]);
    assert_eq!(code, 0, "{err}");
    let t = task(&env, "ST-R");
    assert_eq!(t.implementers[0], "claude-max", "{err}");
    assert_eq!(
        frozen(&env, "ST-R")["seats"],
        json!({"implementer": "claude-max"})
    );
    assert_eq!(show(&env, "ST-R")["seats"]["implementer"], "claude-max");
}

/// AC-20: the R51 evidence check applies to an overridden profile exactly as to a configured one
/// — `codex-b`, unverified and not faked, stops the run before anything runs.
#[test]
fn m19_ac20_the_r51_evidence_check_covers_an_overridden_profile() {
    let env = setup("codex-openai");
    with_codex_b(&env);
    let (code, _, err) = task_json(&env, "create", "ST-V", &["--seat", "implementer=codex-b"]);
    assert_eq!(code, 0, "{err}");
    let p = env.root.join("ev.json");
    std::fs::write(
        &p,
        serde_json::to_vec(&json!({
            "turns": {"planner": [turn(vec![plan()])]},
            "only_profiles": ["claude-max", "codex-openai"],
        }))
        .unwrap(),
    )
    .unwrap();
    let (code, err) = toryo(
        &env,
        &["run", "ST-V", "--yes", "--fake-agents", p.to_str().unwrap()],
        &[],
    );
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("unverified profiles (R51):"), "{err}");
    assert!(err.contains("  - codex-b: "), "{err}");
    assert_eq!(task(&env, "ST-V").state, St::New, "nothing ran: {err}");
}

/// Z3 review (D-4: a seat override is that seat's only): `--seat planner=X` changes the planner
/// alone — a reviewer and an implementer fallback that the configuration leaves to default to the
/// planner keep the configured planner's profile (XO).
#[test]
fn m19_a_planner_override_leaves_the_defaulted_reviewer_and_fallback() {
    let env = setup("codex-openai");
    with_codex_b(&env);
    let (code, v, err) = task_json(&env, "create", "ST-P", &["--seat", "planner=codex-b"]);
    assert_eq!(code, 0, "{err}");
    let want =
        json!({"planner": "codex-b", "implementer": "codex-openai", "reviewer": "claude-max"});
    assert_eq!(v["seats"], want, "{v}");
    assert_eq!(show(&env, "ST-P")["seats"], want);
    let t = task(&env, "ST-P");
    assert_eq!(t.implementers, vec!["codex-openai", "claude-max"]);
    // the frozen configuration holds them (a reload applies the same rule to the files)
    let f = frozen(&env, "ST-P");
    assert_eq!(
        f["repo"]["roles"]["reviewer"]["profile"], "claude-max",
        "{f}"
    );
    assert_eq!(
        f["repo"]["roles"]["implementer"]["fallback"],
        json!(["claude-max"]),
        "{f}"
    );
}

/// Z3 review: `task config --reload` judges the task's seat overrides over the new files the
/// way `task create` does — at `error`, a reload that would make the implementer and the
/// overridden reviewer one kind is refused and changes nothing (XP).
#[test]
fn m19_a_reload_judges_the_overridden_seats_like_create() {
    let env = org("error");
    let (code, _, err) = task_json(&env, "create", "ST-K", &["--seat", "reviewer=claude-max"]);
    assert_eq!(code, 0, "{err}");
    let s = script(&env, "k.json", json!({"planner": [turn(vec![plan()])]}));
    let (code, err) = toryo(&env, &["run", "ST-K", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(task(&env, "ST-K").state, St::WaitingPlanApproval);
    let before = task(&env, "ST-K").config_sha256;
    let org_file = env.repo.join(".toryo").join("toryo-orgchart.yaml");
    let text = std::fs::read_to_string(&org_file).unwrap();
    std::fs::write(
        &org_file,
        text.replace(
            "implementer: { profile: codex-openai }",
            "implementer: { profile: claude-max }",
        ),
    )
    .unwrap();
    let (code, err) = toryo(&env, &["task", "config", "ST-K", "--reload"], &[]);
    assert_ne!(code, 0, "{err}");
    assert!(err.contains("reviewer-differs-from-builder"), "{err}");
    assert!(err.contains("nothing was changed"), "{err}");
    let t = task(&env, "ST-K");
    assert_eq!(t.config_sha256, before);
    assert_eq!(t.implementers[0], "codex-openai");
}
