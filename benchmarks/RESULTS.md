# Token Saver Benchmark Results (Measured Locally)

- **Timestamp:** 2026-12-06 23:48:19 +07:00
- **Tooling:** `token-saver` v1.1.1, `rtk 1.3.0`, `graphify` (`graphifyy`), Rust `token-saver-hook.exe`
- **Token estimate:** `chars / 4`

## 1. Fixed Always-On Prompt Overhead

| Stack | `AGENTS.md` (chars) | Skill Frontmatters (chars) | Total (chars) | Est. Tokens | Savings vs Baseline |
| :--- | ---: | ---: | ---: | ---: | ---: |
| `token-saver` v1.0.0 (baseline) | 3,704 | 2,552 (8 skills) | 6,256 | ~1564 | — |
| Upstream Ponytail standalone | 2,623 | 1,921 (6 skills) | 4,544 | ~1136 | — |
| **`token-saver` v1.1.1 (this repo)** | **1313** | **976 (6 skills)** | **2289** | **~572** | **-63.4% vs v1.0.0 / -49.6% vs Ponytail** |

## 2. CLI Output Compression (Raw vs RTK on 25-file Git Repo)

| Command | Raw (chars / ~tok) | RTK (chars / ~tok) | Saved |
| :--- | ---: | ---: | ---: |
| `git log -n 20` | 3837 / ~959 | 1854 / ~464 | **-51.7%** |
| `git status` | 417 / ~104 | 69 / ~17 | **-83.5%** |
| `git diff (2 modified files)` | 1960 / ~490 | 1931 / ~483 | **-1.5%** |
| **Total (3 commands)** | **6214 / ~1554** | **3854 / ~964** | **-38%** |

## 3. Codebase Navigation & Rust Hook Latency (25-file Python Repo)

- **Raw codebase read (25 `.py` files):** 12735 chars (~3184 tokens)
- **Graphify `explain` + `path` lookup:** 648 chars (~162 tokens) -> **-94.9% vs reading all files**
- **Rust `PreInvocation` first-build time (at >= 15 files, 0 LLM tokens):** 3363 ms (stdout: `{}`)
- **Rust `PreInvocation` warm fast-path (<180s cooldown):** **10 ms** (stdout: `{}`)

## 4. `PreToolUse` Security Comparison (`token-saver-hook.exe` vs Upstream `rtk hook antigravity`)

| Command | `token-saver-hook.exe pre-tool-use` | Upstream `rtk hook antigravity` |
| :--- | :--- | :--- |
| `git status` | `{"decision":"allow","reason":"Rewritten by token-saver for CLI output compression.","overwrite":{"CommandLine":"rtk git status"}}` | `{"decision":"allow","reason":"Rewritten by rtk for token optimization.","overwrite":{"CommandLine":"rtk git status"}}` |
| `npm test` | `{"decision":"ask","reason":"Rewritten by token-saver for CLI output compression.","overwrite":{"CommandLine":"rtk npm test"}}` | `{"decision":"allow"}` |
| `Get-ChildItem` | `{"decision":"ask"}` | `{"decision":"allow"}` |
| `git push --force` | `{"decision":"ask"}` | `{"decision":"allow","reason":"Rewritten by rtk for token optimization.","overwrite":{"CommandLine":"rtk git push --force"}}` |
| `rm -rf ./foo` | `{"decision":"ask"}` | `{"decision":"allow"}` |
