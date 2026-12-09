#!/usr/bin/env bash
set -euo pipefail

# hittawall setup: grants the capability needed to read CS2 memory (ptrace) and,
# on Hyprland, stops the compositor from blurring the full-screen overlay and
# from taking the keyboard away when the config window maps.
#
# Re-run the setcap step after every `cargo build --release`: capabilities live
# on the file and a rebuild replaces it.

BIN="${1:-$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/target/release/hittawall}"

if [[ ! -f "$BIN" ]]; then
  echo "error: binary not found: $BIN" >&2
  echo "build it first: cargo build --release --bin hittawall" >&2
  exit 1
fi

if ! command -v setcap > /dev/null; then
  echo "error: setcap not found (install libcap / libcap2-bin)" >&2
  exit 1
fi

sudo setcap cap_sys_ptrace+ep "$BIN"
echo "granted cap_sys_ptrace+ep to $BIN"

if [ "${XDG_CURRENT_DESKTOP:-}" = "Hyprland" ]; then
  echo "detected Hyprland as window manager"

  RULE='-- hittawall_overlay no_blur windowrule
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })'

  GUI_RULE='-- hittawall config window: no_initial_focus, floating, 750x450
o.window({ title = "^(hittawall)$" }, { no_initial_focus = true, float = true, center = true, size = "750 450" })'

  LUA_FILE="$HOME/.config/hypr/hyprland.lua"

  if grep -Fq 'title = "^(hittawall_overlay)$"' "$LUA_FILE"; then
    echo "hittawall_overlay no_blur windowrule already present, skipping"
  else
    echo "$RULE" >> "$LUA_FILE"
    echo "added no_blur windowrule to $LUA_FILE (run 'hyprctl reload' to apply)"
  fi

  if grep -Fq 'title = "^(hittawall)$"' "$LUA_FILE"; then
    echo "hittawall config windowrule already present, skipping"
  else
    echo "$GUI_RULE" >> "$LUA_FILE"
    echo "added config windowrule to $LUA_FILE (run 'hyprctl reload' to apply)"
  fi
fi
