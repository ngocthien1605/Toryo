# Master prompt — M20: Codex-compatible output schemas

Paste everything below the line into a new **Claude Code on the web** session on `ngocthien1605/Toryo`, based on
`main`.

---

You are the lead engineer for **Toryo**.

**Final goal:** implement, test and deliver milestone **M20** as `docs/tasks/M20/TASK.md` specifies (D-1 … D-6,
AC-1 … AC-9).

**How to work:** follow the working rules of `docs/tasks/M19/MASTER-PROMPT.md` §0 and §1–§8 exactly, with "M19"
read as "M20" and these files:
- tests in `tests/m20_strict_schemas.rs`;
- notes in `docs/M20-NOTES.md`;
- task ids `M20-1`, `M20-2`, ….

**Questions:** at most one round, only if something truly blocks you. Never reopen D-1 … D-6.

**Order:**
1. The walk test (AC-1), which fails first.
2. The schemas.
3. The validator (AC-3).
4. The readers (AC-2, AC-4).
5. Fake-agent runs (AC-5).
6. The argv test (AC-6).
7. Docs (AC-8).
8. Self-review (`/code-review` high, `/security-review`).
9. The PR and green CI (AC-9).

**Never** run real `claude` or `codex`. The final report lists the owner's re-check:

```
toryo task create … --seat planner=codex-openai --seat reviewer=claude-max --plan-gate auto
```

on the sandbox, reaching the final gate.
