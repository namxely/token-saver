# Token Saver for Google Antigravity

An all-in-one, zero-quality-loss token-saving plugin for Google Antigravity combining **RTK**, **Ponytail**, and **Graphify** into a single installable bundle.

## What's Inside

- **RTK (Rust Token Killer):** Compresses noisy terminal output (`git`, `npm`, `pytest`, `cargo`, `docker`, etc.) while preserving errors and stack traces (`rtk gain` to inspect savings).
- **Ponytail:** Enforces a minimal-code, zero-bloat engineering workflow (`rules/AGENTS.md` + `/ponytail`, `/ponytail-review`, `/ponytail-audit`, `/ponytail-debt`) while keeping tests for risky logic.
- **Graphify:** Local deterministic AST knowledge graph (`graphify-mcp` via `uvx` + `/graphify` skill) so the agent queries callers, dependencies, and architecture instead of brute-force grepping files.
- **Unified Rust Hook (`scripts/token-saver-hook.exe`):**
  - `PreInvocation`: Automatically runs `graphify update .` (0 LLM tokens, AST-only) once a workspace reaches 15 code files and incrementally refreshes when code is newer than `graphify-out/graph.json` (with a 180s cooldown; **6 ms** warm fast-path).
  - `PreToolUse`: Safely rewrites allowlisted read-only & build/test commands to `rtk <cmd>` without auto-approving destructive commands (`rm -rf`, `git push --force`, etc.).

## Measured Benchmarks (`benchmarks/RESULTS.md`)

Reproduce locally via `.\benchmarks\run-bench.ps1` (estimates tokens at `chars / 4`):

| Metric | Baseline / Upstream | `token-saver` v1.1.1 | Measured Result |
| :--- | ---: | ---: | :--- |
| Fixed always-on prompt (`AGENTS.md` + skills) | 6,256 chars (~1,564 tok) v1.0.0 / 4,544 chars (~1,136 tok) Ponytail | **2,289 chars (~572 tok)** | **-63.4% vs v1.0.0 / -49.6% vs Ponytail** |
| CLI output (`git log -n 20`, `git status`, `git diff`) | 6,214 chars (~1,554 tok) | **3,855 chars (~964 tok)** | **-38% overall** (`git status`: **-83.5%**, `git log`: **-51.7%**) |
| Codebase navigation (25 `.py` files vs Graphify `explain` + `path`) | 12,735 chars (~3,184 tok) | **648 chars (~162 tok)** | **-94.9% vs raw file reads** |
| Rust `PreInvocation` hook latency | — | **2,120 ms** (first build) / **6 ms** (warm) | Auto-builds at >= 15 code files, 0 LLM tokens |
| `PreToolUse` safety (`rm -rf`, `git push --force`, `npm test`) | Upstream `rtk hook` auto-allows `rm -rf` & `git push --force` | Returns `{"decision":"ask"}` pass-through & rewrites `npm test` with `ask` | Safer + broader test-runner coverage |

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
