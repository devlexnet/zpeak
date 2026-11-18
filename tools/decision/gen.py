"""Generate labelled Instructions (the text after the Wake Word) for the Laya spike.

Two questions, as Zpeak would ask them:
  group:     which kind of Instruction (open, run, system, media, browser, finder, mail, translate, none)
  operation: which operation inside that group
Training and check sets use one pool of phrasings; the test set uses phrasings never seen in
training, plus hand-written Instructions (hand.jsonl), so the score measures generalisation.
"""
import json
import random
import re

random.seed(7)

APPS = ["Safari", "Mail", "Notes", "Calendar", "Messages", "Music", "Spotify", "Slack", "Figma",
        "Visual Studio Code", "Ghostty", "Finder", "System Settings", "Photos", "Preview", "Chrome",
        "Firefox", "Zoom", "Xcode", "Terminal", "Pages", "Numbers", "Keynote", "Obsidian", "Discord",
        "WhatsApp", "Reminders", "Maps", "Activity Monitor", "1Password", "Arc", "Linear", "Notion"]
FILES = ["the budget spreadsheet", "my resume", "the project plan", "invoice March", "the README",
         "the tax return pdf", "my Downloads folder", "the Documents folder", "the zpeak folder",
         "the meeting notes", "the photo from yesterday", "the contract draft", "my desktop folder"]
SITES = ["github dot com", "youtube", "the BBC website", "hacker news", "gmail", "google drive",
         "reddit", "wikipedia", "my bank's website", "netflix", "the weather site", "linkedin"]
QUERIES = ["best pizza near me", "how tall is mount everest", "rust async traits", "weather tomorrow",
           "flights to Oslo", "what is a decision model", "tauri global shortcut", "cheap headphones",
           "the score of last night's game", "how to boil an egg", "norwegian word for butterfly"]
SHORTCUTS = ["Morning Routine", "Focus Mode", "Log Water", "Start Timer", "Send ETA", "Home Lights Off",
             "Do Not Disturb", "Resize Images", "Standup Notes", "Play Lo-fi"]
LANGS = ["Spanish", "French", "Italian", "Portuguese", "English"]
SENTENCES = ["see you on Friday", "thanks for your help", "the meeting moved to three o'clock",
             "where is the train station", "I'll be ten minutes late", "happy birthday",
             "can you send me the file", "the build is broken again"]

# Apps whose names are everyday words, as found on real Macs. Training puts them in ordinary
# sentences (with the runtime hint) so a name alone never means "open".
WORD_APPS = ["Weather", "News", "Home", "Books", "Clock", "Photos", "Notes", "Music", "Mail", "Calendar",
             "Phone", "Stocks", "Podcasts", "Preview", "Shortcuts", "Passwords", "Tips", "Journal", "Games",
             "Console", "Dictionary", "Calculator", "Chess", "TV", "Terminal", "Paper", "Messages",
             "Reminders", "Camera", "Keynote", "Pages", "Numbers", "Maps", "Contacts", "Freeform", "Stickies"]
# Ordinary sentences around a word; none of these wordings appear in the test sets.
NONE_TEMPLATES = ["the {x} was great yesterday", "I really like {x}", "my sister talks about {x} a lot",
                  "{x} costs too much these days", "we argued about {x} at dinner", "is {x} any good",
                  "there was something about {x} on the radio", "I'm tired of {x}", "{x} again, seriously",
                  "she sent me {x} from her trip", "the {x} thing is confusing", "remember the {x} last summer"]
SYSTEM_WORD_NONE = ["the volume knob on my amp is broken", "volume two of the book is out",
                    "the dark side of the moon is my favourite album", "dark chocolate makes me happy",
                    "the lock on the bike is rusty", "I locked myself out yesterday",
                    "the display at the shop was beautiful", "she was on display all night",
                    "mute swans are pretty", "the play was too long", "next time we go by train",
                    "skip the small talk", "the tab came to forty euros", "mail me when you land",
                    "the search took hours", "translation of the book is excellent",
                    "the shortcut through the park is closed", "I opened up to my friend"]

# (group, operation, train phrasings, test phrasings). {x} is the slot.
OPS = [
    ("open", "open_app", APPS,
     ["open {x}", "launch {x}", "start {x}", "bring up {x}", "fire up {x}", "can you open {x}",
      "please open {x}", "switch to {x}", "I need {x}"],
     ["get {x} up", "open up {x} for me", "go to the {x} app", "let's use {x}", "{x} please"]),
    ("open", "open_file", FILES,
     ["open {x}", "show me {x}", "find {x}", "pull up {x}", "open the file {x}", "where is {x}"],
     ["I want to look at {x}", "can you find {x} for me", "bring {x} up"]),
    ("open", "open_website", SITES,
     ["go to {x}", "open {x}", "take me to {x}", "visit {x}", "load {x}", "open the website {x}"],
     ["browse to {x}", "navigate to {x}", "I want to see {x}"]),
    ("open", "web_search", QUERIES,
     ["search for {x}", "google {x}", "look up {x}", "search the web for {x}", "find out {x}"],
     ["what does the internet say about {x}", "do a search on {x}", "search {x}"]),
    ("run", "run_shortcut", SHORTCUTS,
     ["run {x}", "run the shortcut {x}", "start the {x} shortcut", "do {x}", "trigger {x}"],
     ["kick off {x}", "execute {x}", "use my {x} shortcut"]),
    ("system", "volume_up", [""],
     ["turn it up", "volume up", "louder", "turn the volume up", "raise the volume", "make it louder"],
     ["crank it up", "I can't hear it, more volume", "increase the sound"]),
    ("system", "volume_down", [""],
     ["turn it down", "volume down", "quieter", "lower the volume", "turn the volume down", "softer"],
     ["too loud", "bring the sound down", "decrease the volume"]),
    ("system", "mute", [""],
     ["mute", "mute the sound", "silence", "turn the sound off", "mute the volume"],
     ["kill the sound", "no sound please", "shut the audio off"]),
    ("system", "dark_mode_on", [""],
     ["dark mode on", "turn on dark mode", "switch to dark mode", "go dark", "enable dark mode"],
     ["make the screen dark", "use the dark theme", "night mode"]),
    ("system", "dark_mode_off", [""],
     ["dark mode off", "turn off dark mode", "switch to light mode", "light mode", "disable dark mode"],
     ["use the light theme", "make it bright again", "back to light"]),
    ("system", "lock_screen", [""],
     ["lock the screen", "lock my mac", "lock", "lock the computer", "lock it"],
     ["secure the mac", "I'm leaving, lock up", "screen lock"]),
    ("system", "sleep_display", [""],
     ["turn off the display", "sleep the display", "screen off", "turn off the screen", "display sleep"],
     ["blank the screen", "put the monitor to sleep", "switch the screen off"]),
    ("media", "media_play", ["", "music", "Spotify", "the song"],
     ["play", "play {x}", "resume", "resume {x}", "start the music", "continue playing"],
     ["unpause", "keep playing {x}", "music on"]),
    ("media", "media_pause", ["", "music", "Spotify", "the song"],
     ["pause", "pause {x}", "stop the music", "stop {x}", "hold the music"],
     ["music off", "freeze {x}", "quiet the music for a sec"]),
    ("media", "media_next", ["", "song", "track"],
     ["next", "next {x}", "skip", "skip this {x}", "play the next {x}"],
     ["I don't like this {x}", "change the {x}", "move on to the next one"]),
    ("browser", "new_tab", ["", "Safari", "Chrome"],
     ["new tab", "open a new tab", "new tab in {x}", "open a new {x} tab"],
     ["give me another tab", "fresh tab in {x}", "add a tab"]),
    ("finder", "finder_new_window", [""],
     ["new finder window", "open a finder window", "new window in finder"],
     ["give me a finder window", "another finder window"]),
    ("finder", "finder_show_file", FILES,
     ["show {x} in finder", "reveal {x}", "where is {x} in finder"],
     ["locate {x} in finder", "point me to {x} in finder"]),
    ("mail", "mail_new", ["", "to Anna", "to my boss", "to the team"],
     ["new email", "new email {x}", "write an email {x}", "compose a message {x}", "start an email {x}"],
     ["draft a mail {x}", "I want to email {x}", "new mail {x}"]),
    ("translate", "translate", [f"{l}|{s}" for l in LANGS for s in SENTENCES],
     ["translate to {l}: {s}", "translate {s} to {l}", "in {l}: {s}", "say {s} in {l}",
      "translate into {l} {s}"],
     ["how do you say {s} in {l}", "{s}, in {l} please", "{l} translation: {s}"]),
    ("none", "none", [t.format(x=w) for t in NONE_TEMPLATES for w in WORD_APPS] + SYSTEM_WORD_NONE, ["{x}"], []),
    ("none", "none", ["what time is it", "how are you", "I think we should meet tomorrow",
                      "remind me what we discussed", "tell me a joke", "this is a test",
                      "the quick brown fox", "um never mind", "what's the capital of France",
                      "speak louder in the meeting", "open questions remain about the budget",
                      "the window is open", "play it by ear", "I love this weather",
                      "we had pasta for dinner", "the client called again", "nothing, sorry",
                      "can you believe it", "my phone is almost dead", "the train was late",
                      "that sounds like a plan", "let me think about it", "who won the election",
                      "how old is the universe", "I was just testing", "the dog needs a walk",
                      "music is my favourite hobby", "the system is down at work",
                      "send my regards to the team", "translation is hard", "the shortcut was closed",
                      "finder's fee", "the mail came late today", "dark chocolate is the best",
                      "a new tab was added to the report", "the volume of the book is large",
                      "lock the door when you leave", "screen time is too high", "next week maybe",
                      "pause for effect", "search me", "I opened a bank account", "what do you think",
                      "this app is slow", "the website looks nice", "my files are a mess"],
     ["{x}"], ["{x}"]),
]

GROUPS = {
    "open": "open an app, file, folder or website, or search the web",
    "run": "run one of the user's Shortcuts",
    "system": "change volume, dark mode, lock or sleep the screen",
    "media": "play, pause or skip music",
    "browser": "open a new browser tab",
    "finder": "a new Finder window or show a file in Finder",
    "mail": "start a new email",
    "translate": "translate the given words into another language",
    "none": "not an instruction, or nothing Zpeak can do",
}
OPERATIONS = {
    "open": {"open_app": "open an application", "open_file": "open a file or folder",
             "open_website": "open a website", "web_search": "search the web"},
    "system": {"volume_up": "volume louder", "volume_down": "volume quieter", "mute": "mute sound",
               "dark_mode_on": "turn dark mode on", "dark_mode_off": "turn dark mode off",
               "lock_screen": "lock the screen", "sleep_display": "turn the display off"},
    "media": {"media_play": "play or resume", "media_pause": "pause or stop", "media_next": "skip to next"},
    "finder": {"finder_new_window": "a new Finder window", "finder_show_file": "show a file in Finder"},
}


KNOWN = sorted([(a, "an installed app") for a in APPS + [w for w in WORD_APPS if w not in APPS]] + [(x, "one of the user's Shortcuts") for x in SHORTCUTS],
               key=lambda k: -len(k[0]))


def hint(text):
    """What Zpeak would add at runtime: which names in the text are installed apps or Shortcuts."""
    found = []
    for name, kind in KNOWN:
        if re.search(r"\b%s\b" % re.escape(name), text, re.I) and not any(name.lower() in f.lower() for f, _ in found):
            found.append((name, kind))
    if not found:
        return text
    return text + " (" + "; ".join(f"{n} is {k}" for n, k in found) + ")"


def fill(template, slot):
    if "|" in slot:
        l, s = slot.split("|")
        return template.format(l=l, s=s)
    return " ".join(template.format(x=slot).split())


def rows(which):
    out = []
    for group, op, slots, train_t, test_t in OPS:
        templates = train_t if which != "test" else test_t
        for t in templates:
            for slot in slots:
                text = fill(t, slot)
                if text:
                    out.append({"text": hint(text), "group": group, "operation": op})
    return out


def dedupe(rs):
    seen, out = set(), []
    for r in rs:
        if r["text"].lower() not in seen:
            seen.add(r["text"].lower())
            out.append(r)
    return out


if __name__ == "__main__":
    pool = dedupe(rows("train"))
    random.shuffle(pool)
    # Cap each operation so app and translate slots don't swamp the rare system operations.
    capped, count = [], {}
    for r in pool:
        if count.get(r["operation"], 0) < (220 if r["operation"] == "none" else 60):
            count[r["operation"]] = count.get(r["operation"], 0) + 1
            capped.append(r)
    cut = int(len(capped) * 0.85)
    test = dedupe(rows("test"))
    test = [r for r in test if r["text"].lower() not in {p["text"].lower() for p in pool}]
    random.shuffle(test)
    for name, data in (("train", capped[:cut]), ("check", capped[cut:]), ("test", test[:400])):
        with open(f"{name}.jsonl", "w") as f:
            for r in data:
                f.write(json.dumps(r) + "\n")
        print(name, len(data))
    json.dump({"groups": GROUPS, "operations": OPERATIONS}, open("schema.json", "w"), indent=1)
