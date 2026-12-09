use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use utils::info;

pub const OUR_CLASS: &str = "hittawall";
pub const STEAL_WINDOW: Duration = Duration::from_millis(300);

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveWindow {
    pub address: String,
    pub class: String,
}

/// `None` when Hyprland has no active window (`{}`) or the output is unusable.
pub fn parse_active_window(json: &str) -> Option<ActiveWindow> {
    Some(ActiveWindow {
        address: field(json, "\"address\"")?,
        class: field(json, "\"class\"")?,
    })
}

/// Value of the first `"<key>": "..."` pair, without pulling in a JSON crate.
fn field(json: &str, key: &str) -> Option<String> {
    let rest = json.get(json.find(key)? + key.len()..)?;
    let rest = rest.get(rest.find(':')? + 1..)?.trim_start();
    let rest = rest.strip_prefix('"')?;
    Some(rest.get(..rest.find('"')?)?.to_owned())
}

pub fn should_restore(previous: Option<&ActiveWindow>, current: Option<&ActiveWindow>) -> bool {
    match (previous, current) {
        (Some(previous), Some(current)) => {
            previous.class != OUR_CLASS && current.class == OUR_CLASS
        }
        _ => false,
    }
}

/// `true` when `Focused(true)` arrived while our window was mapping, not from a
/// user alt-tab.
pub fn stolen_focus(focused_at: Option<Instant>, created_at: Instant) -> bool {
    focused_at.is_some_and(|focused_at| focused_at.duration_since(created_at) <= STEAL_WINDOW)
}

/// The active window right now. `None` when `hyprctl` is missing or there is no
/// Hyprland session.
pub fn capture() -> Option<ActiveWindow> {
    let output = Command::new("hyprctl")
        .args(["activewindow", "-j"])
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    parse_active_window(&String::from_utf8_lossy(&output.stdout))
}

/// Give the keyboard back. Does not block the event loop, does not tell the user.
///
/// `hyprctl dispatch focuswindow` is a Lua shorthand here and rejects the legacy
/// argument form ("dispatch in lua is a shorthand for hl.dispatch"), so this uses
/// `eval` with the Lua call instead.
pub fn restore(previous: &ActiveWindow) {
    let previous = previous.clone();
    let code = format!(
        "hl.dispatch(hl.dsp.focus({{ window = \"address:{}\" }}))",
        previous.address
    );
    let spawned = Command::new("hyprctl")
        .args(["eval", code.as_str()])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    // reaped off the event loop: hyprctl answers in milliseconds, but we do not
    // want a blocking wait in the frame loop either way
    std::thread::spawn(
        move || match spawned.map(|child| child.wait_with_output()) {
            Ok(Ok(output)) if output.status.success() && output.stderr.is_empty() => {
                info!("returned focus to {}", previous.class)
            }
            Ok(Ok(output)) => info!(
                "could not return focus to {}: {}",
                previous.class,
                String::from_utf8_lossy(&output.stderr).trim()
            ),
            Ok(Err(err)) => info!("could not return focus to {}: {err}", previous.class),
            Err(err) => info!("could not return focus: {err}"),
        },
    );
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::{ActiveWindow, OUR_CLASS, parse_active_window, should_restore, stolen_focus};

    /// trimmed down from a real `hyprctl activewindow -j` output
    const REAL: &str = r#"{"address": "0x559efae86f80", "class": "Alacritty",
    "title": "x", "initialClass": "Alacritty", "xwayland": false}"#;

    fn window(class: &str) -> ActiveWindow {
        ActiveWindow {
            address: "0x559efae86f80".to_owned(),
            class: class.to_owned(),
        }
    }

    #[test]
    fn parses_address_and_class_from_real_output() {
        let parsed = parse_active_window(REAL).expect("must parse");
        assert_eq!(parsed.address, "0x559efae86f80");
        assert_eq!(parsed.class, "Alacritty", "must not pick up initialClass");
    }

    #[test]
    fn parses_nothing_when_no_window_is_active() {
        assert_eq!(parse_active_window("{}"), None);
        assert_eq!(parse_active_window(""), None);
        assert_eq!(parse_active_window("garbage"), None);
        assert_eq!(parse_active_window(r#"{"class": "x"}"#), None, "no address");
    }

    #[test]
    fn restores_only_when_focus_was_stolen_from_another_window() {
        let ours = window(OUR_CLASS);
        let theirs = window("Alacritty");
        assert!(should_restore(Some(&theirs), Some(&ours)));
        assert!(
            !should_restore(Some(&theirs), Some(&theirs)),
            "focus was not stolen"
        );
        assert!(
            !should_restore(Some(&ours), Some(&ours)),
            "was ours already"
        );
        assert!(
            !should_restore(None, Some(&ours)),
            "we do not know who had it"
        );
        assert!(!should_restore(Some(&theirs), None), "cannot read current");
    }

    #[test]
    fn focus_within_the_steal_window_counts_as_stolen() {
        let created = Instant::now();
        assert!(stolen_focus(Some(created), created));
        assert!(stolen_focus(
            Some(created + Duration::from_millis(299)),
            created
        ));
        assert!(
            !stolen_focus(Some(created + Duration::from_millis(301)), created),
            "late focus means the user alt-tabbed"
        );
        assert!(!stolen_focus(None, created), "no Focused event seen");
    }
}
