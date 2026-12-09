# hittawall

ESP overlay for Counter-Strike 2 on Linux, as a single binary with a settings
window and a transparent overlay. Fork of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked), modified from
upstream commit `89dd3af` (2026-12-02) since 2026-12-08.

- [What it does](#what-it-does)
- [Requirements](#requirements)
- [Build](#build)
- [Run](#run)
- [Settings window](#settings-window)
- [Config](#config)
- [Troubleshooting](#troubleshooting)
- [Differences from upstream](#differences-from-upstream)
- [License](#license)

## What it does

The overlay draws a box around each player you are allowed to see by the
filters below, plus optional skeleton, snaplines and health readouts. A hotkey,
`X` by default, turns the whole overlay on and off.

- Box in gap mode or full outline, colored by health or by a fixed pair of
  colors, one for visible and one for not visible
- Skeleton colored by health or by a fixed color
- Snaplines colored by health, distance or a fixed color, anchored at screen
  center or screen bottom, ending on the player position or on the head
- Health bar, armor bar and head circle
- Visibility filter: all, visible only, invisible only, behind wall only.
  Needs the map collision mesh, which is cached under `bvh/` after the first
  load of a map
- Behind wall draws a player when exactly one wall layer stands between you and
  them, at any distance. `wall_thickness` is the widest slab counted as one
  layer, in game units, default `128`; `0` drops the layer check. Two walls
  pressed together read as one, a wall thicker than the limit reads as two, and
  the range filter does not apply in this mode
- Range filter in game units, `0` means no limit
- Show friendlies

## Requirements

- Linux with X11. On Wayland the overlay runs through XWayland.
- CS2 running as the same user as `hittawall`. Not root, neither of them. Wine
  or Proton is fine.
- A compositor with transparency, always on top and click through. KDE needs
  its compositor enabled. Hyprland needs the two window rules below.
- No Gamescope, it reports the wrong resolution.
- `CAP_SYS_PTRACE` on the binary, see below.
- Rust stable, edition 2024, to build from source.

## Build

```bash
git clone https://github.com/luongminhduc-hittake/hittawall hittawall
cd hittawall
cargo build --release --bin hittawall
```

Binary: `target/release/hittawall`.

## Run

```bash
sudo setcap cap_sys_ptrace+ep target/release/hittawall
./target/release/hittawall
```

The capability is stored on the file, so every rebuild drops it and `setcap`
has to run again. Without it the settings window still opens and reports
`process-memory`, but nothing is read from the game. If the attach fails even
with the capability in place, check `/proc/sys/kernel/yama/ptrace_scope`; `3`
blocks it.

`./setup.sh` does the `setcap` and appends the two Hyprland rules if they are
missing. It does not start the program and does not reload the compositor, so
run `hyprctl reload` once after it.

> [!WARNING]
> This reads the game's memory and draws over it, which is against the rules of
> every CS2 server that has rules. Use it at your own risk.

### Hyprland

Hyprland blurs the transparent overlay, which blurs the game behind it, and by
default it gives keyboard focus to a new settings window, which drops the game
out of relative mouse mode and swallows `Escape`. Two rules cover both:

```lua
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })
o.window({ title = "^(hittawall)$" }, { no_initial_focus = true, float = true, center = true, size = "750 450" })
```

Legacy `.conf` syntax for the first rule:

```conf
windowrule = no_blur 1, match:title ^(hittawall_overlay)$
```

Other window managers: [docs/compatibility.md](docs/compatibility.md).

## Settings window

Three tabs, switched by clicking or by the number keys. `Escape` closes the top
popup and never quits the program. A control that the current visibility mode
never reads, such as the range filter in behind wall mode, is shown locked with
the reason.

- `1 ESP` is the overlay itself: on and off, the hotkey, box, skeleton,
  snaplines, visibility and range filters
- `2 Appearance` is line width, font, accent color and three color presets
  that assign the four ESP colors at once
- `3 Profiles` is the config file manager: create, duplicate, rename, reload,
  reset and delete a profile, plus the overlay switch and the frame rate cap

The colors are edited with a picker. Changes are written to disk at most every
250ms and again on exit, so the last edit survives a close.

## Config

```
$XDG_CONFIG_HOME/hittawall/     (fallback: ~/.config/hittawall/)
├── hittawall.toml              application settings
├── hittawall.log               log
├── configs/                    named profiles, one TOML each
└── bvh/                        cached map data for the visibility filter
```

## Troubleshooting

<details>
<summary>The overlay is black or the game is dimmed behind it</summary>

The compositor is blurring the transparent window. On Hyprland add the
`no_blur` rule above. On KDE enable the compositor and the blur exclusion for
the window title `hittawall_overlay`.
</details>

<details>
<summary>The settings window steals the mouse and Escape does nothing</summary>

The settings window took keyboard focus from the game, so the game left
relative mouse mode. Click the game once to give focus back, and add the
`no_initial_focus` rule above so it does not happen again. The program also
gives focus back on its own when it can identify the window that had it.
</details>

<details>
<summary>Every frame is a red box and nothing else draws</summary>

That is behind wall mode with `wall_thickness` too low for the walls on that
map, so every wall counts as two layers. Raise the value. The default is `128`.
</details>

<details>
<summary>Nothing draws at all after a rebuild</summary>

`setcap` again. The capability lives on the file and a new binary does not have
it.
</details>

<details>
<summary>The overlay is in the wrong place</summary>

Gamescope and other wrappers that report a different size than the game window
break the positioning. Run the game directly.
</details>

## Differences from upstream

- Aimbot, triggerbot, RCS and mouse injection are gone. This fork only draws.
- Chams, sound ESP, entity markers, hitmarker and overlay text are gone.
- The update checker, the web radar and the relay server are gone.
- Added: visibility filter with a cached collision mesh, behind wall mode with a
  layer count, range filter, friendly switch.
- The settings window was rewritten, the binary is `hittawall` and the config
  directory is `~/.config/hittawall`.

## License

GPL-3.0-only. See [license](license).

`hittawall` is a modified version of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked) by avitrano, also
GPL-3.0. Upstream authorship stays visible in the [license](license) file, in
the credit line above and in the git history; the author line in the settings
window names this fork's maintainer. As a modified version it is not the
original project, so report bugs here and not to the upstream author.

## Disclaimer

Using this in CS2 breaks the game's rules and can get your account banned, on
official servers and on third party matchmaking platforms. You run it at your
own risk, and you are the only one accountable for what happens to your account.
