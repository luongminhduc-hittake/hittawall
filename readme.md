# hittawall

An ESP-only fork of [avitran0/deadlocked](https://github.com/avitran0/deadlocked)
for **Counter-Strike 2 on Linux**. Read-only: it reads game memory through
`process_vm_readv` and never writes to it.

Linux only. X11 windows. Nothing is sent over the network.

<br>

## What was removed

Everything that wrote to the game or needed more than a memory read:

- aimbot, triggerbot, standalone RCS and per-weapon overrides
- mouse injection, `uinput` and the `input`/`uinput` group setup
- radar (web radar, relay server)
- chams / character models (`.glb` assets)
- sound ESP (audio assets, `libasound` dependency)
- unsafe features: no-flash, FOV changer, no-smoke, smoke color
- built-in update checker

The binary is read-only and has no network code. `max_distance` was added.

## Features

- Hotkey to toggle ESP
- Box (gap/full, color or health based)
- Skeleton (color or health based)
- Snaplines (color/health/distance, center or bottom anchor, head or feet target)
- Health bar and armor bar
- Head circle
- Visibility filter (all / visible only / invisible only), requires VPK parsing
- Range filter `max_distance` (`0` = unlimited)
- Show friendlies, chickens
- GUI: accent color, line width, FPS cap, font, per-config profiles

<br>

## Requirements

- Linux with X11 (XWayland works; the overlay is an X11 window)
- Rust (edition 2024, stable toolchain), only when building from source
- CS2 running natively or through Proton, as the same user as `hittawall`,
  neither as root
- `CAP_SYS_PTRACE` on the binary (see below)

`CAP_SYS_PTRACE` is required because reading another process' memory is gated by
`ptrace`. If `/proc/sys/kernel/yama/ptrace_scope` is `1` (the default on most
distros), only child processes can be traced, and CS2 is not a child of
`hittawall`.

Check it with:

```bash
cat /proc/sys/kernel/yama/ptrace_scope
```

`2` or `3` is stricter still and also needs the capability.

<br>

## Build

```bash
git clone <this fork> hittawall
cd hittawall
cargo build --release --bin hittawall
```

Binary: `target/release/hittawall`.

## Capability and run

`setcap` is stored on the file, so **every rebuild wipes it**. Re-apply it after
each `cargo build --release`:

```bash
sudo setcap cap_sys_ptrace+ep target/release/hittawall
./target/release/hittawall
```

If the capability is missing, the app keeps running but reports
`process-memory` / "Cannot access the game's memory".

`setup.sh` runs the `setcap` step and inserts the Hyprland `no_blur` rule for the
overlay window.

### Hyprland

Hyprland blurs the full-screen transparent overlay, which blurs the whole game.
Add a rule for the overlay window (title `hittawall_overlay`):

```lua
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })
```

Legacy `.conf` syntax:

```conf
windowrule = no_blur 1, match:title ^(hittawall_overlay)$
```

More desktop/window-manager notes: [docs/compatibility.md](docs/compatibility.md).

<br>

## Config

```
$XDG_CONFIG_HOME/hittawall/      (fallback: ~/.config/hittawall/)
├── hittawall.toml               app settings
├── hittawall.log                log
└── configs/                     named profiles
```

`max_distance` lives in `[player]`; `0` (or negative) means no limit.

<br>

## Known limitations

- The overlay needs a compositor that supports transparency, always-on-top and
  click-through. Without one it shows black, or steals clicks.
- Hyprland has weak X11 support; other window managers behave better.
- Gamescope reports the wrong resolution to the cheat; run without it.

<br>

## License

GPL-3.0-only. See [license](license).

`hittawall` is a modified version of
[avitran0/deadlocked](https://github.com/avitran0/deadlocked) by avitrano,
also GPL-3.0. Original copyright notices are kept, including the author line in
the GUI. Changes from the original are listed under
[What was removed](#what-was-removed): removed aimbot, triggerbot, RCS, mouse
injection, radar server, chams, sound ESP, memory writes and the update checker;
added `max_distance`; renamed the project to `hittawall`.

Because this is a modified version, it is **not** the original project. Do not
report bugs here to the upstream author.

<br>

## Disclaimer

Using this in CS2 violates the game's rules and can get your account banned,
including VAC/Overwatch bans and third-party bans on matchmaking platforms.
You run it at your own risk.
