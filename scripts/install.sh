#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PLUGIN_ROOT="$(cd "$SCRIPT_DIR/.." && pwd)"
DEST_DIR="$HOME/.gemini/config/plugins/token-saver"

# 1. Install rtk if missing
if ! command -v rtk >/dev/null 2>&1; then
  if command -v brew >/dev/null 2>&1; then
    brew install rtk
  else
    curl -fsSL https://raw.githubusercontent.com/rtk-ai/rtk/refs/heads/master/install.sh | sh
  fi
fi

# 2. Ensure uv and graphifyy[mcp] are available
if ! command -v uvx >/dev/null 2>&1; then
  echo "uv is required. Install it via: curl -LsSf https://astral.sh/uv/install.sh | sh" >&2
  exit 1
fi
if ! command -v graphify >/dev/null 2>&1 && [ ! -x "$HOME/.local/bin/graphify" ]; then
  uv tool install "graphifyy[mcp]"
fi

# 3. Copy plugin bundle (excluding .git)
mkdir -p "$DEST_DIR"
for item in "$PLUGIN_ROOT"/*; do
  base="$(basename "$item")"
  [ "$base" = ".git" ] && continue
  rm -rf "$DEST_DIR/$base"
  cp -R "$item" "$DEST_DIR/$base"
done

# 4. Build unified native hook on macOS/Linux if rustc is present
if command -v rustc >/dev/null 2>&1; then
  rustc -O "$DEST_DIR/scripts/token-saver-hook.rs" -o "$DEST_DIR/scripts/token-saver-hook"
  chmod +x "$DEST_DIR/scripts/token-saver-hook"
  cat > "$DEST_DIR/hooks.json" <<'EOF'
{
  "token-saver-auto-graph": {
    "PreInvocation": [
      {
        "type": "command",
        "command": "./scripts/token-saver-hook pre-invocation",
        "timeout": 30
      }
    ]
  },
  "token-saver-rtk-rewrite": {
    "PreToolUse": [
      {
        "matcher": "run_command",
        "hooks": [
          {
            "type": "command",
            "command": "./scripts/token-saver-hook pre-tool-use",
            "timeout": 5
          }
        ]
      }
    ]
  }
}
EOF
else
  echo "rustc not found: skipping native hook compilation (use /token-saver manually)." >&2
  rm -f "$DEST_DIR/hooks.json"
fi

echo "Token Saver installed to $DEST_DIR. Open Antigravity and use /token-saver."
