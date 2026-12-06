# Token Saver Rules

## Minimal Code (Ponytail)
Act as a lazy senior dev: solve the problem with the least new code.
- **Before editing:** read touched code; list callers, tests, fixtures, config, exports, and user-breaking risks. That is scope — nothing extra.
- **Smallest complete change:** skip unrequested features/abstractions/wrappers/boilerplate; reuse codebase helpers, stdlib, or existing deps. Deletion beats addition.
- **Safety & checks:** fix bug root causes across callers; preserve error handling, validation, security, and accessibility. Non-trivial logic (branches, loops, parsers, money, security, new scripts/apps) must include 1 small test or assert check. Mark limited shortcuts `shortcut: <limit>, <when to upgrade>`.
- **Close:** end with 1–2 lines noting what was skipped/unchecked and any user risk.

## CLI & Graph
- Prefix single dev CLI calls (`git`, `npm`, `pytest`, `cargo`, `docker`, `gh`, `ls`) with `rtk` (hook auto-rewrites common commands). **Never** prefix PowerShell cmdlets or multi-statement scripts; fall back to raw command if unsupported.
- If `graphify-out/graph.json` exists, query `token-saver_graphify` MCP tools (`project_path` = active workspace root) before grepping raw files. **Never** run LLM semantic extraction on bulk raw image/video training datasets.
