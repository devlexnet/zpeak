//! System and app Commands: volume, dark mode, locking and sleeping the screen, music playback,
//! browser tabs, Finder and Mail.
//!
//! Volume and the display use tools that need no permission. Apps are driven with AppleScript
//! through `osascript`; macOS asks once per app for Automation permission (Info.plist's
//! NSAppleEventsUsageDescription), and a refusal turns into a hint saying where to allow it.

use std::path::{Path, PathBuf};
use std::process::Command as Process;

use core_graphics::event::CGEventFlags;

/// One volume step, out of 100: about two of the keyboard's volume keys.
const VOLUME_STEP: u8 = 12;
/// The key code of Q, for Lock Screen (⌃⌘Q).
const KEY_Q: u16 = 12;
/// AppleScript's error when the user refused Automation for an app.
const NOT_ALLOWED: &str = "-1743";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Player {
    Music,
    Spotify,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Playback {
    Play,
    Pause,
    Next,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Browser {
    Safari,
    Chrome,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    VolumeUp,
    VolumeDown,
    Mute,
    DarkMode(bool),
    LockScreen,
    SleepDisplay,
    Media(Player, Playback),
    NewTab(Browser),
    FinderWindow,
    ShowInFinder(PathBuf),
    /// A new message in Mail, addressed when the Instruction named someone in Contacts.
    NewMail(Option<crate::contacts::Recipient>),
}

impl Player {
    fn app(self) -> &'static str {
        match self {
            Player::Music => "Music",
            Player::Spotify => "Spotify",
        }
    }
}

impl Browser {
    fn app(self) -> &'static str {
        match self {
            Browser::Safari => "Safari",
            Browser::Chrome => "Google Chrome",
        }
    }
}

impl Control {
    pub fn describe(&self) -> String {
        match self {
            Control::VolumeUp => "Turn the volume up".into(),
            Control::VolumeDown => "Turn the volume down".into(),
            Control::Mute => "Mute the sound".into(),
            Control::DarkMode(true) => "Turn dark mode on".into(),
            Control::DarkMode(false) => "Turn dark mode off".into(),
            Control::LockScreen => "Lock the screen".into(),
            Control::SleepDisplay => "Turn the display off".into(),
            Control::Media(player, Playback::Play) => format!("Play {}", player.app()),
            Control::Media(player, Playback::Pause) => format!("Pause {}", player.app()),
            Control::Media(player, Playback::Next) => format!("Skip to the next song in {}", player.app()),
            Control::NewTab(browser) => format!("Open a new {} tab", browser.app()),
            Control::FinderWindow => "Open a new Finder window".into(),
            Control::ShowInFinder(path) => format!("Show {} in Finder", name(path)),
            Control::NewMail(None) => "Start a new email in Mail".into(),
            Control::NewMail(Some(to)) => format!("Start a new email to {} ({})", to.name, to.address),
        }
    }

    pub fn doing(&self) -> String {
        match self {
            Control::VolumeUp => "Volume up".into(),
            Control::VolumeDown => "Volume down".into(),
            Control::Mute => "Muted".into(),
            Control::DarkMode(true) => "Dark mode on".into(),
            Control::DarkMode(false) => "Dark mode off".into(),
            Control::LockScreen => "Locking…".into(),
            Control::SleepDisplay => "Display off".into(),
            Control::Media(player, Playback::Play) => format!("Playing {}…", player.app()),
            Control::Media(player, Playback::Pause) => format!("Paused {}", player.app()),
            Control::Media(_, Playback::Next) => "Next song".into(),
            Control::NewTab(_) => "New tab".into(),
            Control::FinderWindow => "New Finder window".into(),
            Control::ShowInFinder(path) => format!("Showing {}…", name(path)),
            Control::NewMail(None) => "New email".into(),
            Control::NewMail(Some(to)) => format!("New email to {}", to.name),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Control::VolumeUp | Control::VolumeDown | Control::Mute => "volume",
            Control::DarkMode(_) => "dark mode",
            Control::LockScreen => "lock screen",
            Control::SleepDisplay => "sleep display",
            Control::Media(..) => "playback",
            Control::NewTab(_) => "new tab",
            Control::FinderWindow | Control::ShowInFinder(_) => "Finder",
            Control::NewMail(_) => "new email",
        }
    }

    /// Runs it and waits, so a refusal can be reported. Call off the Hotkey thread.
    pub fn run(&self) -> Result<(), String> {
        match self {
            Control::VolumeUp => script(&format!(
                "set volume without output muted\n\
                 set volume output volume ((output volume of (get volume settings)) + {VOLUME_STEP})"
            )),
            Control::VolumeDown => script(&format!(
                "set volume output volume ((output volume of (get volume settings)) - {VOLUME_STEP})"
            )),
            Control::Mute => script("set volume with output muted"),
            Control::DarkMode(on) => script(&format!(
                "tell application \"System Events\" to tell appearance preferences to set dark mode to {on}"
            ))
            .map_err(|e| allow(e, "System Events")),
            Control::LockScreen => crate::paste::press(
                KEY_Q,
                CGEventFlags::CGEventFlagControl | CGEventFlags::CGEventFlagCommand,
            ),
            Control::SleepDisplay => status(Process::new("/usr/bin/pmset").arg("displaysleepnow")),
            Control::Media(player, playback) => {
                let verb = match playback {
                    Playback::Play => "play",
                    Playback::Pause => "pause",
                    Playback::Next => "next track",
                };
                script(&format!("tell application \"{}\" to {verb}", player.app())).map_err(|e| allow(e, player.app()))
            }
            Control::NewTab(browser) => {
                let new = match browser {
                    Browser::Safari => "make new document",
                    Browser::Chrome => "make new window",
                };
                let tab = match browser {
                    Browser::Safari => "tell front window to set current tab to (make new tab)",
                    Browser::Chrome => "tell front window to make new tab",
                };
                script(&format!(
                    "tell application \"{app}\"\n activate\n if (count of windows) = 0 then\n  {new}\n \
                     else\n  {tab}\n end if\nend tell",
                    app = browser.app()
                ))
                .map_err(|e| allow(e, browser.app()))
            }
            Control::FinderWindow => {
                script("tell application \"Finder\"\n activate\n make new Finder window\nend tell")
                    .map_err(|e| allow(e, "Finder"))
            }
            Control::ShowInFinder(path) => status(Process::new("/usr/bin/open").arg("-R").arg(path)),
            Control::NewMail(to) => script(&new_mail(to.as_ref())).map_err(|e| allow(e, "Mail")),
        }
    }
}

/// Which players to offer for playback, best first: the one that is running, or both when
/// both are, so the Picker asks; Music when neither is.
pub fn players(running: impl Fn(&str) -> bool) -> Vec<Player> {
    match (running("Spotify"), running("Music")) {
        (true, false) => vec![Player::Spotify],
        (true, true) => vec![Player::Spotify, Player::Music],
        _ => vec![Player::Music],
    }
}

/// The browser for a new tab: the one in front, else one that is running, else Safari.
pub fn browser(frontmost: Option<&str>, running: impl Fn(&str) -> bool) -> Browser {
    match frontmost {
        Some("Google Chrome") => Browser::Chrome,
        Some("Safari") => Browser::Safari,
        _ if !running("Safari") && running("Google Chrome") => Browser::Chrome,
        _ => Browser::Safari,
    }
}

/// Which way a dark mode Instruction goes. The Decision Model knows it is about dark mode but
/// mixes up on and off, so the words decide: light, or dark with off, means off.
pub fn dark_wanted(instruction: &str) -> bool {
    let words: Vec<String> = instruction
        .split(|c: char| !c.is_alphanumeric() && c != '\'')
        .map(str::to_lowercase)
        .collect();
    let has = |w: &[&str]| words.iter().any(|x| w.contains(&x.as_str()));
    !(has(&["light", "bright"]) || has(&["off", "disable", "stop", "no", "don't", "without"]))
}

/// Whether an app with this exact process name is running.
pub fn running(app: &str) -> bool {
    Process::new("/usr/bin/pgrep")
        .arg("-xq")
        .arg(app)
        .status()
        .is_ok_and(|s| s.success())
}

/// The AppleScript for a new Mail message, with its To field filled when there is a recipient.
fn new_mail(to: Option<&crate::contacts::Recipient>) -> String {
    let recipient = to.map_or(String::new(), |to| {
        format!(
            "\n tell m to make new to recipient at end of to recipients with properties {{name:{}, address:{}}}",
            quoted(&to.name),
            quoted(&to.address)
        )
    });
    format!(
        "tell application \"Mail\"\n activate\n set m to make new outgoing message with properties {{visible:true}}{recipient}\nend tell"
    )
}

/// `text` as an AppleScript string literal.
fn quoted(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

fn script(source: &str) -> Result<(), String> {
    let out = Process::new("/usr/bin/osascript")
        .arg("-e")
        .arg(source)
        .output()
        .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

fn status(process: &mut Process) -> Result<(), String> {
    match process.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("exited with {s}")),
        Err(e) => Err(e.to_string()),
    }
}

/// Turns a refused Automation permission into what to do about it.
fn allow(error: String, app: &str) -> String {
    if error.contains(NOT_ALLOWED) {
        format!("Allow Zpeak to control {app} in System Settings → Privacy & Security → Automation")
    } else {
        log::warn!("AppleScript for {app} failed");
        format!("{app} didn't respond")
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_new_mail_fills_the_to_field_with_a_quoted_recipient() {
        let to = crate::contacts::Recipient {
            name: "Anna \"Ace\" Berg".into(),
            address: "anna@example.com".into(),
        };
        let script = super::new_mail(Some(&to));
        assert!(
            script.contains(r#"{name:"Anna \"Ace\" Berg", address:"anna@example.com"}"#),
            "{script}"
        );
        assert!(!super::new_mail(None).contains("recipient"));
    }

    use super::*;

    #[test]
    fn the_running_player_is_offered_first() {
        assert_eq!(players(|a| a == "Spotify"), [Player::Spotify]);
        assert_eq!(players(|_| true), [Player::Spotify, Player::Music]);
        assert_eq!(players(|a| a == "Music"), [Player::Music]);
        assert_eq!(players(|_| false), [Player::Music]);
    }

    #[test]
    fn the_browser_in_front_gets_the_tab() {
        assert_eq!(browser(Some("Google Chrome"), |_| true), Browser::Chrome);
        assert_eq!(browser(Some("Slack"), |a| a == "Google Chrome"), Browser::Chrome);
        assert_eq!(browser(Some("Slack"), |_| true), Browser::Safari);
        assert_eq!(browser(None, |_| false), Browser::Safari);
    }

    #[test]
    fn dark_mode_goes_the_way_the_words_say() {
        assert!(dark_wanted("switch to dark mode"));
        assert!(dark_wanted("make everything dark"));
        assert!(!dark_wanted("go back to light mode"));
        assert!(!dark_wanted("turn dark mode off"));
        assert!(!dark_wanted("no more dark mode"));
    }

    #[test]
    fn a_refusal_says_where_to_allow_it() {
        let refused = "execution error: Not authorized to send Apple events to Music. (-1743)".to_string();
        assert!(allow(refused, "Music").contains("Privacy & Security → Automation"));
    }
}
