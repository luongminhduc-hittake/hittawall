# hittawall

ESP overlay for Counter-Strike 2 on Linux. A modified fork of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked).

## Features

- Hotkey toggles the ESP, default `X`
- Box: gap or full outline, colored by health or by a fixed pair of colors
  (one for visible, one for not visible)
- Skeleton: colored by health or by a fixed color
- Snaplines: colored by health, distance or a fixed color, anchored at screen
  center or screen bottom, ending on the player position or on the head
- Health bar and armor bar next to the box
- Head circle
- Visibility filter: all, visible only, invisible only, behind wall only. Needs
  the map collision mesh, cached under `bvh/` after the first load of a map
- Behind wall draws a player when exactly one wall layer stands between you and
  them, at any distance. `wall_thickness` is the widest slab counted as one
  layer, in game units, default `128`; `0` drops the layer check. Two walls
  pressed together read as one, and a wall thicker than the limit reads as two
- Range filter `max_distance` in game units, `0` means no limit. Behind wall
  ignores it
- Show friendlies
- GUI: accent color, line width, FPS cap, font, named config profiles

## Requirements

- Linux with X11. On Wayland the overlay is an XWayland window.
- CS2 as the same user as `hittawall`. Not root, neither of them. Wine or
  Proton is fine.
- A compositor with transparency, always on top and click through. KDE needs
  its compositor enabled. Hyprland needs the window rule below.
- Hyprland only: `hittawall` gives the keyboard back after its config window
  maps. On other window managers that step finds no `hyprctl`, does nothing, and
  stays quiet — alt-tab back to the game yourself.
- No Gamescope, it reports the wrong resolution.
- `CAP_SYS_PTRACE` on the binary, see below.
- Rust stable, edition 2024, for building from source.

## Build

```bash
git clone <this fork> hittawall
cd hittawall
cargo build --release --bin hittawall
```

Binary: `target/release/hittawall`.

## Run

```bash
sudo setcap cap_sys_ptrace+ep target/release/hittawall
./target/release/hittawall
```

The capability is stored on the file, so a rebuild drops it and `setcap` has to
run again. Without it the GUI still opens and reports `process-memory`, cannot
read the game's memory. If the attach fails with the capability in place, check
`/proc/sys/kernel/yama/ptrace_scope`: `3` blocks it.

`setup.sh` does the `setcap` and adds the Hyprland window rule.

### Hyprland

Hyprland blurs the transparent overlay window, which blurs the game behind it.
Add a rule for the window title `hittawall_overlay`:

```lua
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })
```

Legacy `.conf` syntax:

```conf
windowrule = no_blur 1, match:title ^(hittawall_overlay)$
```

The config window (title `hittawall`) is an ordinary XWayland toplevel. When it
maps it takes the keyboard from the game: CS2 drops relative mouse and `Esc`
opens nothing, because the key goes to our window. Hyprland also tiles it unless
told otherwise. Add:

```lua
o.window({ title = "^(hittawall)$" }, { no_initial_focus = true, float = true, center = true, size = "750 450" })
```

Other window managers: [docs/compatibility.md](docs/compatibility.md).

## Config

```
$XDG_CONFIG_HOME/hittawall/     (fallback: ~/.config/hittawall/)
├── hittawall.toml              application settings
├── hittawall.log               log
├── configs/                    named profiles, one TOML each
└── bvh/                        cached map data for the visibility filter
```

## License

GPL-3.0-only. See [license](license).

`hittawall` is a modified version of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked) by avitrano, also
GPL-3.0. Upstream authorship stays visible in the [license](license) file, in
this credit line and in the git history; the author line in the GUI names this
fork's maintainer. As a modified version it is not the original project, so
report bugs here and not to the upstream author.

## Disclaimer

Using this in CS2 breaks the game's rules and can get your account banned, on
official servers and on third party matchmaking platforms. You run it at your
own risk.
