# M19 — notes (attachments, automatic plan gate, per-task seats, rustshot contract v1)

The specification is `docs/tasks/M19/TASK.md`; the machine interface is `docs/contracts/rustshot-v1.md`
(frozen; never edited here). Decisions are in `docs/DECISIONS.md` (X64 onward). This file is the session's
memory: the progress log, the decisions taken without the owner, the contract proposals, the AC → test and
edge case → test tables, and the owner's manual checks.

**Baseline** (branch `claude/dreamy-johnson-8sdrvp` from `main` @ `e3e574b`, Linux container):
`cargo test --locked` — **974 passed, 0 failed, 8 ignored**.

## The owner's answers (one round, before any code, 2026-12-14)

1. `toryo doctor --json` printed a top-level array, which cannot hold `"contract": 1`: it becomes an object
   `{"contract": 1, "checks": [ … ]}` (the array of before, unchanged, under `checks`). The one existing
   assertion that read the array (`tests/m11_trust.rs`) reads `checks`.
2. Exit code 1 for an error only for the new JSON commands (`contract`, `task check`, `task create --json`);
   every other command keeps exit 2 for a runtime error (see Contract proposals, P-1).

## Progress

| Task | Commit | Tests | Next |
|---|---|---|---|
| A1 `contract --json`, version 0.13.0 | `c3aa126` | `m19_contract::m19_ac01_*`, `m19_ec20_*`, `contract::tests` (3) | A2 |
| A2 `"contract": 1` in status, task list, task show, doctor (object), dashboard, usage, config show | `2a8f33d` | `m19_contract::m19_ac02_every_json_document_carries_contract_1`; changed: `m10_views::status_and_show_print_one_json_document` (empty document), `m11_trust::the_machine_verify_root_wins_and_doctor_shows_its_origin` (`checks`) | A3 |
| A3 shared validation `engine::task_check::check`, `task check` | `3565676` | `m19_contract::m19_ac04_task_check_passes_and_creates_nothing`, `m19_ec16_task_check_refusals_have_their_class`, `m19_ac04_a_broken_configuration_is_class_config` | A4 |
| A4 `task create --json`, problems document | `925ca9e` | `m19_contract::m19_ac03_task_create_json_prints_the_created_task`, `m19_ac03_a_failed_create_json_prints_problems_and_leaves_nothing`, `m19_ac04_check_and_create_refuse_with_the_same_class` | B1 |
| B1 `--attach` validation (`engine::attachments::check`) | `6e78f98` | `m19_attachments::m19_ac05_*` (2), `m19_ec01_*`, `m19_ec02_*`, `m19_ec04_*`, `m19_ec05_*`; `attachments::tests` (2) | B2 |
| B2 copy, manifest `attachments.json` (registered), `task show --json` | `4bc503d` | `m19_attachments::m19_ac06_*`, `m19_ec03_*` (copy), `m19_ec06_*`, `m19_ec21_*` (attachments), `m19_ec22_*` | B3 |
| B3 `TurnInput.attachments`, `agents::attach` delivery, the fake records it | `b55469b` | `m19_attachments::m19_b3_the_fake_adapter_records_attachments_and_their_delivery`; `agents::attach::tests` (3) | B4 |
| B4 Codex launch: `--image=<path>` before `-` on a fresh exec | `b8900db` | `agents::codex::tests::m19_ec07_images_come_before_stdin_on_a_fresh_exec_and_never_on_resume`, `agents::attach::tests` | B5 |
| B5 Claude launch: `--add-dir <run store>/attachments` | `aa88e2a` | `agents::claude::tests::the_attachments_folder_is_the_only_extra_add_dir`, `agents::attach::tests::claude_gets_the_one_folder` | B6 |
| B6 every turn gets the attachments; context section (note + path lines) | `da97c42` | `m19_ec08_a_fix_cycle_in_a_fresh_codex_session_gets_the_images_again`, `m19_ec09_the_claude_fallback_gets_the_claude_delivery`, `m19_ec10_mixed_candidates_and_the_compare_turn_each_get_their_kinds_delivery`, `m19_ac07_goal_split_has_no_attach_option`, `context::tests::m19_ec13_path_lines_count_against_the_budget_and_images_do_not` (1011 passed) | B7 |
| B7 post-turn re-hash of the attachments → `artifact_tampered` naming each one | `7b8bd16` | `m19_ec11_an_agent_deletes_an_attachment`, `m19_ec12_an_agent_adds_a_file_to_the_attachments_folder`, `m19_ac10_an_agent_changes_an_attachment`, `attachments::tests::m19_tampered_names_each_attachment`, `m19_a_link_in_place_of_an_attachment_is_tampering` (1016 passed) | B8 |
| B8 `context show` lists each attachment (file, bytes, SHA-256, delivery); the note and path lines in every context | `bb0444e` | `m19_ac11_context_show_lists_the_attachments_and_their_delivery` (1017 passed) | C1 |
| CI fix: a case collision is one `task_exists` problem (Windows, R23-17); `is_link` without `needless_bool` (clippy 1.100) | `ab97916` | `m19_contract::m19_a_case_collision_is_one_task_exists_problem_without_remove_it` (1021 passed) | C1 |
| C1 `--plan-gate auto\|human` (class `plan_gate`), frozen in `Effective` (left out when `human`), shown by check, create and `task show`, kept by `--reload`; event `gate_auto_approved` defined | `30af697` | `m19_plan_gate::m19_ac12_plan_gate_auto_is_frozen_and_shown`, `m19_ac12_another_plan_gate_value_is_class_plan_gate`, `m19_ac12_reload_keeps_the_plan_gate` | C2 |
| C2–C5 auto approval through `approve_now`'s code (`approve_as`, approver `auto (plan_gate)`, `--expect` = the occurrence's digest), `gate_auto_approved`; final gate human; `resume` approves an open plan gate; `--yes` unchanged; `status` line | `81abac0` | `m19_plan_gate::m19_ac13_ac14_auto_approves_the_plan_and_waits_at_the_final_gate`, `m19_ac15_resume_approves_a_plan_gate_a_crash_left_open`, `m19_ac16_yes_and_a_task_without_the_flag_behave_as_before`, `m19_ec17_*`, `m19_ec18_*`, `m19_ec19_*`, `m19_show_and_status_after_cleanup_still_work` (1028 passed) | D1 |
| D1–D4 `--seat role=profile` (class `seat`), frozen in `Effective.seats` and applied to `repo.roles`; `seats` in check, create, show; kept by `--reload`; fallback chain without the override; refused with `candidates`; `reviewer-differs-from-builder` on the overridden seats; R51 through the task's profiles | `8f3bcd5` | `m19_seats::m19_ac17_a_seat_override_is_frozen_and_shown`, `m19_ac17_bad_seats_are_class_seat`, `m19_ac18_an_implementer_override_keeps_the_fallback_chain_without_it`, `m19_ac18_an_implementer_override_with_candidates_is_refused`, `m19_ec15_reviewer_differs_from_builder_judges_the_overridden_seats`, `m19_ec14_reload_keeps_the_seat_override`, `m19_ac20_the_r51_evidence_check_covers_an_overridden_profile` (1035 passed) | Z1 |
| Z1 contract conformance, one test per section; AC-4 parity over every class; AC-21 hash of the contract file | `7c43f21` | `m19_contract::m19_contract_s1_2_the_check_document`, `m19_contract_s1_3_the_created_task_document`, `m19_contract_s1_5_s1_7_s2_s3_a_task_through_its_gates`, `m19_contract_s0_4_task_active_exits_3`, `m19_ac21_the_contract_file_is_the_owners_copy` (1040 passed) | Z2 |
| Z2 documentation: README (commands, M19 section, contract link), HUONG-DAN §5.12 (Vietnamese), DECISIONS X64–X83, STATUS (N-26, N-27 in the open list), this file's AC → test, edge case → test and manual-check sections; edge case 7's test named `m19_ec07_*` | `ab2f5a0` | names in the tables checked by grep (1040 passed) | Z3 |
| Z3 `/code-review` (high, full diff against main) and `/security-review`: 9 review findings checked — fixed with a test: `status`/`show` survive one tampered task (XN), `--seat planner` moves only the planner (XO), reload judges the overridden seats (XP), the check text names the plan gate, `create` returns the manifest it wrote, attachments read through a no-follow handle (XQ), the automatic approval's self-compared `--expect` dropped; not reproduced: a failed automatic approval left waiting (recovery escalates first — regression test kept); security review: no findings | `8deef77` | `m19_plan_gate::m19_a_tampered_frozen_configuration_does_not_stop_status_or_show`, `m19_a_failed_automatic_approval_escalates_and_approves_nothing`, `m19_task_check_text_names_the_plan_gate`, `m19_seats::m19_a_planner_override_leaves_the_defaulted_reviewer_and_fallback`, `m19_a_reload_judges_the_overridden_seats_like_create`, `attachments::tests::m19_an_attachment_is_opened_without_following_a_link` (1046 passed) | Z4 |
| Z5 the owner's contract amendment 1 (`a6864f8`) checked against the code: §5.1 settles P-1 (nothing to change); §5.2 event envelope and fields, §5.3 `VERIFY_RESULT.json`, §5.4 no `base_sha` in `task show`, §5.5 what runs after each decision — as implemented; two differences kept and proposed: P-2 (cleanup keeps the branch), P-3 (`exit` absent, not null) | see `git log --grep M19-Z5` | `m19_contract::m19_contract_s5_amendment_1_shapes_and_decisions` (1047 passed) | — |

## Decided without the owner

- **XA (version):** `Cargo.toml` goes from 0.12.0 to **0.13.0** with M19: the contract's example names
  0.13.0, and rustshot names the Toryo version it needs from `version`. Evidence records stay valid (the
  Toryo version is information, not a key — `evidence::tests::a_record_of_an_older_toryo_stays_valid`).
- **XB (`toryo contract` without `--json`):** one human line on stdout (number, version, commit, features);
  only `--json` is the contract.
- **XC (`"contract": 1` beyond AC-2's list):** contract §0.2 says *every* `--json` document, so `dashboard
  --json`, `usage --json` and `config show --json` carry it too. `watch --json` prints the event lines of
  `events.jsonl` (JSON Lines, not one document) and is left as it is; `task config` prints the frozen
  configuration (no `--json` flag) and is left as it is.

- **XD (what `task check` leaves out):** it does not run the verify-boundary probe (`verify::probe`
  writes and removes a scratch folder under `verify_root`) — `create` still runs it; it opens the task
  database only when it exists (`task check` on a fresh machine makes no `toryo.db`). A Git repository that
  is not one, the repository's filter drivers (R37), the verify floor, environment gates, roles and
  `tool: xpp` are checked (class `config`).
- **XE (problem class of what is not named):** a refusal that is none of the contract's named classes (the
  configuration, the Git repository, the database) is class `config`.
- **XF (where the attachment paths go):** the untrusted note and the path lines live in the assembled context
  (Claude: its appended system prompt; Codex: the prompt preamble), as a never-trimmed section at the end,
  so they count against `context.budget_kb` (edge case 13) and reach every turn, correction turns included.
  The images themselves never count. Codex gets the path lines too (for reference), besides `--image`.
- **XG (the re-hash is the guard, and where it runs):** Claude's permission mode may let it write into the
  `--add-dir` folder, and Codex's sandbox may reach the run store; nothing stops the write, the re-hash
  catches it. It runs inside the protected-state check (R35), so after every agent turn (plan, implement,
  review, fix, each candidate, the compare turn), after verify, and before every stage of `run` and
  `resume`. A changed, removed, added or link-replaced file, a removed or replaced folder, or a manifest that
  no longer matches its registered SHA-256 escalates `artifact_tampered`; nothing is restored automatically.
- **XH (`--yes` on a `plan_gate: auto` task):** `--yes` keeps its own path, exactly as before (AC-16): it
  approves both gates as the user running Toryo, and no `gate_auto_approved` is written. The automatic
  approval runs only without `--yes`.
- **XI (after `task cleanup`):** cleanup removes the run store and the frozen configuration with it. `task
  show --json` then reports `plan_gate: "human"` and `attachments: []`, and `status` prints no plan-gate
  line; while the run store exists, any failure to read them stays an error (fail closed).
- **XJ (crash window):** the automatic approval runs at the top of the next loop turn after the plan gate
  opens (crash point `plan_gate:before_auto_approve`), so a crash or a stop between the two leaves an open
  gate, which `run` or `resume` approves; a human `reject` that lands first wins, and a reject after it is
  refused with today's "no open Plan gate" (edge case 19).
- **XK (an override drops the seat's `model`):** a role's `model` was chosen for its configured profile (a
  Claude model name means nothing to a Codex profile), so `--seat` replaces the profile and clears the
  model: the overridden profile runs with its own default. The implementer's `fallback` list stays as
  configured; `roles()` leaves the new primary out of it where it repeats.
- **XL (when `reviewer-differs-from-builder` runs at check):** only when `--seat` is given, so a task without
  it is checked exactly as before (AC-16); it compares the kinds of the implementer's primary profile and the
  reviewer. `error` is a `seat` problem; `warn` is a `warnings` entry of `task check --json` and a
  `WARNING:` line of `task create` (whose JSON keeps the shape of contract §1.3, with no `warnings` key); the
  run-time check of M11-C3 (the profile that actually built) is unchanged.
- **XM (reload with `candidates`):** a reload whose files now give the implementer best-of-N `candidates`
  while the task has `--seat implementer` is refused, nothing changed (the same rule as at create).
- **XN (an unreadable frozen configuration or manifest, review Z3):** `status` prints `plan gate: unknown —
  <reason>` for that task and goes on with the others; `task show --json` gives `plan_gate: null` and
  `attachments: null` (unknown) instead of failing — before M19 neither read them, and the escalated task is
  the one the owner most needs to see. The run itself still fails closed (`artifact_tampered`).
- **XO (`--seat planner=X` is the planner's only, review Z3):** a reviewer the files do not configure and an
  implementer without `fallback` both default to the planner's profile; with a planner override they keep the
  **configured** planner's profile (written into the frozen roles), so one override never moves another seat.
- **XP (reload and `reviewer-differs-from-builder`, review Z3):** `task config --reload` of a task with
  `--seat` judges the overridden seats over the new files exactly as create: `error` refuses the reload
  (nothing changed), `warn` prints a `WARNING:` line.
- **XQ (attachment read, review Z3):** an `--attach` file is read through one handle opened without following
  a link (`O_NOFOLLOW | O_NONBLOCK` on Unix, `FILE_FLAG_OPEN_REPARSE_POINT` on Windows) and that handle's
  metadata is judged again, so a file swapped for a link between the look and the read is refused.
  `task create` returns the manifest it wrote, so `task create --json` cannot report a failure for a task it
  made. The automatic approval passes no `--expect` (it compared a digest with itself); the subject check
  (R32) is its guard, and the occurrence's digest is in `gate_auto_approved`.

## Contract proposals

- **P-1 (exit codes, §0.4):** today every runtime error of Toryo exits **2** (16 existing tests rely on it);
  the contract says 1 = error, 2 = clap usage. Implemented (owner's answer 2): exit 1 for `contract`,
  `task check` and `task create --json`; every other command keeps 2 for a runtime error. rustshot should
  treat 2 from `approve`, `reject`, `stop`, `resume`, `task cleanup`, `task show`, `run` as an error and show
  stderr's last line. Proposal: either the contract says so, or a later milestone moves every runtime error
  to 1 (changing those 16 assertions). **Settled** by the owner's amendment 1 (contract §5.1, 2026-12-15):
  rustshot treats any non-zero exit of those commands as a failure; Toryo is unchanged.
- **P-2 (`task cleanup` and the branch, §5.5):** amendment 1 says cleanup "removes the worktree and the
  branch". Toryo removes the worktree and the run store and **keeps** the branch `toryo/<ID>` (README,
  HUONG-DAN §7.3: `git branch -d` once merged) — the branch may hold work merged nowhere, and deleting it
  cannot be undone. Kept as it is (conservative); `m19_contract_s5_amendment_1_shapes_and_decisions`
  asserts the branch is kept. Proposal: §5.5 says the branch is kept, and rustshot offers to delete it after
  the merge. **Owner's decision (2026-12-15): Toryo stays as it is**; the contract text is the owner's to
  change (D-5).
- **P-3 (`verify_command.exit`, §5.2):** the table says "`exit` (integer or null)". Toryo leaves the key
  out when a command has no exit code (killed on a timeout; the M10 event shape, which existing tests and
  `watch` read). A reader that maps a missing `exit` to null sees the same thing; changing the event shape
  is not needed. Proposal: §5.2 says "integer, or absent". **Owner's decision (2026-12-15): Toryo stays as it
  is**; the contract text is the owner's to change (D-5).

## AC → test

Integration tests are in `tests/m19_contract.rs`, `tests/m19_attachments.rs`, `tests/m19_plan_gate.rs` and
`tests/m19_seats.rs`; unit tests are named with their module.

| AC | Main test(s) |
|---|---|
| AC-1 | `m19_contract::m19_ac01_contract_json_prints_number_version_commit_and_features` |
| AC-2 | `m19_contract::m19_ac02_every_json_document_carries_contract_1` (and the existing JSON tests, unchanged but the two named in A2) |
| AC-3 | `m19_contract::m19_ac03_task_create_json_prints_the_created_task`, `m19_ac03_a_failed_create_json_prints_problems_and_leaves_nothing`, `m19_contract_s1_3_the_created_task_document` |
| AC-4 | `m19_contract::m19_ac04_task_check_passes_and_creates_nothing`, `m19_ac04_check_and_create_refuse_with_the_same_class` (every refusal fixture, every class), `m19_ac04_a_broken_configuration_is_class_config` |
| AC-5 | `m19_attachments::m19_ac05_png_and_jpeg_are_accepted_by_their_bytes`, `m19_ac05_every_refused_kind_is_class_attachment` |
| AC-6 | `m19_attachments::m19_ac06_attachments_are_copied_listed_registered_and_nameless` |
| AC-7 | `m19_attachments::m19_ec08_*`, `m19_ec09_*`, `m19_ec10_*` (plan, implement, fix, fallback, review, candidates, compare), `m19_ac07_goal_split_has_no_attach_option` |
| AC-8 | `agents::codex::tests::m19_ec07_images_come_before_stdin_on_a_fresh_exec_and_never_on_resume` (`C:\…` paths), `agents::attach::tests`, `m19_attachments::m19_ec04_a_comma_in_the_run_store_path_is_refused` |
| AC-9 | `agents::claude::tests::the_attachments_folder_is_the_only_extra_add_dir`, `agents::attach::tests::claude_gets_the_one_folder`, `context::tests::m19_the_attachments_section_lists_one_path_per_line` |
| AC-10 | `m19_attachments::m19_ac10_an_agent_changes_an_attachment`, `m19_ec11_*`, `m19_ec12_*`, `attachments::tests::m19_tampered_names_each_attachment` |
| AC-11 | `m19_attachments::m19_ac11_context_show_lists_the_attachments_and_their_delivery` |
| AC-12 | `m19_plan_gate::m19_ac12_plan_gate_auto_is_frozen_and_shown`, `m19_ac12_another_plan_gate_value_is_class_plan_gate`, `m19_ac12_reload_keeps_the_plan_gate` |
| AC-13 | `m19_plan_gate::m19_ac13_ac14_auto_approves_the_plan_and_waits_at_the_final_gate` |
| AC-14 | `m19_plan_gate::m19_ac13_ac14_auto_approves_the_plan_and_waits_at_the_final_gate` |
| AC-15 | `m19_plan_gate::m19_ac15_resume_approves_a_plan_gate_a_crash_left_open` |
| AC-16 | `m19_plan_gate::m19_ac16_yes_and_a_task_without_the_flag_behave_as_before` (digest equal), `m19_seats::m19_ac17_a_seat_override_is_frozen_and_shown` (no `seats` key without `--seat`) |
| AC-17 | `m19_seats::m19_ac17_a_seat_override_is_frozen_and_shown`, `m19_ac17_bad_seats_are_class_seat` |
| AC-18 | `m19_seats::m19_ac18_an_implementer_override_keeps_the_fallback_chain_without_it`, `m19_ac18_an_implementer_override_with_candidates_is_refused` |
| AC-19 | `m19_seats::m19_ec15_reviewer_differs_from_builder_judges_the_overridden_seats` (`error`, `warn`, `off`) |
| AC-20 | `m19_seats::m19_ac20_the_r51_evidence_check_covers_an_overridden_profile` |
| AC-21 | `m19_contract::m19_ac21_the_contract_file_is_the_owners_copy`, `m19_contract_s5_amendment_1_shapes_and_decisions` (§5), `m19_contract_s1_2_*`, `m19_contract_s1_3_*`, `m19_contract_s1_5_s1_7_s2_s3_a_task_through_its_gates`, `m19_contract_s0_4_task_active_exits_3` |
| AC-22 | this file, `README.md`, `docs/HUONG-DAN.md` §5.12, `docs/DECISIONS.md` X64–X86, `docs/STATUS.md` |
| AC-23 | the four checks and CI on pull request #18 (see the Progress table) |

## Edge case → test

| # | Test |
|---|---|
| 1 | `m19_attachments::m19_ec01_the_same_image_twice_is_two_attachments_and_one_warning` |
| 2 | `m19_attachments::m19_ec02_the_extension_comes_from_the_bytes` |
| 3 | `m19_attachments::m19_ec03_a_path_with_spaces_japanese_and_percent_is_copied`; argv: `agents::codex::tests::m19_ec07_images_come_before_stdin_on_a_fresh_exec_and_never_on_resume` |
| 4 | `m19_attachments::m19_ec04_a_comma_in_the_run_store_path_is_refused` |
| 5 | `m19_attachments::m19_ec05_symlink_attachment_refused` (Windows: `is_reparse_point`) |
| 6 | `m19_attachments::m19_ec06_a_failure_copying_the_third_attachment_leaves_nothing` |
| 7 | `agents::codex::tests::m19_ec07_images_come_before_stdin_on_a_fresh_exec_and_never_on_resume` |
| 8 | `m19_attachments::m19_ec08_a_fix_cycle_in_a_fresh_codex_session_gets_the_images_again` |
| 9 | `m19_attachments::m19_ec09_the_claude_fallback_gets_the_claude_delivery` |
| 10 | `m19_attachments::m19_ec10_mixed_candidates_and_the_compare_turn_each_get_their_kinds_delivery` |
| 11 | `m19_attachments::m19_ec11_an_agent_deletes_an_attachment` |
| 12 | `m19_attachments::m19_ec12_an_agent_adds_a_file_to_the_attachments_folder` |
| 13 | `context::tests::m19_ec13_path_lines_count_against_the_budget_and_images_do_not` |
| 14 | `m19_seats::m19_ec14_reload_keeps_the_seat_override` |
| 15 | `m19_seats::m19_ec15_reviewer_differs_from_builder_judges_the_overridden_seats` |
| 16 | `m19_contract::m19_ec16_task_check_refusals_have_their_class` |
| 17 | `m19_plan_gate::m19_ec17_multi_run_each_child_approves_its_own_plan_gate` |
| 18 | `m19_plan_gate::m19_ec18_an_invalid_plan_escalates_and_opens_no_gate` |
| 19 | `m19_plan_gate::m19_ec19_reject_and_the_automatic_approval_first_decision_wins` |
| 20 | `m19_contract::m19_ec20_a_usage_error_with_json_exits_2_with_nothing_on_stdout` |
| 21 | `m19_attachments::m19_ec21_a_task_without_attachments_shows_an_empty_list`; `seats` and `plan_gate` of a task without the flags: `m19_seats::m19_ac17_a_seat_override_is_frozen_and_shown` (ST-2), `m19_plan_gate::m19_ac16_yes_and_a_task_without_the_flag_behave_as_before` |
| 22 | `m19_attachments::m19_ec22_create_hashes_what_it_copied_not_what_check_saw` |

## The owner's manual checks (Windows, real CLIs — never run by the session, D-6)

1. **Codex with `--image=`:** a task with one `--attach` screenshot and a Codex implementer. In the turn's
   recorded command line (`captures`), one `--image=<absolute path>` per attachment comes before `-`; the
   agent's answer describes what is in the picture. A correction turn (`exec resume`) has none.
2. **Claude through `--add-dir` (the canary that decides D-2 for Claude):** a task with an attachment and a
   Claude seat (planner or reviewer). The agent opens the image with Read, without a permission prompt or
   refusal, and describes it. If it cannot read it under `--add-dir` in the restricted launch mode, D-2 for
   Claude needs another delivery (a contract proposal for a later milestone).
3. **`--plan-gate auto` on a real task:** `toryo task create --file TASK.md --plan-gate auto`, then
   `toryo run <ID>`: the console prints `✓ plan gate approved automatically …`, the run goes on into
   Implementing and stops at `WaitingFinalApproval`; `toryo status <ID>` shows the plan-gate line.
4. **`--seat` with the real profiles:** `toryo task check --file TASK.md --seat implementer=<profile> --json`
   then `task create` with the same flags; `task show <ID> --json` shows `seats`; the run uses that profile
   (and `doctor --canaries` evidence for it is required, R51).
