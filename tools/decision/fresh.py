"""A new Laya checkpoint: a pretrained encoder with an untrained decision head, ready for laya-train."""
import json, sys
from transformers import AutoTokenizer
from laya.common import build_model
from laya.train import save_checkpoint

encoder, out = sys.argv[1], sys.argv[2]
cfg = json.load(open("ckpt/rl_agent_config.json"))   # same head and budgets as the English checkpoint
cfg = {k: v for k, v in cfg.items() if not k.startswith("temperature")}
cfg["encoder"] = encoder
model = build_model(cfg, pretrained=True)
tok = AutoTokenizer.from_pretrained(encoder)
print("mask/cls/sep:", tok.mask_token, tok.cls_token, tok.sep_token, "vocab", tok.vocab_size,
      "params", sum(p.numel() for p in model.parameters()) // 1_000_000, "M")
save_checkpoint(model, tok, cfg, out)
