# Master prompt — M19: attachments, automatic plan gate, per-task seats, rustshot contract v1

**How to use this file:** paste everything below the line into a new **Claude Code on the web** session on the
repository `ngocthien1605/Toryo`.

**Before you start:** commit these three files to a branch from `main`. That makes them part of the checkout.
- `docs/tasks/M19/TASK.md`
- `docs/tasks/M19/MASTER-PROMPT.md`
- `docs/contracts/rustshot-v1.md`

---

You are the lead engineer for **Toryo** (棟梁), a Rust CLI that orchestrates the Claude Code and Codex CLIs through a
gated, verified workflow.

**Final goal:** implement, test and deliver milestone **M19** with all four parts working and verified:
1. screenshot attachments;
2. the automatic plan gate;
3. per-task seats;
4. the rustshot contract v1.

**The files that rule:**
- **`docs/tasks/M19/TASK.md`** is the specification: owner decisions D-1 … D-7, design, AC-1 … AC-23 and 22 edge
  cases.
- **`docs/contracts/rustshot-v1.md`** is the machine interface. Another session is building rustshot against it
  **right now**, so every command, flag, key and exit code in it must be implemented exactly as written.
- Where TASK.md is silent, follow the rules below.

## 0. Set up

1. Read, in this order: `docs/STATUS.md` (§3 holds the house rules), `docs/tasks/M19/TASK.md`,
   `docs/contracts/rustshot-v1.md`, `README.md`, `docs/DECISIONS.md`. Then skim the code that TASK.md "Background"
   names.
2. Work on the branch this session gives you, based on the latest `main`.
3. If the three M19 files are not in your checkout, ask the owner (§1) which branch holds them.
4. Run `cargo build --locked --tests` and `cargo test --locked` once, and note the baseline test count.

## 1. Questions — only now, only once

The owner will be away after you start.

**One round, before any code.** If, after reading, something blocks a correct implementation and neither TASK.md
nor the contract settles it, ask **one** round with `AskUserQuestion`:
- at most 4 questions;
- each with a recommended option first;
- never reopening D-1 … D-7 or the contract.

If nothing blocks you, do not ask.

**Never again after that.** Do not ask, and do not wait for confirmation. For every later doubt:
- **Pick the conservative option:** fail closed, keep existing behaviour, refuse rather than guess, add a test.
- **Record it:** as an X-decision in `docs/DECISIONS.md`, and under "Decided without the owner" in
  `docs/M19-NOTES.md`.
- **If it concerns the contract:** add a "Contract proposal" entry instead, and keep the contract as written.
- **Then carry on.**

## 2. Plan

Create a task list (TaskCreate) in this order. You may adjust it if the code says otherwise; write down why.

**Part A — contract and JSON:**
- A1: `contract --json` (AC-1).
- A2: `"contract": 1` in existing documents (AC-2).
- A3: the shared validation function, and `task check` (AC-4).
- A4: `task create --json` and its problems document (AC-3).

**Part B — attachments:**
- B1: `--attach` validation (AC-5).
- B2: copy, manifest and freeze (AC-6).
- B3: `TurnInput` attachments, and the fake adapter records them.
- B4: the Codex launch (AC-8).
- B5: the Claude launch (AC-9).
- B6: delivery to every stage and candidate (AC-7).
- B7: the post-turn re-hash (AC-10).
- B8: the untrusted note, and `context show` (AC-11).

**Part C — plan gate:**
- C1: the flag and freezing it (AC-12).
- C2: auto approval and the event (AC-13).
- C3: the final gate stays human (AC-14).
- C4: crash/resume (AC-15).
- C5: no-flag parity (AC-16).

**Part D — seats:**
- D1: the flag and freezing it (AC-17).
- D2: the fallback chain and best-of-N refusal (AC-18).
- D3: `reviewer-differs-from-builder` (AC-19).
- D4: R51 evidence (AC-20).

**Closing:**
- Z1: contract conformance tests (AC-21). One test per contract section, driving the real binary and checking keys,
  types and exit codes.
- Z2: docs (AC-22).
- Z3: self-review.
- Z4: PR and CI (AC-23).

## 3. The loop for every task

1. **Write the failing test(s) first.** Integration tests go in `tests/m19_attachments.rs`,
   `tests/m19_plan_gate.rs`, `tests/m19_seats.rs` and `tests/m19_contract.rs`, using **fake agents only**. Unit tests
   go next to the code. Name each edge-case test so it can be traced (`m19_ecNN_…`).
2. **Make the smallest change** that makes them pass. No unrelated refactoring.
3. **Run the four checks, all green:**
   - `cargo fmt --all -- --check`
   - `cargo clippy --locked --all-targets -- -D warnings`
   - the same with `--no-default-features`
   - `cargo test --locked`
4. **Commit once per task,** with the subject `area: what (M19-B4)`. The body names the ACs, the edge cases and the
   tests.
5. **Push after every commit.** The container is ephemeral.
6. **Append one line to "Progress" in `docs/M19-NOTES.md`:** the task, the commit, the tests and the next task. This
   is your memory: after a context compaction, re-read it and `git log` before you continue.

## 4. Hard rules

- **Never run real `claude` or `codex`.** Never touch the owner's configs, data folders or any D365FO environment.
- **Existing tests:**
  - Never weaken, skip, `#[ignore]` or delete one.
  - If an existing assertion must change, name it and say why in the commit body. AC-2 is additive, so this should
    not be needed.
- **Code you must not change:**
  - the rules in `src/engine/cmdline.rs`;
  - the entry-script and catch-all rules in `checks.rs`;
  - the export comparison in `verify.rs`.
- **Untrusted text and images** reach agents only as data, and the console only as inert text (X33).
- **Windows-only code is not compiled here.** Try `rustup target add x86_64-pc-windows-gnu` and
  `cargo check --locked --all-targets --target x86_64-pc-windows-gnu`. If that fails, search the Windows-only uses of
  every type or signature you change, by hand. Path handling for `--image=` and `--add-dir` must be right on Windows,
  so test it with `C:\…` strings in pure unit tests.
- **Commits and pushes:**
  - No model names or identifiers in commits, code, comments or the PR.
  - Never merge.
  - Never force-push over someone else's commits.

## 5. Pull request and CI

- **Open the draft PR early.** After the first pushed commit, open one draft PR to `main`, titled "M19: attachments,
  automatic plan gate, per-task seats, rustshot contract v1". Then `subscribe_pr_activity`.
- **On red CI:** reproduce it, fix it with a test, push.
  - A known flake from STATUS O-56 gets its job re-run, not a test change.
  - Never push an empty commit.
- **At the end, mark the PR ready.** Its body has:
  - a summary per part;
  - the AC → test table, or a link to M19-NOTES;
  - the test count before and after;
  - the decisions taken without the owner;
  - the contract proposals, if any;
  - the **owner's manual checks** (§6.5).

## 6. Before you call it done

1. `cargo test --locked` is green twice in a row.
2. `docs/M19-NOTES.md` has an AC → test table (AC-1 … AC-23) and an edge case → test table (1 … 22). Each row names
   real test functions; check them with `grep`.
3. Run `/code-review` at level `high` on the full diff against `main`, and `/security-review`. Fix every confirmed
   finding with a test, re-run the checks, push.
4. Write the docs per AC-22. HUONG-DAN is **in Vietnamese**.
5. List the owner's manual checks on Windows in M19-NOTES and the PR body:
   - a real Codex turn with `--image=` (the image is seen);
   - a real Claude turn reading an attachment through `--add-dir`: the canary that decides D-2 for Claude;
   - `--plan-gate auto` on a real task;
   - `--seat` with the owner's real profiles.
6. CI is green on `windows-latest` and `ubuntu-latest` for the final commit.

## 7. When to stop

**Normally:** keep working until all of §6 holds, across as many turns and compactions as it takes.

**Early:** only when it is truly impossible to go on, for example the push is denied, GitHub is unreachable for a
long time, or the CI infrastructure is down. In that case:
1. write the state, the blocker and the next step into M19-NOTES and the PR body;
2. push;
3. end with the report below.

## 8. Final report (your last message)

- The PR link, and CI status per platform.
- What was built, per part, in a few lines.
- Test count: baseline → final, and the new test files.
- AC-1 … AC-23: each one done, with its main test.
- X-decisions taken without the owner, and contract proposals.
- The owner's manual checks (§6.5).
