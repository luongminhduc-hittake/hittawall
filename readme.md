# hittawall

ESP overlay for Counter-Strike 2 on Linux, as a single binary: a settings window
and a transparent overlay. Fork of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked), modified from
upstream commit `89dd3af` (2026-12-02) since 2026-12-08.

## What it does

- `Box`: `Gap` corners or `Full` outline, colored by health or by a pair of colors, one for visible and one for not visible
- `Skeleton`: colored by health or by one fixed color
- `Snaplines`: colored by health, distance or one fixed color, anchored at screen center or bottom, ending on the body or on the head
- `Health bar`, `Armor bar`, `Head circle`: on by default
- `Visibility`: `All`, `VisibleOnly`, `InvisibleOnly`, `BehindWall`
- `Max distance`: game units, `0` is no limit
- `Show friendlies`: off by default
- Hotkey `X`: overlay on and off

<details>
<summary>Behind wall, and what counts as one wall layer</summary>

`BehindWall` draws a player when every bone it checks sits behind exactly one
wall layer, at any distance. The range filter is not read in this mode. The mode
draws the box, the stats text beside it, the skeleton and the head circle: the
bars and the snaplines are locked, and the settings window says why.

`wall_thickness` (`Wall gap (u)` in the settings window) is the widest slab
still counted as one layer, in game units, default `128`. A wall thicker than
that reads as two layers, two walls pressed together read as one, `0` counts any
obstruction as one layer.

The mode reads the map collision mesh, cached under `bvh/` from the first load
of a map, and draws nothing without it. `VisibleOnly` and `InvisibleOnly` fall
back to the game's spotted flag instead.

</details>

## Requirements

- Linux with X11. On Wayland the overlay runs through XWayland.
- CS2 as the same user as `hittawall`, neither of them root. Wine or Proton is fine.
- A compositor with transparency, always on top and click through. KDE needs its compositor enabled, Hyprland needs the rules below.
- No Gamescope: it reports a different resolution than the game window.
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

The capability is stored on the file: every rebuild drops it, so `setcap` has
to run again. Without it the settings window still opens and reports
`process-memory`, but nothing is read from the game. If the attach fails anyway,
check `/proc/sys/kernel/yama/ptrace_scope`: `3` blocks it.

`./setup.sh` does the `setcap` and appends the two Hyprland rules when they are
missing. It does not start the program or reload the compositor, so run
`hyprctl reload` once after it.

> [!WARNING]
> This reads the game's memory and draws over it, and none of that is hidden
> from a process on the same machine: `getcap` prints `cap_sys_ptrace` on the
> binary, it opens `/proc/<pid>/mem` of `cs2`, and the overlay is an X11 window
> titled `hittawall_overlay`. What it draws is what the server does not send
> your client: health, armor, players behind walls. VAC Live and third party
> matchmaking act on a client that uses it.

## Hyprland

Hyprland blurs the transparent overlay, which blurs the game behind it, and by
default it gives keyboard focus to a new settings window, which drops the game
out of relative mouse mode and swallows `Escape`. Two rules cover both:

```lua
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })
o.window({ title = "^(hittawall)$" }, { no_initial_focus = true, float = true, center = true, size = "750 450" })
```

Legacy `.conf` syntax, and what other window managers need:
[docs/compatibility.md](docs/compatibility.md).

## Settings window

Three tabs, switched by clicking or by `1`, `2`, `3`. `ESP` holds the overlay
switch, the hotkey, box, skeleton and snaplines. `Appearance` holds line width,
font, accent color and three presets that assign the four ESP colors at once.
`Profiles` creates, duplicates, renames, reloads, resets and deletes a profile,
and holds the `FPS cap`. `Escape` closes the top popup and never quits the
program, and a control the current visibility mode never reads is shown locked
with the reason. Colors use a picker; changes reach the disk at most every 250ms
and again on exit.

## Config

```
$XDG_CONFIG_HOME/hittawall/     (fallback: ~/.config/hittawall/)
├── hittawall.toml              application settings
├── hittawall.log               log
├── configs/                    named profiles, one TOML each
└── bvh/                        cached map mesh for the visibility filter
```

## Troubleshooting

<details>
<summary>The overlay is black or the game is dimmed behind it</summary>

The compositor is blurring the transparent window. On Hyprland add the `no_blur`
rule above; on KDE enable the compositor and the blur exclusion for the window
title `hittawall_overlay`.
</details>

<details>
<summary>The settings window steals the mouse and Escape does nothing</summary>

The settings window took keyboard focus, so the game left relative mouse mode.
Click the game once, and add the `no_initial_focus` rule above. On Hyprland the
program also gives focus back on its own when it can tell which window had it.
</details>

<details>
<summary>Every frame is a red box and nothing else draws</summary>

That is behind wall mode with `wall_thickness` too low for the walls on that map,
so every wall counts as two layers. Raise it. The default is `128`.
</details>

<details>
<summary>Nothing draws at all after a rebuild</summary>

`setcap` again. The capability lives on the file and a new binary does not have
it.
</details>

<details>
<summary>It reports an offset it cannot find</summary>

The game was updated and the offsets in this build no longer match. Run a build
for that CS2 version; `hittawall.log` lists the offsets that failed.
</details>

<details>
<summary>The overlay is in the wrong place</summary>

Gamescope and other wrappers that report a different size than the game window
break the positioning. Run the game directly.
</details>

## Differences from upstream

- Aimbot, triggerbot, RCS, mouse injection, chams, sound ESP, entity markers,
  hitmarker and overlay text are gone. This fork only draws.
- The update checker, the web radar and the relay server are gone.
- Added: visibility filter with a cached collision mesh, behind wall mode with a layer count, max distance, friendly switch.
- The settings window was rewritten, the binary is `hittawall` and the config directory is `~/.config/hittawall`.

## License

GPL-3.0-only. See [license](license).

`hittawall` is a modified version of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked) by avitrano, also
GPL-3.0, modified from commit `89dd3af` (2026-12-02) since 2026-12-08. Upstream
authorship stays visible in the [license](license) and in git history. Report
bugs here, not to the upstream author.
