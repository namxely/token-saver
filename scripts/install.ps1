$ErrorActionPreference = 'Stop'

# 1. Install rtk.exe if missing
if (-not (Get-Command rtk -ErrorAction SilentlyContinue) -and -not (Test-Path "$env:USERPROFILE\.cargo\bin\rtk.exe")) {
    $rel = Invoke-RestMethod -Uri "https://api.github.com/repos/rtk-ai/rtk/releases/latest" -Headers @{"User-Agent"="PowerShell"}
    $asset = $rel.assets | Where-Object { $_.name -match '^rtk-x86_64-pc-windows-msvc\.zip$' } | Select-Object -First 1
    if (-not $asset) { throw "Could not find rtk Windows release asset." }
    $tmp = Join-Path $env:TEMP "rtk-install-$([guid]::NewGuid().ToString('N'))"
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    $zip = Join-Path $tmp $asset.name
    Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing
    Expand-Archive -Path $zip -DestinationPath $tmp -Force
    $exe = Get-ChildItem -Path $tmp -Filter "rtk.exe" -Recurse | Select-Object -First 1
    New-Item -ItemType Directory -Path "$env:USERPROFILE\.cargo\bin" -Force | Out-Null
    Copy-Item -Path $exe.FullName -Destination "$env:USERPROFILE\.cargo\bin\rtk.exe" -Force
    Remove-Item $tmp -Recurse -Force
}

# 2. Install graphifyy[mcp] via uv if missing
$graphifyExe = Join-Path $env:USERPROFILE ".local\bin\graphify.exe"
if (-not (Get-Command uvx -ErrorAction SilentlyContinue)) {
    throw "uv / uvx is required. Install it via: winget install astral-sh.uv"
}
if (-not (Test-Path $graphifyExe)) {
    uv tool install "graphifyy[mcp]"
    if ($LASTEXITCODE -ne 0) { throw "uv tool install graphifyy[mcp] failed." }
}

# 3. Copy plugin into ~/.gemini/config/plugins/token-saver
$srcDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path.TrimEnd('\')
$dstDir = (Join-Path $env:USERPROFILE ".gemini\config\plugins\token-saver").TrimEnd('\')
if ($srcDir -ine $dstDir) {
    if (Test-Path $dstDir) { Get-ChildItem -Path $dstDir -Force | Remove-Item -Recurse -Force }
    New-Item -ItemType Directory -Path $dstDir -Force | Out-Null
    Get-ChildItem -Path $srcDir -Force | Where-Object { $_.Name -ne ".git" } | ForEach-Object {
        Copy-Item -Path $_.FullName -Destination $dstDir -Recurse -Force
    }
}

Write-Output "Token Saver installed to $dstDir. Restart or open Antigravity and use /token-saver."
