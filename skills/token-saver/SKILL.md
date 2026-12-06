---
name: token-saver
description: >-
  Activate, initialize, or check the all-in-one Token Saver stack (RTK + Ponytail + Graphify) for the current workspace. Use when the user invokes /token-saver or asks to turn on/check token saving for a project.
---

# /token-saver

Unified entrypoint for the **RTK + Ponytail + Graphify** token-saving stack.

## Commands

- **`/token-saver` or `/token-saver init`**:
  1. Verify `rtk --version` and `graphify` (`graphify --help` or `uvx --from "graphifyy[mcp]" graphify --help`) are available.
  2. Check the current workspace: if a workspace is open and contains at least 15 source code files (excluding `node_modules`, `.git`, `Library`, `Temp`, `dist`, `build`, and bulk media/training dataset folders) and `graphify-out/graph.json` does not exist yet, run `graphify update .` (or `uvx --from "graphifyy[mcp]" graphify update .`) to build a local 0-token AST graph (strictly code AST first, **never** semantic-extracting bulk raw image/video training datasets). Note: the bundled Rust `PreInvocation` hook (`./scripts/auto-graph.exe` on Windows) also triggers this automatically once a workspace hits 15 code files.
  3. Print a concise 3-line status summary:
     - **RTK:** active (+ `rtk gain` summary)
     - **Ponytail:** active (rules + `/ponytail-*` skills)
     - **Graphify:** graph ready / updated / skipped (small workspace)

- **`/token-saver status`**:
  Run `rtk gain` and report whether `graphify-out/graph.json` exists in the current workspace.

- **`/token-saver graph`**:
  Read and follow the bundled `graphify` skill (`../graphify/SKILL.md`) to build, update, or query the knowledge graph while excluding bulk training image/video folders.

- **`/token-saver review` | `audit` | `debt`**:
  Read and follow the corresponding bundled `ponytail-review`, `ponytail-audit`, or `ponytail-debt` skill (`../ponytail-<subcmd>/SKILL.md`).
