"""Accuracy, accuracy at confidence thresholds and misses for a checkpoint on test and hand sets."""
import json, sys, time
import laya
schema = json.load(open("schema.json"))
agent = laya.load(sys.argv[1])
G = {"type": "choice", "instructions": "Which kind of instruction is this for the computer?", "criteria": schema["groups"]}
def ops(g): return {"type": "choice", "instructions": "Which operation does the user want?", "criteria": schema["operations"][g]}
for name in (sys.argv[2:] or ["test", "hand.hinted"]):
    rows = [json.loads(l) for l in open(f"{name}.jsonl")]
    res, t, misses, false_act = [], [], [], []
    for r in rows:
        q = {"group": G}
        s = time.perf_counter()
        a = agent.predict(r["text"], q)["answers"]["group"]
        right = a["choice"] == r["group"]; conf = a["answer_confidence"]
        if right and r["group"] in schema["operations"]:
            b = agent.predict(r["text"], {"operation": ops(r["group"])})["answers"]["operation"]
            right = b["choice"] == r["operation"]; conf = min(conf, b["answer_confidence"])
        t.append(time.perf_counter() - s)
        res.append((conf, right))
        if r["group"] == "none" and a["choice"] != "none" and conf >= 0.9:
            false_act.append((r["text"], a["choice"], round(conf, 2)))
        if not right: misses.append((r["text"], r["operation"], a["choice"], round(conf, 2)))
    t.sort(); n = len(res)
    line = f"{name} ({n}): right {sum(r for _, r in res)/n:.1%}"
    for th in (0.9, 0.6):
        sel = [r for c, r in res if c >= th]
        line += f" | conf>={th}: {len(sel)/n:.0%} of all, {sum(sel)/max(1,len(sel)):.1%} right"
    print(line + f" | p50 {t[n//2]*1000:.0f} ms p95 {t[int(n*.95)]*1000:.0f} ms")
    nones = sum(1 for r in rows if r["group"] == "none")
    print(f"   false actions (a non-instruction acted on at conf>=0.9): {len(false_act)}/{nones}")
    for m in false_act: print("   false action:", m)
    for m in misses[:14]: print("   miss:", m)
