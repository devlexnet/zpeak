"""Write varied training Instructions and ordinary sentences with a local model through Ollama.

Instructions are written with placeholders ({app}, {file}, ...) and filled from wide name pools,
so the model sees many names and the runtime hint ("(Slack is an installed app)") stays exact.
Never show this script the held-out sets (fresh.jsonl, real.jsonl): they must stay unseen.

    python gen_llm.py [model] > llm.jsonl      # default model qwen3.5:27b
"""
import json
import random
import re
import sys
import urllib.request

import gen

MODEL = sys.argv[1] if len(sys.argv) > 1 else "qwen3.5:27b"
random.seed(11)

# What each operation does, as the writer model is told. Placeholders it may use are listed.
OPS = {
    "open_app": ("open or switch to an application on the Mac", "{app}"),
    "open_file": ("open a document, file or folder on the Mac", "{file}"),
    "open_website": ("open a website in the browser", "{site}"),
    "web_search": ("search the web for something", "{query}"),
    "run_shortcut": ("run one of the user's own Shortcuts (from the Shortcuts app) by its name", "{shortcut}"),
    "volume_up": ("make the sound louder", ""),
    "volume_down": ("make the sound quieter", ""),
    "mute": ("mute the sound", ""),
    "dark_mode_on": ("turn dark mode on", ""),
    "dark_mode_off": ("turn dark mode off, back to light mode", ""),
    "lock_screen": ("lock the screen", ""),
    "sleep_display": ("turn the display off", ""),
    "media_play": ("start or resume music playback", ""),
    "media_pause": ("pause or stop music playback", ""),
    "media_next": ("skip to the next song", ""),
    "new_tab": ("open a new browser tab", ""),
    "finder_new_window": ("open a new Finder window", ""),
    "finder_show_file": ("show a file in Finder", "{file}"),
    "mail_new": ("start a new email, optionally to someone", "{person}"),
    "translate": ("translate some words into another language", "{lang} and {text}"),
}
NONE_KINDS = [
    "everyday sentences that use command words in their ordinary meaning, such as open, play, search, "
    "translate, tab, screen, volume, dark, lock, next, mute, mail, run, launch, start, skip, pause, show",
    "everyday sentences that mention words which are also Mac app names: news, weather, home, books, clock, "
    "photos, notes, music, mail, calendar, phone, stocks, podcasts, preview, tips, journal, games, maps, "
    "contacts, reminders, pages, numbers, keynote, paper, messages, camera, terminal, console, chess, TV",
    "broken-off or hesitant speech, such as false starts, fillers and changed minds",
    "questions or requests a computer helper cannot act on: facts, opinions, jokes, advice, small talk",
    "sentences someone might dictate into an email or a chat message",
]

POOLS = {
    "app": gen.APPS + gen.WORD_APPS + ["Microsoft Word", "Microsoft Excel", "Microsoft Teams", "Outlook",
                                      "Docker", "Raycast", "Claude", "Zed", "Blender", "FaceTime", "App Store",
                                      "GarageBand", "iMovie", "TextEdit", "Activity Monitor", "Warp", "Ollama"],
    "file": gen.FILES + ["the quarterly report", "my thesis draft", "the onboarding checklist",
                         "the wedding photos folder", "the server config", "my CV", "the lease agreement",
                         "the slides for Monday", "the spreadsheet with the budget", "the projects folder"],
    "site": gen.SITES + ["the news site", "my email in the browser", "the company wiki", "stack overflow",
                         "the train timetable site", "amazon", "the weather forecast page", "figma dot com"],
    "query": gen.QUERIES + ["opening hours for the pharmacy", "how to fix a flat tyre", "best hiking trails nearby",
                            "who wrote Peer Gynt", "exchange rate euro to krone", "symptoms of a cold"],
    "shortcut": gen.SHORTCUTS + ["Water Plants", "Leave Work", "Good Night", "Clean Downloads", "Meeting Mode",
                                 "Text Partner", "Start Workout", "Log Expense"],
    "person": ["Anna", "my boss", "the team", "Kari", "Ola", "my landlord", "the client", "mum", "support"],
    "lang": gen.LANGS,
    "text": gen.SENTENCES + ["the parcel arrived this morning", "can we move the call to Thursday",
                             "I left my keys at home", "the food was wonderful", "please call me back"],
}


# The runtime hint must know every name the pools can produce, as Zpeak knows the user's apps.
gen.KNOWN = sorted({(a, "an installed app") for a in POOLS["app"]} |
                   {(x, "one of the user's Shortcuts") for x in POOLS["shortcut"]}, key=lambda k: -len(k[0]))


def ask(prompt: str) -> list:
    body = json.dumps({"model": MODEL, "prompt": prompt, "stream": False, "think": False, "format": "json",
                       "options": {"temperature": 0.9}}).encode()
    req = urllib.request.Request("http://127.0.0.1:11434/api/generate", body, {"Content-Type": "application/json"})
    out = json.loads(urllib.request.urlopen(req, timeout=600).read())["response"]
    try:
        items = json.loads(out).get("items", [])
    except (json.JSONDecodeError, AttributeError):
        return []
    return [i.strip() for i in items if isinstance(i, str) and i.strip()]


def instructions(op: str, what: str, slots: str, n: int) -> list:
    place = (f" Write the variable parts as placeholders exactly like {slots}." if slots else
             " Use no placeholders.")
    prompt = (f"A Mac voice assistant is addressed by saying its name first. Write {n} different short things "
              f"a person might say AFTER the name to make it {what}. Vary the wording a lot: commands, polite "
              f"requests, casual speech, indirect wishes, short fragments, as spoken aloud.{place} "
              f"Do not include the assistant's name. Reply as JSON: {{\"items\": [\"...\"]}}")
    return ask(prompt)


def ordinary(kind: str, n: int) -> list:
    prompt = (f"Write {n} different short spoken sentences: {kind}. None of them may ask a computer to do "
              f"anything. Vary the topics and the wording a lot. Reply as JSON: {{\"items\": [\"...\"]}}")
    return ask(prompt)


def doable(sentences: list) -> set:
    """The sentences a Mac assistant could reasonably carry out; they are not safe "none" examples."""
    numbered = "\n".join(f"{i}. {t}" for i, t in enumerate(sentences))
    prompt = ("A voice assistant on a Mac can open apps, files and websites, search the web, run Shortcuts, "
              "change volume, dark mode and the screen, control music, open browser tabs and Finder windows, "
              "start emails and translate text. Which of these sentences could be a request it should carry "
              "out, if said to it? Reply as JSON: {\"items\": [numbers as strings]}\n" + numbered)
    picked = set()
    for i in ask(prompt):
        if i.strip().isdigit() and int(i) < len(sentences):
            picked.add(sentences[int(i)])
    return picked


def fill(template: str) -> str:
    def one(m):
        pool = POOLS.get(m.group(1))
        return random.choice(pool) if pool else m.group(0)
    return re.sub(r"\{(\w+)\}", one, template)


if __name__ == "__main__":
    seen = set()

    def emit(text, group, op):
        text = " ".join(text.split()).strip(" .")
        if "{" in text or not text or text.lower() in seen:
            return
        seen.add(text.lower())
        print(json.dumps({"text": gen.hint(text), "group": group, "operation": op}), flush=True)

    group_of = {op: g for g, ops in gen.OPERATIONS.items() for op in ops}
    group_of.update({"run_shortcut": "run", "new_tab": "browser", "mail_new": "mail", "translate": "translate"})
    for op, (what, slots) in OPS.items():
        for _ in range(2):
            for t in instructions(op, what, slots, 30):
                # Each template is filled twice with different names, so names vary.
                for _ in range(2 if slots else 1):
                    emit(fill(t), group_of[op], op)
        print(f"{op} done", file=sys.stderr)
    for kind in NONE_KINDS:
        for _ in range(4):
            batch = ordinary(kind, 30)
            risky = doable(batch)
            for t in batch:
                if t not in risky:
                    emit(t, "none", "none")
            print(f"  dropped {len(risky)} that could be requests: {sorted(risky)[:3]}", file=sys.stderr)
        print(f"none: {kind[:40]} done", file=sys.stderr)
