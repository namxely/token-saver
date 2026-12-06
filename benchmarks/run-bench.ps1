$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$hookExe = Join-Path $repoRoot "scripts\token-saver-hook.exe"
$graphifyExe = if (Test-Path "$env:USERPROFILE\.local\bin\graphify.exe") {
    "$env:USERPROFILE\.local\bin\graphify.exe"
} else {
    (Get-Command graphify -ErrorAction Stop).Source
}
$rtkExe = if (Test-Path "$env:USERPROFILE\.cargo\bin\rtk.exe") {
    "$env:USERPROFILE\.cargo\bin\rtk.exe"
} else {
    (Get-Command rtk -ErrorAction Stop).Source
}

function EstTokens([int]$chars) {
    return [Math]::Round($chars / 4.0)
}

function PctSaved([int]$raw, [int]$opt) {
    if ($raw -le 0) { return 0.0 }
    return [Math]::Round((($raw - $opt) * 100.0) / $raw, 1)
}

# --- Test 1: Fixed Prompt Overhead ---
$agentsChars = (Get-Content (Join-Path $repoRoot "rules\AGENTS.md") -Raw).Length
$skillFmChars = 0
$skillCount = 0
Get-ChildItem (Join-Path $repoRoot "skills") -Directory | ForEach-Object {
    $skillCount++
    $txt = Get-Content (Join-Path $_.FullName "SKILL.md") -Raw
    if ($txt -match '(?s)^---\r?\n(.*?)\r?\n---') {
        $skillFmChars += $Matches[1].Length
    }
}
$v11TotalChars = $agentsChars + $skillFmChars
$v11TotalTok = EstTokens $v11TotalChars
$v10TotalChars = 6256
$v10TotalTok = EstTokens $v10TotalChars
$ponytailOrigChars = 4544
$ponytailOrigTok = EstTokens $ponytailOrigChars
$savedVsV10 = PctSaved $v10TotalChars $v11TotalChars
$savedVsPonytail = PctSaved $ponytailOrigChars $v11TotalChars

# --- Setup temp 25-file modular Python + Git project ---
$tmp = Join-Path $env:TEMP ("ts_bench_" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $tmp -Force | Out-Null

try {
    Push-Location $tmp
    git init -q
    git config user.name "Bench"
    git config user.email "bench@example.com"

    $srcDir = Join-Path $tmp "app"
    New-Item -ItemType Directory -Path $srcDir -Force | Out-Null

    $rawCodeChars = 0
    for ($i = 0; $i -lt 25; $i++) {
        $nextMod = ($i + 1) % 25
        $code = @"
"""Module $i for service pipeline."""
from app.mod_$nextMod import handle_$nextMod

def compute_$i(user_id: int, amount: float) -> float:
    base = amount * 1.1
    if user_id <= 0:
        raise ValueError("invalid user")
    return base + float($i)

def handle_$i(user_id: int, amount: float) -> dict:
    val = compute_$i(user_id, amount)
    return {"module": $i, "value": val}

def audit_$i(items: list) -> int:
    total = 0
    for idx, item in enumerate(items):
        total += idx + len(str(item))
    return total
"@
        $p = Join-Path $srcDir "mod_$i.py"
        Set-Content -Path $p -Value $code -Encoding UTF8
        $rawCodeChars += $code.Length

        if ($i -lt 20) {
            git add .
            git commit -q -m "feat(mod_$i): add compute_$i, handle_$i, and audit_$i handlers"
        }
    }
    git add .
    git commit -q -m "feat(all): complete remaining modules"

    # Modify 3 files + add 1 untracked file to produce realistic git diff & git status
    $extra0 = (0..12 | ForEach-Object { "def extra_0_$($_)(x: int) -> int:`n    return x + $_" }) -join "`n"
    $extra5 = (0..12 | ForEach-Object { "def extra_5_$($_)(x: int) -> int:`n    return x * ($_ + 1)" }) -join "`n"
    Add-Content -Path (Join-Path $srcDir "mod_0.py") -Value "`n$extra0`n" -Encoding UTF8
    Add-Content -Path (Join-Path $srcDir "mod_5.py") -Value "`n$extra5`n" -Encoding UTF8
    Set-Content -Path (Join-Path $srcDir "mod_25_notes.txt") -Value "pending note" -Encoding UTF8

    # --- Test 2: CLI Compression (Raw vs RTK) ---
    $cliRows = @()

    $rawLog = (git log -n 20 | Out-String)
    $rtkLog = (& $rtkExe git log -n 20 | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "rtk git log failed" }
    $cliRows += [PSCustomObject]@{
        Command = "git log -n 20"
        RawChars = $rawLog.Length; RawTok = EstTokens $rawLog.Length
        RtkChars = $rtkLog.Length; RtkTok = EstTokens $rtkLog.Length
        SavedPct = PctSaved $rawLog.Length $rtkLog.Length
    }

    $rawStatus = (git status | Out-String)
    $rtkStatus = (& $rtkExe git status | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "rtk git status failed" }
    $cliRows += [PSCustomObject]@{
        Command = "git status"
        RawChars = $rawStatus.Length; RawTok = EstTokens $rawStatus.Length
        RtkChars = $rtkStatus.Length; RtkTok = EstTokens $rtkStatus.Length
        SavedPct = PctSaved $rawStatus.Length $rtkStatus.Length
    }

    $rawDiff = (git diff | Out-String)
    $rtkDiff = (& $rtkExe git diff | Out-String)
    if ($LASTEXITCODE -ne 0) { throw "rtk git diff failed" }
    $cliRows += [PSCustomObject]@{
        Command = "git diff (2 modified files)"
        RawChars = $rawDiff.Length; RawTok = EstTokens $rawDiff.Length
        RtkChars = $rtkDiff.Length; RtkTok = EstTokens $rtkDiff.Length
        SavedPct = PctSaved $rawDiff.Length $rtkDiff.Length
    }

    Pop-Location

    # --- Test 3: Codebase Navigation & Rust Hook Latency ---
    $escapedTmp = $tmp -replace '\\', '\\'
    $preInvPayload = "{`"workspacePaths`":[`"$escapedTmp`"],`"hookEventName`":`"PreInvocation`"}"

    $swBuild = [Diagnostics.Stopwatch]::StartNew()
    $hookBuildOut = $preInvPayload | & $hookExe pre-invocation
    $swBuild.Stop()
    if ($LASTEXITCODE -ne 0) { throw "pre-invocation build failed" }

    $graphPath = Join-Path $tmp "graphify-out\graph.json"
    if (-not (Test-Path $graphPath)) { throw "graph.json was not built by hook!" }

    $swWarm = [Diagnostics.Stopwatch]::StartNew()
    $hookWarmOut = $preInvPayload | & $hookExe pre-invocation
    $swWarm.Stop()

    $explainOut = (& $graphifyExe explain "handle_0" --graph $graphPath | Out-String)
    $pathOut = (& $graphifyExe path "handle_0" "handle_5" --graph $graphPath | Out-String)
    $graphLookupChars = $explainOut.Length + $pathOut.Length
    $graphSavedPct = PctSaved $rawCodeChars $graphLookupChars

    # --- Test 4: Hook Security Comparison ---
    $secCases = @(
        @{ Label = "git status"; Payload = '{"toolCall":{"id":"1","name":"run_command","args":{"CommandLine":"git status"}},"hookEventName":"PreToolUse"}' },
        @{ Label = "npm test"; Payload = '{"toolCall":{"id":"2","name":"run_command","args":{"CommandLine":"npm test"}},"hookEventName":"PreToolUse"}' },
        @{ Label = "Get-ChildItem"; Payload = '{"toolCall":{"id":"3","name":"run_command","args":{"CommandLine":"Get-ChildItem"}},"hookEventName":"PreToolUse"}' },
        @{ Label = "git push --force"; Payload = '{"toolCall":{"id":"4","name":"run_command","args":{"CommandLine":"git push --force"}},"hookEventName":"PreToolUse"}' },
        @{ Label = "rm -rf ./foo"; Payload = '{"toolCall":{"id":"5","name":"run_command","args":{"CommandLine":"rm -rf ./foo"}},"hookEventName":"PreToolUse"}' }
    )
    $secRows = @()
    foreach ($sc in $secCases) {
        $ours = ($sc.Payload | & $hookExe pre-tool-use | Out-String).Trim()
        $upstream = ($sc.Payload | & $rtkExe hook antigravity | Out-String).Trim()
        $secRows += [PSCustomObject]@{
            Command = $sc.Label
            TokenSaverHook = $ours
            UpstreamRtkHook = $upstream
        }
    }

    # --- Write benchmarks/RESULTS.md ---
    $cliTotalRaw = ($cliRows | Measure-Object -Property RawChars -Sum).Sum
    $cliTotalRtk = ($cliRows | Measure-Object -Property RtkChars -Sum).Sum
    $cliTotalSaved = PctSaved $cliTotalRaw $cliTotalRtk

    $md = @(
        "# Token Saver Benchmark Results (Measured Locally)"
        ""
        "- **Timestamp:** $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss zzz')"
        "- **Tooling:** ``token-saver`` v1.1.1, ``rtk 1.3.0``, ``graphify`` (``graphifyy``), Rust ``token-saver-hook.exe``"
        "- **Token estimate:** ``chars / 4``"
        ""
        "## 1. Fixed Always-On Prompt Overhead"
        ""
        "| Stack | ``AGENTS.md`` (chars) | Skill Frontmatters (chars) | Total (chars) | Est. Tokens | Savings vs Baseline |"
        "| :--- | ---: | ---: | ---: | ---: | ---: |"
        "| ``token-saver`` v1.0.0 (baseline) | 3,704 | 2,552 (8 skills) | 6,256 | ~$v10TotalTok | — |"
        "| Upstream Ponytail standalone | 2,623 | 1,921 (6 skills) | 4,544 | ~$ponytailOrigTok | — |"
        "| **``token-saver`` v1.1.1 (this repo)** | **$agentsChars** | **$skillFmChars ($skillCount skills)** | **$v11TotalChars** | **~$v11TotalTok** | **-$savedVsV10% vs v1.0.0 / -$savedVsPonytail% vs Ponytail** |"
        ""
        "## 2. CLI Output Compression (Raw vs RTK on 25-file Git Repo)"
        ""
        "| Command | Raw (chars / ~tok) | RTK (chars / ~tok) | Saved |"
        "| :--- | ---: | ---: | ---: |"
    )
    foreach ($r in $cliRows) {
        $md += "| ``$($r.Command)`` | $($r.RawChars) / ~$($r.RawTok) | $($r.RtkChars) / ~$($r.RtkTok) | **-$($r.SavedPct)%** |"
    }
    $md += "| **Total (3 commands)** | **$cliTotalRaw / ~$(EstTokens $cliTotalRaw)** | **$cliTotalRtk / ~$(EstTokens $cliTotalRtk)** | **-$cliTotalSaved%** |"
    $md += ""
    $md += "## 3. Codebase Navigation & Rust Hook Latency (25-file Python Repo)"
    $md += ""
    $md += "- **Raw codebase read (25 ``.py`` files):** $rawCodeChars chars (~$(EstTokens $rawCodeChars) tokens)"
    $md += "- **Graphify ``explain`` + ``path`` lookup:** $graphLookupChars chars (~$(EstTokens $graphLookupChars) tokens) -> **-$graphSavedPct% vs reading all files**"
    $md += "- **Rust ``PreInvocation`` first-build time (at >= 15 files, 0 LLM tokens):** $($swBuild.ElapsedMilliseconds) ms (stdout: ``$($hookBuildOut.Trim())``)"
    $md += "- **Rust ``PreInvocation`` warm fast-path (<180s cooldown):** **$($swWarm.ElapsedMilliseconds) ms** (stdout: ``$($hookWarmOut.Trim())``)"
    $md += ""
    $md += "## 4. ``PreToolUse`` Security Comparison (``token-saver-hook.exe`` vs Upstream ``rtk hook antigravity``)"
    $md += ""
    $md += "| Command | ``token-saver-hook.exe pre-tool-use`` | Upstream ``rtk hook antigravity`` |"
    $md += "| :--- | :--- | :--- |"
    foreach ($sr in $secRows) {
        $o = $sr.TokenSaverHook -replace '\|', '\|'
        $u = $sr.UpstreamRtkHook -replace '\|', '\|'
        $md += "| ``$($sr.Command)`` | ``$o`` | ``$u`` |"
    }

    $resultsPath = Join-Path $PSScriptRoot "RESULTS.md"
    Set-Content -Path $resultsPath -Value ($md -join "`n") -Encoding UTF8
    Write-Output ($md -join "`n")
} finally {
    if ($PWD.Path -eq $tmp) { Pop-Location }
    if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue }
}
