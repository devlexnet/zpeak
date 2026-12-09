//! Commands: what an Instruction can do once the Decision Model has picked the operation.
//! This slice covers Open (apps, files and folders, websites, web searches) and Run (the user's
//! Shortcuts). The target is cut from the Instruction by rules and matched against what is on
//! the Mac.

use std::path::{Path, PathBuf};
use std::process::Command as Process;
use std::sync::RwLock;
use std::time::SystemTime;

use crate::control::Control;
use crate::decision::find_word;

/// Where apps live. Folders inside them (such as Utilities) are searched one level down.
const APP_DIRS: &[&str] = &["/Applications", "/System/Applications"];
/// Finder lives apart from the other apps.
const FINDER: &str = "/System/Library/CoreServices/Finder.app";
/// Folders that hold build output and dependencies, never what someone asks to open.
const BUILD_FOLDERS: &[&str] = &[
    "node_modules",
    "target",
    "build",
    "dist",
    "__pycache__",
    "DerivedData",
    "vendor",
];
const SEARCH_URL: &str = "https://duckduckgo.com/?q=";
/// Words that ask for something rather than name it, dropped from the front of a target.
const ASKING: &[&str] = &[
    "please",
    "can",
    "could",
    "would",
    "will",
    "you",
    "i",
    "want",
    "to",
    "need",
    "like",
    "let's",
    "let",
    "me",
    "go",
    "open",
    "opening",
    "launch",
    "start",
    "run",
    "do",
    "bring",
    "up",
    "pull",
    "show",
    "get",
    "switch",
    "over",
    "take",
    "fire",
    "the",
    "my",
    "a",
    "an",
    "app",
    "application",
    "for",
    "on",
    "in",
    "into",
    "at",
    "look",
    "search",
    "google",
    "find",
    "web",
    "internet",
    "online",
    "browse",
    "visit",
    "navigate",
    "shortcut",
    "folder",
    "file",
    "document",
    "site",
    "website",
    "page",
    "now",
    "quickly",
    "going",
    "some",
    "and",
];

#[derive(Clone, Debug, PartialEq)]
pub struct App {
    pub name: String,
    pub path: PathBuf,
}

/// What an Instruction resolves to: one thing Zpeak can do, ready to ask about and run.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    OpenApp(App),
    OpenPath(PathBuf),
    OpenUrl(String),
    Search(String),
    RunShortcut(String),
    /// System and app Commands (`control.rs`).
    Control(Control),
    /// Types a snippet from one of the user's own Commands where the cursor is.
    Type(String),
}

impl Action {
    /// What the Listening Indicator asks: "Open Safari?" without the question mark.
    pub fn describe(&self) -> String {
        match self {
            Action::OpenApp(app) => format!("Open {}", app.name),
            Action::OpenPath(path) => match path.parent().and_then(Path::file_name) {
                Some(parent) => format!("Open {} in {}", display_name(path), parent.to_string_lossy()),
                None => format!("Open {}", display_name(path)),
            },
            Action::OpenUrl(url) => format!("Open {}", url.trim_start_matches("https://")),
            Action::Search(query) => format!("Search the web for “{query}”"),
            Action::RunShortcut(name) => format!("Run the {name} Shortcut"),
            Action::Control(c) => c.describe(),
            Action::Type(text) => format!("Type “{}”", preview(text)),
        }
    }

    /// What the Listening Indicator says once it runs.
    pub fn doing(&self) -> String {
        match self {
            Action::OpenApp(app) => format!("Opening {}…", app.name),
            Action::OpenPath(path) => format!("Opening {}…", display_name(path)),
            Action::OpenUrl(url) => format!("Opening {}…", url.trim_start_matches("https://")),
            Action::Search(query) => format!("Searching for “{query}”…"),
            Action::RunShortcut(name) => format!("Running {}…", name),
            Action::Control(c) => c.doing(),
            Action::Type(_) => "Typed".into(),
        }
    }

    /// The kind of operation, for the log; never the target, which can be private.
    pub fn kind(&self) -> &'static str {
        match self {
            Action::OpenApp(_) => "open app",
            Action::OpenPath(_) => "open file",
            Action::OpenUrl(_) => "open website",
            Action::Search(_) => "web search",
            Action::RunShortcut(_) => "run Shortcut",
            Action::Control(c) => c.kind(),
            Action::Type(_) => "type snippet",
        }
    }

    pub fn run(&self) -> Result<(), String> {
        let mut process = match self {
            Action::OpenApp(app) => open(&[app.path.as_os_str()]),
            Action::OpenPath(path) => open(&[path.as_os_str()]),
            Action::OpenUrl(url) => open(&[url.as_ref()]),
            Action::Search(query) => {
                let url = format!("{SEARCH_URL}{}", encode(query));
                open(&[url.as_ref()])
            }
            Action::RunShortcut(name) => {
                let mut p = Process::new("/usr/bin/shortcuts");
                p.arg("run").arg(name);
                p
            }
            Action::Control(c) => return c.run(),
            Action::Type(text) => return crate::paste::type_text(text),
        };
        // Shortcuts can take a while; only a failure to start is reported.
        process
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Couldn't {}: {e}", self.describe().to_lowercase()))
    }
}

/// The start of a snippet, on one line, for the question.
fn preview(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    match line.char_indices().nth(40) {
        Some((at, _)) => format!("{}…", &line[..at]),
        None => line,
    }
}

fn open(args: &[&std::ffi::OsStr]) -> Process {
    let mut p = Process::new("/usr/bin/open");
    p.args(args);
    p
}

/// The installed apps and the user's Shortcuts. Apps are listed on every Instruction (a few
/// milliseconds); Shortcuts are read at launch and after each Instruction, as `shortcuts list`
/// is slower.
#[derive(Default)]
pub struct Catalog {
    shortcuts: RwLock<Vec<String>>,
}

impl Catalog {
    pub fn apps(&self) -> Vec<App> {
        let mut apps = installed_apps(APP_DIRS.iter().map(PathBuf::from).chain(home_apps()));
        apps.push(App {
            name: "Finder".into(),
            path: FINDER.into(),
        });
        apps
    }

    pub fn shortcuts(&self) -> Vec<String> {
        self.shortcuts.read().unwrap().clone()
    }

    pub fn refresh_shortcuts(&self) {
        let listed = Process::new("/usr/bin/shortcuts").arg("list").output();
        match listed {
            Ok(out) if out.status.success() => {
                let names = String::from_utf8_lossy(&out.stdout)
                    .lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(String::from)
                    .collect();
                *self.shortcuts.write().unwrap() = names;
            }
            Ok(out) => log::warn!("shortcuts list failed: {}", out.status),
            Err(err) => log::warn!("shortcuts list failed: {err}"),
        }
    }
}

fn home_apps() -> Option<PathBuf> {
    std::env::var_os("HOME").map(|h| Path::new(&h).join("Applications"))
}

fn installed_apps(dirs: impl Iterator<Item = PathBuf>) -> Vec<App> {
    let mut apps: Vec<App> = Vec::new();
    let mut add = |path: PathBuf| {
        let name = path.file_stem().map(|s| s.to_string_lossy().into_owned());
        if let Some(name) = name.filter(|n| !apps.iter().any(|a| &a.name == n)) {
            apps.push(App { name, path });
        }
    };
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if is_app(&path) {
                add(path);
            } else if path.is_dir() {
                for inner in std::fs::read_dir(&path).into_iter().flatten().flatten() {
                    if is_app(&inner.path()) {
                        add(inner.path());
                    }
                }
            }
        }
    }
    apps
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|e| e == "app")
}

/// Who a Mail Instruction writes to: the words after "to" ("new email to Anna Berg"), or after
/// "email" used as a verb ("email Bob"), up to what the email is about. None without a name.
pub fn recipient(instruction: &str) -> Option<String> {
    const MAIL: &[&str] = &["email", "e-mail", "mail", "message"];
    const NOT_A_NAME: &[&str] = &["a", "an", "the", "new", "to", "message", "in", "please", "now", "me"];
    const ENDS: &[&str] = &[
        "about",
        "saying",
        "that",
        "with",
        "regarding",
        "re",
        "and",
        "telling",
        "asking",
        "in",
        "on",
        "for",
        "please",
        "now",
    ];
    let words: Vec<&str> = instruction
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, ',' | '.' | '?' | '!' | '"' | '“' | '”' | ':')))
        .filter(|w| !w.is_empty())
        .collect();
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let mail = lower.iter().position(|w| MAIL.contains(&w.as_str()))?;
    let start = match lower[mail + 1..].iter().position(|w| w == "to") {
        Some(to) => mail + 1 + to + 1,
        // "email Bob": the verb, straight before a name.
        None if lower.get(mail + 1).is_some_and(|w| !NOT_A_NAME.contains(&w.as_str())) => mail + 1,
        None => return None,
    };
    let name: Vec<&str> = words[start..]
        .iter()
        .zip(&lower[start..])
        .take_while(|(_, l)| !ENDS.contains(&l.as_str()))
        .map(|(w, _)| *w)
        .collect();
    (!name.is_empty()).then(|| name.join(" "))
}

/// The words of an Instruction that name its target: "can you open the Downloads folder"
/// gives "Downloads".
pub fn target_words(instruction: &str) -> String {
    let words: Vec<&str> = instruction
        .split_whitespace()
        .map(|w| w.trim_matches(|c: char| matches!(c, ',' | '.' | '?' | '!' | '"' | '“' | '”')))
        .filter(|w| !w.is_empty())
        .collect();
    let start = words
        .iter()
        .position(|w| !ASKING.contains(&w.to_lowercase().as_str()))
        .unwrap_or(words.len());
    let mut rest = &words[start..];
    while let Some((last, init)) = rest.split_last() {
        if [
            "please", "now", "app", "folder", "file", "shortcut", "website", "site", "for", "me",
        ]
        .contains(&last.to_lowercase().as_str())
        {
            rest = init;
        } else {
            break;
        }
    }
    rest.join(" ")
}

/// The apps an Instruction names, best first: names written in it (the hint's own rule),
/// then near spellings of its target words.
pub fn find_apps(instruction: &str, apps: &[App]) -> Vec<App> {
    let mut named: Vec<(usize, &App)> = apps
        .iter()
        .filter_map(|a| find_word(instruction, &a.name).map(|at| (at, a)))
        .collect();
    // Longest first, so "Microsoft Word" beats "Word"; then where it appears.
    named.sort_by_key(|(at, a)| (std::cmp::Reverse(a.name.len()), *at));
    let mut found: Vec<App> = named.into_iter().map(|(_, a)| a.clone()).collect();
    if found.is_empty() {
        found = near(&target_words(instruction), apps.iter().map(|a| (a.name.as_str(), a)))
            .into_iter()
            .cloned()
            .collect();
    }
    found.truncate(3);
    found
}

pub fn find_shortcuts(instruction: &str, shortcuts: &[String]) -> Vec<String> {
    let mut named: Vec<&String> = shortcuts
        .iter()
        .filter(|s| find_word(instruction, s).is_some())
        .collect();
    named.sort_by_key(|s| std::cmp::Reverse(s.len()));
    let mut found: Vec<String> = named.into_iter().cloned().collect();
    if found.is_empty() {
        found = near(&target_words(instruction), shortcuts.iter().map(|s| (s.as_str(), s)))
            .into_iter()
            .cloned()
            .collect();
    }
    found.truncate(3);
    found
}

/// Names within a small edit distance of `words`, closest first.
fn near<'a, T>(words: &str, names: impl Iterator<Item = (&'a str, &'a T)>) -> Vec<&'a T> {
    let words = words.to_lowercase();
    if words.chars().count() < 3 {
        return Vec::new();
    }
    let mut close: Vec<(usize, &T)> = names
        .filter_map(|(name, item)| {
            let d = distance(&words, &name.to_lowercase());
            let allowed = (name.chars().count() / 4).clamp(1, 3);
            (d <= allowed).then_some((d, item))
        })
        .collect();
    close.sort_by_key(|(d, _)| *d);
    close.into_iter().map(|(_, item)| item).collect()
}

fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut prev = row[0];
        row[0] = i + 1;
        for j in 0..b.len() {
            let cur = row[j + 1];
            row[j + 1] = (prev + usize::from(ca != b[j])).min(row[j] + 1).min(cur + 1);
            prev = cur;
        }
    }
    row[b.len()]
}

/// Folders everyone has, by the names people say.
fn known_folder(words: &str) -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    let w = words.to_lowercase();
    let name = match w.trim_end_matches(" folder") {
        "downloads" | "download" => "Downloads",
        "documents" | "docs" => "Documents",
        "desktop" => "Desktop",
        "pictures" => "Pictures",
        "movies" | "videos" => "Movies",
        "music folder" => "Music",
        "home" | "home folder" => return Some(home),
        _ => return None,
    };
    Some(home.join(name))
}

/// Files the user has opened, or failing that folders, in their home whose names hold the most
/// target words, shallowest and then newest first: "the budget spreadsheet" finds
/// "Budget 2026.numbers". Spotlight's last-used date keeps out the build output and caches
/// that fill a home folder but that nobody means.
pub fn find_files(instruction: &str) -> Vec<PathBuf> {
    let words = target_words(instruction);
    if let Some(folder) = known_folder(&words) {
        return vec![folder];
    }
    let terms: Vec<String> = words
        .split_whitespace()
        .filter(|w| w.chars().count() > 2)
        .map(|w| w.replace(['"', '\\', '*'], "").to_lowercase())
        .collect();
    let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
        return Vec::new();
    };
    if terms.is_empty() {
        return Vec::new();
    }
    let names = terms
        .iter()
        .map(|t| format!("kMDItemFSName == \"*{t}*\"cd"))
        .collect::<Vec<_>>()
        .join(" || ");
    let (opened, folders) = (
        "kMDItemLastUsedDate == \"*\"",
        "kMDItemContentType == \"public.folder\"",
    );
    let order = if find_word(instruction, "folder").is_some() {
        [folders, opened]
    } else {
        [opened, folders]
    };
    for kind in order {
        let found = spotlight(&home, &format!("({names}) && {kind}"), &terms);
        if !found.is_empty() {
            return found;
        }
    }
    Vec::new()
}

fn spotlight(home: &Path, query: &str, terms: &[String]) -> Vec<PathBuf> {
    let Ok(out) = Process::new("/usr/bin/mdfind")
        .arg("-onlyin")
        .arg(home)
        .arg(query)
        .output()
    else {
        return Vec::new();
    };
    let found: Vec<(usize, SystemTime, PathBuf)> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .take(5000)
        .map(PathBuf::from)
        // People mean their own files: nothing hidden, in Library, or inside an app or package.
        .filter(|p| {
            !p.starts_with(home.join("Library"))
                && !p.components().any(|c| {
                    let c = c.as_os_str().to_string_lossy();
                    c.starts_with('.')
                        || BUILD_FOLDERS.contains(&c.as_ref())
                        || c.ends_with(".app") && !p.ends_with(&*c)
                })
        })
        .filter_map(|p| {
            let name = p.file_name()?.to_string_lossy().to_lowercase();
            let matched = terms.iter().filter(|t| name.contains(t.as_str())).count();
            Some((matched, std::fs::metadata(&p).and_then(|m| m.modified()).ok()?, p))
        })
        .collect();
    let best = found.iter().map(|(m, ..)| *m).max().unwrap_or(0);
    let mut paths: Vec<_> = found.into_iter().filter(|(m, ..)| *m == best && best > 0).collect();
    // Shallower first, as deep folders are mostly inside projects; then most recently changed.
    paths.sort_by_key(|(_, changed, p)| (p.components().count(), std::cmp::Reverse(*changed)));
    paths.into_iter().take(3).map(|(.., p)| p).collect()
}

/// "youtube" → https://youtube.com, "github dot com" → https://github.com.
pub fn website(instruction: &str) -> Option<String> {
    let words = target_words(instruction).to_lowercase().replace(" dot ", ".");
    let host: String = words.chars().filter(|c| !c.is_whitespace()).collect();
    let host = host
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_matches('.');
    if host.is_empty() || !host.chars().all(|c| c.is_alphanumeric() || "-./".contains(c)) {
        return None;
    }
    Some(if host.contains('.') {
        format!("https://{host}")
    } else {
        format!("https://{host}.com")
    })
}

/// The words to search for: "look up the population of Iceland" → "the population of Iceland".
pub fn search_query(instruction: &str) -> Option<String> {
    let lower = instruction.to_lowercase();
    let lead = [
        "search the web for",
        "search the internet for",
        "search online for",
        "search for",
        "look up",
        "google",
        "search",
        "find out",
        "find",
    ];
    let query = lead
        .iter()
        // Lowercasing can change byte offsets outside ASCII; then the query comes out lowercased.
        .find_map(|l| {
            let source = if lower.len() == instruction.len() {
                instruction
            } else {
                lower.as_str()
            };
            find_word(&lower, l).map(|at| &source[at + l.len()..])
        })
        .unwrap_or(instruction)
        .trim()
        .trim_end_matches([',', '.', '?', '!'])
        .trim();
    let query = query.strip_suffix(", search it").unwrap_or(query).trim();
    (!query.is_empty()).then(|| query.to_string())
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned())
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    #[test]
    fn finds_who_an_email_is_to() {
        assert_eq!(recipient("new email to Anna").as_deref(), Some("Anna"));
        assert_eq!(
            recipient("write an email to John Smith please").as_deref(),
            Some("John Smith")
        );
        assert_eq!(recipient("send a mail to Sarah about lunch").as_deref(), Some("Sarah"));
        assert_eq!(
            recipient("compose email to Kari Nordmann saying hi").as_deref(),
            Some("Kari Nordmann")
        );
        assert_eq!(recipient("Email Bob.").as_deref(), Some("Bob"));
        assert_eq!(recipient("new message to mom").as_deref(), Some("mom"));
    }

    #[test]
    fn an_email_to_nobody_has_no_recipient() {
        assert_eq!(recipient("start a new email"), None);
        assert_eq!(recipient("open a new email in Mail"), None);
        assert_eq!(recipient("email"), None);
        assert_eq!(recipient("write a new email please"), None);
    }

    use super::*;

    fn app(name: &str) -> App {
        App {
            name: name.into(),
            path: PathBuf::from(format!("/Applications/{name}.app")),
        }
    }

    #[test]
    fn target_words_drop_the_asking() {
        assert_eq!(target_words("can you open the Downloads folder"), "Downloads");
        assert_eq!(target_words("bring up Slack please"), "Slack");
        assert_eq!(target_words("I want to look at my photos"), "photos");
        assert_eq!(target_words("run my Morning Routine shortcut"), "Morning Routine");
    }

    #[test]
    fn named_apps_win_longest_first() {
        let apps = [app("Word"), app("Microsoft Word"), app("Safari")];
        assert_eq!(find_apps("open Microsoft Word", &apps)[0].name, "Microsoft Word");
        assert_eq!(find_apps("switch to safari", &apps)[0].name, "Safari");
    }

    #[test]
    fn near_spellings_are_offered() {
        let apps = [app("Figma"), app("Safari"), app("Notes")];
        assert_eq!(find_apps("open Figmo", &apps), vec![app("Figma")]);
        assert!(find_apps("open the fridge", &apps).is_empty());
    }

    #[test]
    fn websites_and_searches() {
        assert_eq!(website("take me to youtube").as_deref(), Some("https://youtube.com"));
        assert_eq!(website("open github dot com").as_deref(), Some("https://github.com"));
        assert_eq!(
            search_query("look up the population of Iceland").as_deref(),
            Some("the population of Iceland")
        );
        assert_eq!(
            search_query("google how long to boil an egg").as_deref(),
            Some("how long to boil an egg")
        );
        assert_eq!(encode("a b&c"), "a+b%26c");
    }

    #[test]
    fn edit_distance() {
        assert_eq!(distance("figmo", "figma"), 1);
        assert_eq!(distance("", "abc"), 3);
        assert_eq!(distance("kitten", "sitting"), 3);
    }
}
