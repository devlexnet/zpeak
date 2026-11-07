"""Turn generated rows into Laya training rows: the group question always, the operation question when the group has one."""
import json, sys
schema = json.load(open("schema.json"))
G = {"type": "choice", "instructions": "Which kind of instruction is this for the computer?", "criteria": schema["groups"]}
def ops(g): return {"type": "choice", "instructions": "Which operation does the user want?", "criteria": schema["operations"][g]}
for src, dst in zip(sys.argv[1::2], sys.argv[2::2]):
    with open(dst, "w") as f:
        for l in open(src):
            r = json.loads(l)
            q, e = {"group": G}, {"group": r["group"]}
            if r["group"] in schema["operations"]:
                q["operation"] = ops(r["group"]); e["operation"] = r["operation"]
            f.write(json.dumps({"state": r["text"], "questions": q, "expected": e}) + "\n")
