//! M19 Part B — screenshot attachments (`docs/tasks/M19/TASK.md`, D-1, D-2; AC-5 … AC-11):
//! `task create --attach`, the frozen copies and their manifest, delivery to every agent turn by
//! profile kind, the post-turn re-hash and the untrusted note. Through the `toryo` binary with fake
//! agents only.
#![cfg(feature = "m0-kit")]

mod common;

use std::path::{Path, PathBuf};

use common::m17::run_out;
use common::*;
use serde_json::{json, Value};

/// A small PNG: the 8 magic bytes and a tail that makes each one distinct.
fn png(tail: &str) -> Vec<u8> {
    let mut b = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    b.extend_from_slice(tail.as_bytes());
    b
}

/// A small JPEG: its 3 magic bytes and a tail.
fn jpeg(tail: &str) -> Vec<u8> {
    let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0];
    b.extend_from_slice(tail.as_bytes());
    b
}

/// Write `bytes` to `<root>/<name>` and return the path.
fn image(env: &Env, name: &str, bytes: &[u8]) -> PathBuf {
    let p = env.root.join(name);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, bytes).unwrap();
    p
}

/// `toryo task <cmd> --file TASK.md --id <id> [--attach …] --json` → (code, document, stderr).
fn task_json(env: &Env, cmd: &str, id: &str, attach: &[&Path]) -> (i32, Value, String) {
    task_json_env(env, cmd, id, attach, &[])
}

fn task_json_env(
    env: &Env,
    cmd: &str,
    id: &str,
    attach: &[&Path],
    extra: &[(&str, &str)],
) -> (i32, Value, String) {
    let mut args: Vec<String> = [
        "--color", "never", "task", cmd, "--file", "TASK.md", "--id", id,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    for a in attach {
        args.push("--attach".into());
        args.push(a.display().to_string());
    }
    args.push("--json".into());
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    let o = command(env, &a, extra).output().unwrap();
    let out = String::from_utf8_lossy(&o.stdout).to_string();
    let v: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    (
        o.status.code().unwrap_or(-1),
        v,
        String::from_utf8_lossy(&o.stderr).to_string(),
    )
}

/// The `attachment` problems of a failed document.
fn attachment_problems(v: &Value) -> Vec<String> {
    v["problems"]
        .as_array()
        .unwrap_or(&Vec::new())
        .iter()
        .filter(|p| p["class"] == "attachment")
        .map(|p| p["message"].as_str().unwrap().to_string())
        .collect()
}

// ── B1: validation (AC-5) ──────────────────────────────────────────────────────────────────

/// AC-5: a PNG and a JPEG are accepted by their bytes; `task check` lists them with index, file,
/// media type, bytes and SHA-256.
#[test]
fn m19_ac05_png_and_jpeg_are_accepted_by_their_bytes() {
    let env = setup("codex-openai");
    let a = image(&env, "shot.png", &png("one"));
    let b = image(&env, "photo.jpeg", &jpeg("two"));
    let (code, v, err) = task_json(&env, "check", "AT-1", &[&a, &b]);
    assert_eq!(code, 0, "{err}");
    let list = v["attachments"].as_array().unwrap();
    assert_eq!(list.len(), 2, "{v}");
    assert_eq!(
        list[0],
        json!({"index": 1, "file": "att-1.png", "media_type": "image/png", "bytes": 11,
               "sha256": toryo::engine::task::sha256_hex(&png("one"))})
    );
    assert_eq!(list[1]["file"], "att-2.jpg");
    assert_eq!(list[1]["media_type"], "image/jpeg");
    assert!(!v.to_string().contains("shot.png"), "an original name: {v}");
}

/// AC-5: another type, an empty file, a file over 10 MiB, more than 8 files, a missing path, an
/// unreadable path and a folder are refused with class `attachment`.
#[test]
fn m19_ac05_every_refused_kind_is_class_attachment() {
    let env = setup("codex-openai");
    let gif = image(&env, "a.png", b"GIF89a-not-a-png");
    let empty = image(&env, "empty.png", b"");
    let mut big = png("x");
    big.resize(10 * 1024 * 1024 + 1, 0);
    let big = image(&env, "big.png", &big);
    let missing = env.root.join("missing.png");
    let blocked = image(&env, "file.png", &png("f")).join("inside.png");
    let folder = env.root.join("folder.png");
    std::fs::create_dir_all(&folder).unwrap();
    for (name, p, words) in [
        ("other type", &gif, "not a PNG or JPEG"),
        ("empty", &empty, "empty"),
        ("over 10 MiB", &big, "at most 10485760 bytes"),
        ("missing", &missing, "cannot read it"),
        ("unreadable", &blocked, "cannot read it"),
        ("folder", &folder, "a folder"),
    ] {
        let (code, v, err) = task_json(&env, "check", "RF-1", &[p.as_path()]);
        assert_eq!(code, 1, "{name}: {err}");
        let found = attachment_problems(&v);
        assert!(found.iter().any(|m| m.contains(words)), "{name}: {v}");
    }
    let nine: Vec<PathBuf> = (0..9)
        .map(|n| image(&env, &format!("n{n}.png"), &png(&n.to_string())))
        .collect();
    let refs: Vec<&Path> = nine.iter().map(PathBuf::as_path).collect();
    let (code, v, _) = task_json(&env, "check", "RF-1", &refs);
    assert_eq!(code, 1);
    assert!(
        attachment_problems(&v)
            .iter()
            .any(|m| m.contains("9 attachments — a task takes at most 8")),
        "{v}"
    );
    // eight are fine
    let (code, v, err) = task_json(&env, "check", "RF-1", &refs[..8]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["attachments"].as_array().unwrap().len(), 8);
}

/// Edge case 5: a symbolic link as `--attach` is refused (a junction or another reparse point is
/// refused by the same check of the file attributes on Windows).
#[cfg(unix)]
#[test]
fn m19_ec05_symlink_attachment_refused() {
    let env = setup("codex-openai");
    let real = image(&env, "real.png", &png("r"));
    let link = env.root.join("link.png");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let (code, v, err) = task_json(&env, "check", "SL-1", &[&link]);
    assert_eq!(code, 1, "{err}");
    assert!(
        attachment_problems(&v)
            .iter()
            .any(|m| m.contains("symbolic link, junction or other reparse point")),
        "{v}"
    );
}

/// Edge case 1: the same image twice is two attachments and one warning.
#[test]
fn m19_ec01_the_same_image_twice_is_two_attachments_and_one_warning() {
    let env = setup("codex-openai");
    let a = image(&env, "same.png", &png("same"));
    let (code, v, err) = task_json(&env, "check", "DU-1", &[&a, &a]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["attachments"].as_array().unwrap().len(), 2);
    let w: Vec<&Value> = v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w.as_str().unwrap().contains("same image"))
        .collect();
    assert_eq!(w.len(), 1, "{v}");
}

/// Edge case 2: a `.png` name over JPEG bytes is a JPEG: `att-1.jpg`.
#[test]
fn m19_ec02_the_extension_comes_from_the_bytes() {
    let env = setup("codex-openai");
    let a = image(&env, "lies.png", &jpeg("j"));
    let (code, v, err) = task_json(&env, "check", "EX-2", &[&a]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["attachments"][0]["file"], "att-1.jpg");
    assert_eq!(v["attachments"][0]["media_type"], "image/jpeg");
}

/// Edge case 4 (AC-8): a run-store path with a comma is refused at check with class `attachment`.
#[test]
fn m19_ec04_a_comma_in_the_run_store_path_is_refused() {
    let env = setup("codex-openai");
    let a = image(&env, "c.png", &png("c"));
    let data = env.root.join("da,ta");
    let d = data.display().to_string();
    let (code, v, err) = task_json_env(
        &env,
        "check",
        "CM-1",
        &[&a],
        &[("TORYO_DATA_DIR", d.as_str())],
    );
    assert_eq!(code, 1, "{err}");
    assert!(
        attachment_problems(&v)
            .iter()
            .any(|m| m.contains("contains a comma")),
        "{v}"
    );
    // without attachments the comma does not matter
    let (code, _, err) = task_json_env(
        &env,
        "check",
        "CM-1",
        &[],
        &[("TORYO_DATA_DIR", d.as_str())],
    );
    assert_eq!(code, 0, "{err}");
}

// ── B2: copy, manifest and freeze (AC-6) ────────────────────────────────────────────────────

/// Every file under `dir` (recursively) whose bytes contain `needle`.
fn files_containing(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if std::fs::read(&p)
                .map(|b| b.windows(needle.len()).any(|w| w == needle.as_bytes()))
                .unwrap_or(false)
            {
                out.push(p);
            }
        }
    }
    out
}

/// AC-6: the attachments are copied to `<run store>/attachments/att-<n>.<ext>` in command-line
/// order, listed in a registered `attachments.json`, shown by `task show --json` and `task create
/// --json`; no original file name is stored in the database, the run store or an event.
#[test]
fn m19_ac06_attachments_are_copied_listed_registered_and_nameless() {
    let env = setup("codex-openai");
    let a = image(&env, "Original-Name-Q7.png", &png("first"));
    let b = image(&env, "Second-Name-Q8.png", &jpeg("second"));
    let (code, v, err) = task_json(&env, "create", "CP-1", &[&a, &b]);
    assert_eq!(code, 0, "{err}");
    let t = task(&env, "CP-1");
    let dir = t.run_store.join("attachments");
    assert_eq!(std::fs::read(dir.join("att-1.png")).unwrap(), png("first"));
    assert_eq!(
        std::fs::read(dir.join("att-2.jpg")).unwrap(),
        jpeg("second")
    );
    let want = json!([
        {"index": 1, "file": "att-1.png", "media_type": "image/png", "bytes": 13,
         "sha256": toryo::engine::task::sha256_hex(&png("first"))},
        {"index": 2, "file": "att-2.jpg", "media_type": "image/jpeg", "bytes": 10,
         "sha256": toryo::engine::task::sha256_hex(&jpeg("second"))},
    ]);
    assert_eq!(v["attachments"], want);
    // registered: the head of `attachments` hashes right
    let st = db(&env);
    let (_, bytes) = toryo::engine::artifacts::read_head(&st, &t, "attachments")
        .unwrap()
        .expect("registered attachments.json");
    let m: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(m["attachments"], want);
    let (code, out, err) = run_out(&env, &["task", "show", "CP-1", "--json"]);
    assert_eq!(code, 0, "{err}");
    let shown: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(shown["attachments"], want);
    // run the task once, so that events exist too
    let s = script(&env, "p.json", json!({"planner": [turn(vec![plan()])]}));
    let (code, err) = toryo(&env, &["run", "CP-1", "--fake-agents", &s], &[]);
    assert_eq!(code, 0, "{err}");
    for name in ["Original-Name-Q7", "Second-Name-Q8"] {
        let found = files_containing(&env.data, name);
        assert!(found.is_empty(), "`{name}` stored in {found:?}");
    }
}

/// Edge case 6: a failure while copying the third attachment removes everything (X28), and the
/// same command then works.
#[test]
fn m19_ec06_a_failure_copying_the_third_attachment_leaves_nothing() {
    let env = setup("codex-openai");
    let imgs: Vec<PathBuf> = (1..=3)
        .map(|n| image(&env, &format!("i{n}.png"), &png(&n.to_string())))
        .collect();
    let refs: Vec<&Path> = imgs.iter().map(PathBuf::as_path).collect();
    let (code, v, err) = task_json_env(
        &env,
        "create",
        "FA-1",
        &refs,
        &[("TORYO_TEST_FAIL_AT", "create:attachment:3")],
    );
    assert_eq!(code, 1, "{err}");
    assert_eq!(v["ok"], false);
    assert!(!env.data.join("runs").join("FA-1").exists(), "{err}");
    assert!(!wt(&env, "FA-1").exists());
    let i = "FA-1".to_string();
    assert!(!db(&env)
        .call(move |tx| Ok(toryo::engine::store::get_task(tx, &i).is_ok()))
        .unwrap());
    let (code, v, err) = task_json(&env, "create", "FA-1", &refs);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["attachments"].as_array().unwrap().len(), 3);
}

/// Edge case 22: bytes that change between `check` and `create` — `create` hashes what it copied.
#[test]
fn m19_ec22_create_hashes_what_it_copied_not_what_check_saw() {
    let env = setup("codex-openai");
    let a = image(&env, "moving.png", &png("before"));
    let (code, v, err) = task_json(&env, "check", "MV-1", &[&a]);
    assert_eq!(code, 0, "{err}");
    let seen = v["attachments"][0]["sha256"].clone();
    std::fs::write(&a, jpeg("after")).unwrap();
    let (code, v, err) = task_json(&env, "create", "MV-1", &[&a]);
    assert_eq!(code, 0, "{err}");
    assert_ne!(v["attachments"][0]["sha256"], seen);
    assert_eq!(
        v["attachments"][0]["sha256"],
        toryo::engine::task::sha256_hex(&jpeg("after"))
    );
    assert_eq!(v["attachments"][0]["file"], "att-1.jpg");
    let t = task(&env, "MV-1");
    assert_eq!(
        std::fs::read(t.run_store.join("attachments").join("att-1.jpg")).unwrap(),
        jpeg("after")
    );
}

/// Edge case 3 (the copy): a path with spaces, Japanese characters and `%` is copied correctly.
#[test]
fn m19_ec03_a_path_with_spaces_japanese_and_percent_is_copied() {
    let env = setup("codex-openai");
    let a = image(&env, "スクショ 100% done/画面 1.png", &png("jp"));
    let (code, v, err) = task_json(&env, "create", "JP-1", &[&a]);
    assert_eq!(code, 0, "{err}");
    assert_eq!(v["attachments"][0]["file"], "att-1.png");
    let t = task(&env, "JP-1");
    assert_eq!(
        std::fs::read(t.run_store.join("attachments").join("att-1.png")).unwrap(),
        png("jp")
    );
}

/// Edge case 21 (attachments): a task created without `--attach` shows `attachments: []`.
#[test]
fn m19_ec21_a_task_without_attachments_shows_an_empty_list() {
    let env = setup("codex-openai");
    create(&env, "NO-1");
    let (code, out, err) = run_out(&env, &["task", "show", "NO-1", "--json"]);
    assert_eq!(code, 0, "{err}");
    let v: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(v["attachments"], json!([]));
    assert!(!task(&env, "NO-1").run_store.join("attachments").exists());
}

// ── B3: the turn's attachments, recorded by the fake adapter ────────────────────────────────

/// B3: a fake agent records the turn's attachments and the delivery the real launch of its kind
/// would add: `--image=<path>` per attachment for a fresh Codex exec, none on resume (edge case 7),
/// `--add-dir <folder>` for Claude; a path the delivery cannot take fails the turn closed.
#[tokio::test]
async fn m19_b3_the_fake_adapter_records_attachments_and_their_delivery() {
    use toryo::agents::adapter::AgentAdapter;
    use toryo::agents::fake::{FakeAgentAdapter, FakeScript};
    use toryo::config::ProfileKind;
    use toryo::domain::{OpenSession, Role, TurnInput};
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("runs").join("T-1").join("attachments");
    let att = vec![dir.join("att-1.png"), dir.join("att-2.jpg")];
    let script: FakeScript = serde_json::from_value(json!({"turns": {}})).unwrap();
    let fake = FakeAgentAdapter::new(script);
    let open = |resume: Option<&str>| OpenSession {
        profile: "p".into(),
        role: Role::Planner,
        cwd: tmp.path().to_path_buf(),
        run_store: None,
        capture_dir: tmp.path().join("cap"),
        schema: None,
        context_file: None,
        model: None,
        resume: resume.map(str::to_string),
    };
    let input = |a: &[PathBuf]| TurnInput {
        prompt: "p".into(),
        label: "plan-1".into(),
        attachments: a.to_vec(),
        ..Default::default()
    };
    let codex = fake.for_profile("cx", ProfileKind::Codex);
    let mut s = codex.open(open(None)).await.unwrap();
    s.start_turn(input(&att)).await.unwrap();
    let mut s = codex.open(open(Some("th-1"))).await.unwrap();
    s.start_turn(input(&att)).await.unwrap();
    let claude = fake.for_profile("cl", ProfileKind::Claude);
    let mut s = claude.open(open(None)).await.unwrap();
    s.start_turn(input(&att)).await.unwrap();
    let mut s = codex.open(open(None)).await.unwrap();
    s.start_turn(input(&[PathBuf::from("relative.png")]))
        .await
        .unwrap();
    let calls = fake.calls();
    assert_eq!(calls[0].attachments, att);
    assert_eq!(
        calls[0].delivery,
        vec![
            format!("--image={}", att[0].display()),
            format!("--image={}", att[1].display())
        ]
    );
    assert!(calls[1].delivery.is_empty(), "{:?}", calls[1].delivery);
    assert_eq!(
        calls[2].delivery,
        vec!["--add-dir".to_string(), dir.display().to_string()]
    );
    assert!(
        calls[3].delivery[0].starts_with("error: "),
        "{:?}",
        calls[3]
    );
}
