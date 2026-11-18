"""Times Better Summarize through llama.cpp's llama-server, for comparison with rust/ (mistral.rs).

Same system prompt, greedy decoding and token limit. Feed it the trimmed prose that
`cargo run --release --example summarize -- <file> relevant` prints.

    llama-server -m Qwen3-4B-Instruct-2507-Q4_K_M.gguf --port 8091 -ngl 99 -c 8192 --jinja \
        [--reasoning off]      # Qwen3.5: no thinking
    python3 llama.py 8091 trimmed/*.txt
"""

import json
import os
import sys
import time
import urllib.request

SYSTEM = (
    "You summarize text so that it can be read aloud. Write three plain sentences, each under 20 words, "
    "in the same language as the text: what it is about, then its main points. Say only what the text "
    "says. Never mention \"the text\" or \"this article\". No headings, lists, Markdown or preamble."
)

# The first prompt tried; kept so its results in ADR 0007 can be reproduced (PROMPT=v1).
SYSTEM_V1 = (
    "You summarize text so that it can be read aloud. Write about three short, plain sentences in the "
    "same language as the text, saying what it is about and its main points. No headings, lists, "
    "Markdown, quotes or preamble: start with the first sentence of the summary."
)


def run(port: int, path: str) -> None:
    global SYSTEM
    if os.environ.get("PROMPT") == "v1":
        SYSTEM = SYSTEM_V1
    prose = open(path).read()
    body = json.dumps({
        "messages": [{"role": "system", "content": SYSTEM}, {"role": "user", "content": prose}],
        "temperature": 0, "max_tokens": 220, "stream": True, "timings_per_token": False,
        "chat_template_kwargs": {"enable_thinking": False},
    }).encode()
    req = urllib.request.Request(f"http://127.0.0.1:{port}/v1/chat/completions", body,
                                 {"Content-Type": "application/json"})
    asked = time.perf_counter()
    first_token = first_sentence = None
    out, tokens, timings = "", 0, {}
    with urllib.request.urlopen(req) as resp:
        for line in resp:
            line = line.decode().strip()
            if not line.startswith("data: ") or line == "data: [DONE]":
                continue
            chunk = json.loads(line[6:])
            timings = chunk.get("timings", timings)
            for choice in chunk.get("choices", []):
                piece = (choice.get("delta") or {}).get("content")
                if piece:
                    now = time.perf_counter() - asked
                    first_token = first_token or now
                    tokens += 1
                    out += piece
                    if first_sentence is None and out.rstrip().endswith((".", "!", "?")) and len(out.split()) > 3:
                        first_sentence = now
    done = time.perf_counter() - asked
    print(f"\n== {path}\n{len(prose)} chars; first token {1000 * (first_token or 0):.0f} ms, first sentence "
          f"{1000 * (first_sentence or 0):.0f} ms, done {done:.2f} s, {timings.get('predicted_n', tokens)} tokens at "
          f"{timings.get('predicted_per_second', 0):.0f} tok/s, prompt {timings.get('prompt_n', 0)} tokens at "
          f"{timings.get('prompt_per_second', 0):.0f} tok/s\n{out.strip()}")


if __name__ == "__main__":
    port = int(sys.argv[1])
    for p in sys.argv[2:]:
        run(port, p)
