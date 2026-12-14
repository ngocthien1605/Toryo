//! M19 (contract v1, `docs/contracts/rustshot-v1.md`): the machine interface rustshot drives.
//! Every document a `--json` command prints carries a top-level `"contract": 1` ([`stamp`]);
//! `toryo contract --json` names the version and the features ([`document`]); a failed `task
//! check` / `task create --json` prints the problems document ([`problems_document`]).

use serde::Serialize;
use serde_json::{json, Value};

/// The contract number. Adding a key does not change it; removing or renaming one, or changing
/// what one means, raises it (contract §0.2).
pub const CONTRACT: u32 = 1;

/// The features of contract v1 this Toryo implements (contract §1.1), in this order.
pub const FEATURES: [&str; 4] = ["attach", "plan_gate", "seat", "task_check"];

/// The exit code of a failed contract command (`contract`, `task check`, `task create --json`):
/// contract §0.4 — `1` error, `2` is clap's usage error only.
pub const EXIT_ERROR: i32 = 1;

/// `toryo contract --json` (contract §1.1).
pub fn document() -> Value {
    json!({
        "contract": CONTRACT,
        "version": env!("CARGO_PKG_VERSION"),
        "commit": env!("TORYO_COMMIT"),
        "features": FEATURES,
    })
}

/// Add `"contract": 1` to a JSON document (an object; anything else is left as it is). No
/// existing key is removed or changed (AC-2).
pub fn stamp(mut v: Value) -> Value {
    if let Some(o) = v.as_object_mut() {
        o.insert("contract".into(), json!(CONTRACT));
    }
    v
}

/// The problem classes of contract §1.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ProblemClass {
    TaskFile,
    TaskId,
    TaskExists,
    Attachment,
    Seat,
    PlanGate,
    Config,
}

impl ProblemClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::TaskFile => "task_file",
            Self::TaskId => "task_id",
            Self::TaskExists => "task_exists",
            Self::Attachment => "attachment",
            Self::Seat => "seat",
            Self::PlanGate => "plan_gate",
            Self::Config => "config",
        }
    }
}

/// One problem: its class and Toryo's own message (contract §1.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Problem {
    pub class: ProblemClass,
    pub message: String,
}

impl Problem {
    pub fn new(class: ProblemClass, message: impl Into<String>) -> Self {
        Self {
            class,
            message: message.into(),
        }
    }
}

impl std::fmt::Display for Problem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.class.as_str(), self.message)
    }
}

/// `{"contract":1,"ok":false,"problems":[…]}` (contract §1.2, §1.3).
pub fn problems_document(problems: &[Problem]) -> Value {
    json!({ "contract": CONTRACT, "ok": false, "problems": problems })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_contract_document_has_its_four_keys() {
        let d = document();
        assert_eq!(d["contract"], 1);
        assert_eq!(
            d["features"],
            json!(["attach", "plan_gate", "seat", "task_check"])
        );
        assert!(d["version"].is_string() && d["commit"].is_string());
    }

    #[test]
    fn stamp_adds_the_number_and_keeps_every_key() {
        let v = stamp(json!({"tasks": [], "x": 1}));
        assert_eq!(v, json!({"tasks": [], "x": 1, "contract": 1}));
        assert_eq!(stamp(json!([1])), json!([1]));
    }

    #[test]
    fn problems_serialise_with_their_class_names() {
        let d = problems_document(&[Problem::new(ProblemClass::TaskExists, "m")]);
        assert_eq!(
            d,
            json!({"contract": 1, "ok": false, "problems": [{"class": "task_exists", "message": "m"}]})
        );
    }
}
