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
