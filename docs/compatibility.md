# Operating Systems

`hittawall` needs `CAP_SYS_PTRACE` to read CS2's memory. Instead of groups or
udev rules, set the capability on the binary:

```bash
sudo setcap cap_sys_ptrace+ep ./target/release/hittawall
```

This is wiped by every rebuild, so re-run it after `cargo build --release`.
`setup.sh` does it for you.

If it still reports `process-memory`, check `cat /proc/sys/kernel/yama/ptrace_scope`:
`1` needs the capability, `2`/`3` need it too and are stricter.

# Window Managers

## Hyprland

Hyprland blurs the transparent overlay, which blurs the game behind it. Add a
rule for the overlay window (title `hittawall_overlay`). `setup.sh` adds it
automatically for the Lua configuration format.

```lua
o.window({ title = "^(hittawall_overlay)$" }, { no_blur = true, no_shadow = true, no_anim = true })
```

Legacy `.conf` configuration (_deprecated as of Hyprland 0.55, but still
supported_):

```conf
windowrule = no_blur 1, match:title ^(hittawall_overlay)$
```

Hyprland has poor X11 support for the techniques this overlay uses, and may
require additional tweaks. Other window managers generally behave better.

## GNOME / KDE

Best support. KDE needs the compositor enabled (**Display and Monitor** →
**Compositor** → **Enable compositor on startup**); without it the overlay is
black.
