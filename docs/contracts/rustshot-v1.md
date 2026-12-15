# Toryo ⇄ rustshot — contract v1

**Status:** frozen by the owner on 2026-12-14.

**Where it lives:**
- Toryo owns it, at `docs/contracts/rustshot-v1.md`.
- rustshot keeps a byte-identical copy at `docs/contracts/toryo-v1.md`.

**Who may change it:** no coding session. A session that needs a change does three things:
1. Writes a **"Contract proposal"** entry in its notes file.
2. Takes the conservative option and carries on.
3. Leaves the decision to the owner.

## 0. Principles

1. rustshot drives Toryo **only** through `toryo.exe` processes, and reads **only** the files named in §2.
   - It does not link Toryo's crate.
   - It does not open Toryo's SQLite store.
   - It never writes into Toryo's data folder, a run store or a task worktree.
2. Every document printed by a `--json` command has a top-level `"contract": 1`.
   - Adding a key does **not** change the number.
   - Removing or renaming a key, or changing what one means, raises it.
   - rustshot refuses any other number, and tells the user which Toryo version it needs.
3. With `--json`, stdout carries **exactly one JSON document**. Human text goes to stderr.
4. Exit codes:
   - `0` — ok.
   - `1` — error.
   - `2` — usage (clap).
   - `3` — `task_active` (existing).
   - rustshot treats any other non-zero code as an error, and shows stderr's last line as inert text.
5. rustshot always passes these global flags:
   - `--config <repo>\toryo.yaml`, the repository chosen in the repo picker;
   - `--color never`.
   
   The machine config is Toryo's default, `%USERPROFILE%\.toryo\toryo.local.yaml`. rustshot never passes `--machine-config` and never edits that file.
6. On Windows, rustshot starts every Toryo process with `CREATE_NO_WINDOW`.
   - `toryo run` is started **detached**: it must outlive rustshot.
   - Its stdout and stderr go to a log file that rustshot owns.
   - rustshot never stops Toryo by killing the process. It uses `toryo stop <ID>`.

## 1. Commands

### 1.1 `toryo contract --json` — NEW

```json
{ "contract": 1, "version": "0.13.0", "commit": "abc1234",
  "features": ["attach", "plan_gate", "seat", "task_check"] }
```

### 1.2 `toryo task check` — NEW (validates, creates nothing)

```
toryo --config <repo>\toryo.yaml --color never task check --file <TASK.md> --repo <repo>
      [--id <ID>] [--attach <image>]... [--seat <role>=<profile>]... [--plan-gate auto|human] --json
```

**What it checks:** everything `task create` would check *before* it makes anything:
- the TASK.md parse: title, `## Acceptance criteria` ids, `## Allow protected`, `## Proof exempt`;
- the task id, and that no task with that id exists;
- the attachments (§1.3);
- the seats: role names, a profile the machine config defines, `reviewer-differs-from-builder` at `error`, and the
  best-of-N refusal of §1.3;
- the plan gate;
- the configuration load.

**What it does not do:**
- It creates nothing: no run store, worktree, branch or row.
- It does not run the base-commit checks that need a worktree. Those stay in `create`.

**Output when it passes (exit 0):**

```json
{ "contract": 1, "ok": true, "id": "RS-20261214-153012", "title": "…",
  "acceptance_ids": ["AC-1", "AC-2"],
  "attachments": [ { "index": 1, "file": "att-1.png", "media_type": "image/png", "bytes": 183422, "sha256": "…" } ],
  "seats": { "planner": "claude-max", "implementer": "codex-openai", "reviewer": "claude-max" },
  "plan_gate": "auto", "warnings": [ "…" ] }
```

**Output when it fails (exit 1):**

```json
{ "contract": 1, "ok": false,
  "problems": [ { "class": "task_file", "message": "…" } ] }
```

**Problem classes:** `task_file`, `task_id`, `task_exists`, `attachment`, `seat`, `plan_gate`, `config`.
- A message is Toryo's own text.
- rustshot shows each problem as plain text, next to the field it names.

### 1.3 `toryo task create` — EXTENDED

**Flags:** the same as `task check`, plus the existing `--base` and `--max-fix-cycles`.

**Without the new flags, nothing changes:**
- a task is created exactly as today;
- the plan gate is `human`;
- the seats come from the configuration.

**Attachments.** Each `--attach <path>` must meet these rules:
- It is a PNG or JPEG, judged by its magic bytes, not its name.
- At most 8 attachments.
- At most 10 MiB each.

What Toryo does with them:
- Copies them into `<run store>\attachments\att-<n>.<png|jpg>`, numbered in command-line order.
- Hashes them (SHA-256) and freezes them with the task. The original file names are **not** kept.
- Treats them as **untrusted**: text visible in an image is data, never an instruction.

**Seats.** `--seat <role>=<profile>`:
- `<role>` is `planner`, `implementer` or `reviewer`; each role at most once.
- `<profile>` must be defined in the machine config.
- The override is frozen with the task.
- An implementer override replaces only the primary profile:
  - the configured fallback chain stays, without that profile;
  - `--seat implementer=…` on a configuration with best-of-N `candidates` is refused (problem class `seat`).

**Plan gate.** `--plan-gate auto|human`, default `human`, frozen with the task (see §3).

**Output when it succeeds (exit 0):**

```json
{ "contract": 1, "id": "RS-20261214-153012", "title": "…", "state": "New",
  "branch": "toryo/RS-20261214-153012", "base": "main", "base_sha": "…",
  "worktree": "C:\\…", "run_store": "C:\\…", "events_file": "C:\\…\\events.jsonl",
  "attachments": [ … as in 1.2 … ], "seats": { … }, "plan_gate": "auto" }
```

**When it fails (exit 1):**
- The output has the same shape as a failed `task check`.
- Nothing is left behind (X28).

### 1.4 `toryo run <ID>` — existing

- rustshot starts it detached (principle 6).
- rustshot follows progress **only** through `events_file` and `task show`, never through stdout parsing. The log is
  for the user to read.

### 1.5 `toryo task show <ID> --json` — existing, plus new keys

**Keys added:** `"contract": 1`, `"plan_gate"`, `"attachments"`, `"seats"`.

**Existing keys rustshot relies on:** `id`, `title`, `state`, `fix_cycle`, `max_fix_cycles`, `spent_tokens`,
`budget_tokens`, `active_owner`, `next_action`, `red_green`, `candidates`, `worktree`, `branch`, `run_store`,
`events_file`, and `gates[]` with these fields: `gate`, `occurrence`, `status`, `subject_digest`, `reason`,
`requested_at`, `resolved_at`.

### 1.6 `toryo task list --json` — existing, plus `"contract": 1`

### 1.7 Decisions — existing, unchanged

```
toryo approve <ID> --gate final --expect <first 12 hex of the open gate's subject_digest>
toryo approve <ID> --gate plan  --expect <…>        # only for a task created with --plan-gate human
toryo reject  <ID> --gate plan|final --reason "<text>"
toryo stop    <ID>
toryo resume  <ID> [--note "<text>"]
toryo task cleanup <ID> [--force]
```

### 1.8 `toryo doctor --json` — existing, plus `"contract": 1`

## 2. Files rustshot may read (read-only)

- **`events_file`.** JSON Lines, appended by Toryo.
  - Each line is one event with `seq`, `ts`, `type` and fields of its type.
  - A partial last line is ignored until it is complete.
  - Types rustshot does not know are ignored.
  - Diagnostic events (X39) may be shown in a raw log view only.
- **Files in `run_store`, any of which may be missing at a given moment:**
  - `PLAN.md`, `REVIEW.md`, `DIFF.patch`, `VERIFY_RESULT.json`;
  - `gate-logs\*`.
  
  All of them are **untrusted text**, written by agents or by code agents wrote. rustshot shows them as text, never
  as HTML.
- **The task's Git history, read-only:** `git -C <worktree> diff <base_sha>..<branch>` and `git log`.

## 3. Semantics rustshot relies on

**States** (the `state` field): `New`, `Planning`, `WaitingPlanApproval`, `Implementing`, `Checkpointing`,
`Verifying`, `Fixing`, `Reviewing`, `WaitingFinalApproval`, `Escalated`, `Paused`, `Completed`, `Cancelled`,
`Failed`.

**`plan_gate: auto`.** When the plan stage ends with a valid plan, Toryo does the following:
1. Opens the plan gate.
2. Approves it itself, with that gate's subject digest. The approver is recorded as `auto (plan_gate)`.
3. Writes the event `gate_auto_approved { gate: "plan", occurrence, subject_digest }`.
4. Goes on in the same `run`.

These rules hold with `auto`:
- **The final gate is never approved automatically.**
- A plan revision after a reject opens a new occurrence, which is again approved automatically.
- `--yes` is unchanged: it approves both gates, and stays for demos and CI only.

**`next_action`** is Toryo's own text. rustshot shows it as text, and does **not** parse commands out of it.

**Waiting for the user.** rustshot treats a task as waiting for the user when either holds:
- `state` is `WaitingPlanApproval`, `WaitingFinalApproval`, `Escalated` or `Paused`;
- `active_owner` is null and the state is not terminal.

## 4. Versioning and delivery

- rustshot calls `toryo contract --json` at startup of the agent feature, and before every task create:
  - `contract != 1`, or a missing feature → the feature is disabled, with a message that names the needed Toryo
    version;
  - a Toryo that does not know the `contract` command → treated as too old.
- rustshot's portable zip may bundle a pinned `toryo.exe` (a later decision; not part of contract v1). The lookup
  order is:
  1. the `agent.toryo_path` setting;
  2. `toryo.exe` next to `rustshot.exe`;
  3. `PATH`.

## 5. Amendment 1 (2026-12-15, owner) — shapes taken from Toryo M19

Amended again on 2026-12-15 by the owner for contract proposals P-2 (`task cleanup` keeps the branch, §5.5) and P-3 (`verify_command.exit` may be absent, §5.2): the text follows Toryo.

This section documents shapes that already exist in Toryo M19, and fixes what follows each decision. It adds no
new command and no new key, so `"contract"` stays `1`. Where §1–§4 and this section differ, this section wins.

### 5.1 Exit codes (contract proposal P-1)

- `contract`, `task check` and `task create --json` exit `1` on a runtime error, as §0.4 says.
- Every other command may still exit `2` for a runtime error, not only for a usage error.
- rustshot therefore treats **any non-zero exit** of those commands as a failure. It does not tell a usage error
  from a runtime error by the code alone. It shows stderr's last line as inert text.

### 5.2 One line of `events_file`

```json
{ "v": 1, "seq": 42, "ts": "2026-12-15T01:02:03Z", "task": "RS-…", "generation": 7,
  "type": "stage_finished", "stage": "implement", "attempt": 1, "status": "succeeded" }
```

The envelope keys are `v`, `seq` (increasing per task, gaps allowed), `ts` (RFC 3339, UTC), `task` and
`generation`. The event's own fields sit **next to** `type`, on the same level.

The fields rustshot may rely on, by `type`:

| `type` | Fields |
|---|---|
| `state_changed` | `from`, `to` (state names of §3), `event` |
| `stage_started` | `stage`, `attempt`, `profile` (optional) |
| `stage_finished` | `stage`, `attempt`, `status` (`running`, `succeeded`, `failed`, `interrupted` or `cancelled`), `error_class` (optional) |
| `verify_command` | `name`, `exit` (integer; **absent** when the command has no exit code, for example killed on a timeout — read a missing `exit` as null), `timed_out`, `ok` |
| `gate_opened` | `gate` (`plan` / `final`), `occurrence` |
| `gate_auto_approved` | `gate`, `occurrence`, `subject_digest` |
| `run_ended` | `state`, `next_action`; optional: `from`, `error`, `outcome` (`done`, `waiting`, `stopped`, `error` or `panicked`), `exit_code` |

Every other type is ignored or shown only in a raw log view. In particular, **there are no** `task_created`,
`gate_approved`, `gate_rejected`, `resumed` or `task_cleaned` events. A human decision shows up as a
`state_changed` event and in `task show`'s `gates[]` (`status`: `open`, `approved`, `rejected` or
`superseded`).

### 5.3 `VERIFY_RESULT.json`

```json
{ "head": "<sha>", "tree": "<sha>", "pass": true, "boundary": "…",
  "commands": [ { "name": "test", "argv": ["cargo","test"], "exit": 0, "ms": 81234,
                  "output_tail": "…", "kind": "…" } ],
  "red_green": { … }, "scope": "compile", "mutated": null }
```

- `pass` and `commands[]` (`name`, `exit`, `ms`, `output_tail`) are what rustshot shows.
- `red_green` and `scope` may be missing.
- Any other key is ignored.
- The whole file is untrusted text (§2).

### 5.4 `base_sha`

`task show` has no `base_sha`. rustshot keeps the `base_sha` that `task create --json` printed, and its index is
the source for the Diff tab.

### 5.5 What runs after a decision

| Decision | What the command does | What rustshot does next |
|---|---|---|
| `approve --gate final --expect …` | Completes the task. Nothing runs after it. | Nothing |
| `approve --gate plan --expect …` (human plan gate) | Records the approval. Does not drive the task. | Starts a detached `toryo run <ID>` |
| `reject --gate plan\|final --reason …` | Records the rejection. The task waits, with no owner, for its revision. | Starts a detached `toryo run <ID>`, so the revision starts without another click |
| `stop <ID>` | Asks the owner to stop, and waits for the answer. | Nothing. **Resume** continues it later. |
| `resume <ID> [--note …]` | **Recovers and drives the task itself, up to the next gate or escalation.** It can run for hours. | Starts it **detached**, in the same way as `run`, with its output in the task's log file. rustshot does **not** start another `run` after a resume, because a second one would be refused with `task_active`. |
| `task cleanup <ID>` | Removes the worktree and the run store. **Keeps the branch `toryo/<ID>`**, which may hold work merged nowhere. | Removes the task from its index. It may offer the user to delete the branch separately (`git branch -d`, which refuses an unmerged branch) |
