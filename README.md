# Token Saver for Google Antigravity

An all-in-one, zero-quality-loss token-saving plugin for Google Antigravity combining **RTK**, **Ponytail**, and **Graphify** into a single installable bundle.

## What's Inside

- **RTK (Rust Token Killer):** Compresses noisy terminal output (`git`, `npm`, `pytest`, `cargo`, `docker`, etc.) by 60–90% while preserving errors and stack traces (`rtk gain` to inspect savings).
- **Ponytail:** Enforces a minimal-code, zero-bloat engineering workflow (`rules/AGENTS.md` + `/ponytail`, `/ponytail-review`, `/ponytail-audit`, `/ponytail-debt`, `/ponytail-gain`, `/ponytail-help`) while keeping tests for risky logic.
- **Graphify:** Local deterministic AST knowledge graph (`graphify-mcp` via `uvx` + `/graphify` skill) so the agent queries callers, dependencies, and architecture instead of brute-force grepping files.
- **Automatic Rust `PreInvocation` Hook (`scripts/auto-graph.exe`):** Automatically runs `graphify update .` (0 LLM tokens, AST-only) as soon as any open workspace reaches 15 source code files — working seamlessly in both new and ongoing chats while excluding `node_modules` and bulk image/video dataset folders.

## Prerequisites

- [uv](https://docs.astral.sh/uv/) (`winget install astral-sh.uv` on Windows, `curl -LsSf https://astral.sh/uv/install.sh | sh` on macOS/Linux) — powers `uvx --from "graphifyy[mcp]" graphify-mcp`.
- [rtk](https://github.com/rtk-ai/rtk) (`winget install rtk-ai.rtk` on Windows, or installed by `scripts/install.ps1` / `scripts/install.sh`).

## Installation

### Option 1: Antigravity CLI (from GitHub or local directory)
```bash
agy plugin install https://github.com/namxely/token-saver
# or from a local checkout:
agy plugin install .
```

### Option 2: 1-Command Installer Scripts
**Windows (PowerShell):**
```powershell
.\scripts\install.ps1
```

**macOS / Linux:**
```bash
chmod +x ./scripts/install.sh && ./scripts/install.sh
```

## Usage

Once enabled, **Token Saver** works automatically across every new and existing project:
- `/token-saver` — Check tool status and initialize the local AST graph if needed
- `/token-saver status` — View `rtk gain` and workspace graph status
- `/token-saver graph` — Build, update, or query the Graphify knowledge graph
- `/token-saver review` | `audit` | `debt` — Run Ponytail code quality reviews
