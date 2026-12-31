# M20 — Codex-compatible output schemas (a Codex planner, reviewer and goal splitter)

## Why

On 2026-12-15, `--seat planner=codex-openai` failed during a variant of check 4 in the
[M19 manual checklist](../../M19-NOTES.md). Codex sends `--output-schema` as an OpenAI **strict**
structured-output schema, and the API refused it with HTTP 400. The reason is that strict mode needs, in **every** object of the schema:
- `"additionalProperties": false`;
- every key of `properties` listed in `required`.

An optional field must be required **and** nullable instead, for example `"type": ["array", "null"]`.

Of the seven schemas in `schemas/`, these break the rule (checked by script):

| Schema | Problems |
|---|---|
| `plan.schema.json` | root: no `additionalProperties: false`; optional `assumptions`, `open_questions`, `risks`, `skills` |
| `review.schema.json` | root, `acceptance_criteria[]`, `issues[]`: no `additionalProperties: false`; optional `resolved_from_previous`, `issues[].file`, `issues[].line` |
| `goal-split.schema.json` | root, `tasks[]`: no `additionalProperties: false`; optional `open_questions`, `tasks[].files_likely_involved` |

`implementation`, `implementer-probe`, `probe` and `select` already comply. That is why a Codex implementer
works.

So today Toryo can seat Codex only as the implementer (and as a candidate), even though the configuration accepts
it anywhere.

## Owner decisions (settled)

| # | Decision |
|---|---|
| D-1 | All seven schemas become **strict-compatible**. An optional field becomes required and nullable, and keeps its meaning: `null` means "not given", exactly as a missing key did. |
| D-2 | **Readers accept both** the old shape (key missing) and the new one (key `null`). Run stores made before M20 must keep reading, for `resume`, `task show` and `context show`. |
| D-3 | **Claude keeps working unchanged** with the same schemas through `--json-schema`. A Claude answer that leaves a nullable key out is still valid, through the same tolerant reading as D-2. Toryo's own validator (`src/engine/contracts.rs`) must therefore accept a missing nullable key: normalise it to null before validating, or validate against a relaxed copy. Record which one you chose. |
| D-4 | Add a **unit test that walks every schema** and fails on any object without `additionalProperties: false`, or with a property not in `required`, so this cannot come back. |
| D-5 | No change to the content meaning of plans, reviews or splits, to the rustshot contract, or to the store schema. |
| D-6 | Same delivery as M19: Claude Code on the web, fake agents only, commit per task, one PR to `main`, never merge. The owner re-runs the real check afterwards. |

## Acceptance criteria

- AC-1: Every file in `schemas/` passes the strict-mode walk test (D-4): every object has `additionalProperties: false` and lists every property in `required`; optional fields are nullable.
- AC-2: Every reader of plan, review, goal-split and select output treats a `null` field exactly as it treats a missing one today, with a test per field that became nullable.
- AC-3: Toryo's validator accepts both a document that omits a nullable key and one that sets it to `null`, and still rejects an unknown key and a wrong type.
- AC-4: A plan, review and goal-split from a pre-M20 run store (fixtures with keys missing) still load for `resume`, `task show` and `context show`.
- AC-5: A fake Codex planner, reviewer and goal splitter whose answers set the optional keys to `null` go through plan → implement → verify → review → final gate, and through `goal split`.
- AC-6: The Codex launch passes the updated schema with `--output-schema` for the planner, reviewer and goal-splitter seats, as it does today for the implementer (argv test).
- AC-7: All existing tests pass unchanged, or with the one assertion each that a schema change forces, named in the commit body.
- AC-8: Docs: README / HUONG-DAN (Vietnamese) note that Codex can sit in any seat; DECISIONS gets the D-3 choice; STATUS replaces the open item from the M19 manual checks with "fixed in M20, owner re-check pending"; `docs/M20-NOTES.md` has an AC → test table.
- AC-9: The four checks pass, CI is green on both platforms, and one PR to `main` is open and not merged.

## Out of scope

- Pi.
- Anything in rustshot.
- Model or prompt changes.
- The `exec resume` half of manual check 1, which the owner tests with a real fix cycle.
