//! M19 Part B — screenshot attachments (`docs/tasks/M19/TASK.md`, D-1, D-2; AC-5 … AC-11):
//! `task create --attach`, the frozen copies and their manifest, delivery to every agent turn by
//! profile kind, the post-turn re-hash and the untrusted note. Through the `toryo` binary with fake
//! agents only.
#![cfg(feature = "m0-kit")]

mod common;

use std::path::{Path, PathBuf};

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
