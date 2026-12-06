<p align="center">
  <img src="assets/logo.svg" width="96" height="96" alt="Token Saver Logo" />
</p>

<h1 align="center">Token Saver for Google Antigravity (<code>v1.1.2</code>)</h1>

<p align="center">
  <em>By <a href="https://github.com/namxely">namxely</a> — Cut coding-agent token usage without sacrificing code quality or safety.</em>
</p>

An all-in-one, local-first Antigravity plugin uniting **RTK**, **Ponytail**, **Graphify**, and a unified zero-dependency Rust hook (`token-saver-hook.exe`) into one installable bundle.

---

## Real-World Benchmark (`AppQLCuaHangTL`: 58 Java Files, 7,938 Lines)

Measured directly on a local snapshot of `AppQLCuaHangTL` (**58 `.java` files**, **7,938 lines**, **252,959 chars / ~63,240 raw tokens** estimated at `chars / 4`). Reproducible CLI baseline script: `.\benchmarks\run-bench.ps1`.

| Metric | Baseline / Upstream | `token-saver` v1.1.2 | Measured Result |
| :--- | ---: | ---: | :--- |
| **Fixed always-on prompt** (`AGENTS.md` + skills) | `6,256` chars (~1,564 tok) v1.0.0<br>`4,544` chars (~1,136 tok) Ponytail | **2,279 chars (~570 tok)** | **-63.6% vs v1.0.0**<br>**-49.8% vs Ponytail** |
| **CLI: `git log -n 20`** | `3,415` chars (~854 tok) | **1,536 chars (~384 tok)** | **-55.0%** |
| **CLI: `git status`** | `496` chars (~124 tok) | **156 chars (~39 tok)** | **-68.5%** |
| **CLI: `git diff` (2 files)** | `893` chars (~223 tok) | **611 chars (~153 tok)** | **-31.6%** |
| **Codebase architecture lookup** (58 `.java` files) | `252,959` chars (~63,240 tok) raw read | **3,524 chars (~881 tok)** (`explain SanPham` + `path`) | **-98.6%** (0 LLM tokens) |
| **Rust `PreInvocation` hook** | Manual / static only | **4,817 ms** (first AST build)<br>**26 ms** (warm fast-path <180s) | Auto-builds at ≥15 code files + incremental refresh |
| **Graphify MCP live (`graph_stats`)** | — | **726 nodes · 2,059 edges · 20 communities** | `83% EXTRACTED` · `17% INFERRED` |
| **`PreToolUse` safety** (`rm -rf`, `git push --force`, `npm test`) | Upstream `rtk hook` auto-allows `rm -rf` & `git push --force`, skips `npm test` | Pass-through returns `{"decision":"ask"}`; rewrites `npm test` with `ask` | Safer + broader test coverage |

### Visual Evidence & Demo Video

> **Demo Video (1280×720 H.264, 19.5s, 30 fps):** [Watch / Download `token_saver_real_demo.mp4`](https://github.com/namxely/token-saver/blob/main/assets/benchmark/token_saver_real_demo.mp4) (`assets/benchmark/token_saver_real_demo.mp4`)

![Measured Benchmark Overview](assets/benchmark/bench_overview_chart.png)

![Terminal Proof and PreToolUse Security](assets/benchmark/bench_terminal_proof.png)

![Real AppQLCuaHangTL Knowledge Graph](assets/benchmark/bench_graph_visual.png)

---

## Architecture & 4 Core Techniques

```mermaid
flowchart TD
    U["User Prompt (New or Ongoing Chat)"] --> H1["Layer 1: Rust PreInvocation Hook"]
    H1 -->|"No graph.json & >= 15 code files"| G1["Run graphify update . (Tree-sitter AST, 0 LLM tok)"]
    H1 -->|"graph.json < 180s old"| FAST["Warm Fast-Path Exit (~26 ms)"]
    H1 -->|"graph.json >= 180s & newer code"| G1
    G1 --> M["Model Reads Compact AGENTS.md (~328 tok) + Lazy Graphify MCP"]
    FAST --> M
    M -->|"Runs CLI Tool"| H2["Layer 2: Rust PreToolUse Hook (Safe Allowlist)"]
    H2 -->|"Read-only (git status/diff/log...)"| ALLOW["decision=allow + overwrite: rtk <cmd>"]
    H2 -->|"Test/Build (npm test, pytest, cargo...)"| ASK["decision=ask + overwrite: rtk <cmd>"]
    H2 -->|"Dangerous / PowerShell (rm -rf, push --force)"| PASS["decision=ask (Native Prompt Preserved)"]
    ALLOW --> RTK["RTK Strips Boilerplate (31%-68%+)"]
    ASK --> RTK
    RTK --> P["Layer 3: Ponytail Minimal Diff & Zero Bloat"]
```

1. **Allowlisted Rust `PreToolUse` + RTK Compression:** Pure-`std` Rust parses `toolCall.args.CommandLine`, blocks shell metacharacters (`;`, `|`, `&`, `$`, `` ` ``), auto-rewrites read-only inspection commands (`allow`) and test/build runners (`ask`) to `rtk <cmd>`, and returns `{"decision":"ask"}` for everything else so destructive commands never bypass Antigravity's confirmation prompt.
2. **Freshness-Aware `PreInvocation` + Tree-sitter AST + Lazy MCP:** Scans workspaces iteratively (depth cap 10, no symlinks, skips `node_modules`/media datasets) and triggers `graphify update .` (0 LLM tokens) automatically at ≥15 code files, with a 180s `mtime` cooldown for ~26 ms warm fast-path turns.
3. **Behavioral Output Compression + Prompt Minimization:** `rules/AGENTS.md` (1,309 chars / ~328 tokens) enforces Ponytail's minimal-diff discipline (cutting expensive output tokens while keeping tests and validation intact) alongside 6 compact skill triggers (970 chars / ~242 tokens).
4. **Prompt Cache Synergy & Media-Dataset Guard:** Keeps the prefix compact and stable across turns while blocking accidental LLM semantic extraction over bulk training image/video folders.

### Honest Limitations

- **Single-turn non-coding Q&A:** Pays ~570 fixed input tokens with no CLI/graph payback if no code or terminal commands run.
- **Windows POSIX edge cases:** Commands without native Windows binaries (such as POSIX `ls` or `tree` with POSIX ignore flags) are left untouched on Windows or fall back gracefully.

---

## Prerequisites

- [uv](https://docs.astral.sh/uv/) (`winget install astral-sh.uv` on Windows, `curl -LsSf https://astral.sh/uv/install.sh | sh` on macOS/Linux) — powers `uvx --from "graphifyy[mcp]" graphify-mcp`.
- [rtk](https://github.com/rtk-ai/rtk) (`winget install rtk-ai.rtk` on Windows, or installed by `scripts/install.ps1` / `scripts/install.sh`).

## Installation

### Option 1: Antigravity CLI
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
