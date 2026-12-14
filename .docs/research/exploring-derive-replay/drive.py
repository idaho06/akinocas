#!/usr/bin/env python3
"""Drive `acas-app --mcp --headless` over stdio. Usage (from the repo root, after `cargo build --release -p acas-app`): python3 -I drive.py SCENARIO.txt | -tools; env ACAS_BIN, ACAS_CWD, ACAS_OUT, W (reply width), ALL=1 (all text blocks)
Scenario lines:  `# comment` (echoed), `tool {json args}` or `tool expr` shorthand -> {"expr": expr}."""
import json, subprocess, sys, os
BIN = os.environ.get("ACAS_BIN", "target/release/acas-app")
p = subprocess.Popen([BIN, "--mcp", "--headless"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                     stderr=subprocess.DEVNULL, text=True, cwd=os.environ.get("ACAS_CWD", "."))
_id = 0
def rpc(method, params=None, notify=False):
    global _id
    m = {"jsonrpc": "2.0", "method": method}
    if params is not None: m["params"] = params
    if not notify:
        _id += 1; m["id"] = _id
    p.stdin.write(json.dumps(m) + "\n"); p.stdin.flush()
    if notify: return None
    while True:
        line = p.stdout.readline()
        if not line: return {"error": "server closed"}
        r = json.loads(line)
        if r.get("id") == _id: return r
rpc("initialize", {"protocolVersion": "2025-03-26", "capabilities": {}, "clientInfo": {"name": "drv", "version": "0"}})
rpc("notifications/initialized", notify=True)
if sys.argv[1] == "-tools":
    r = rpc("tools/list")
    for t in r["result"]["tools"]:
        print(t["name"], json.dumps(t["inputSchema"].get("properties", {}) and {k: v.get("description", "")[:60] for k, v in t["inputSchema"]["properties"].items()}))
    sys.exit()
for line in open(sys.argv[1]):
    line = line.rstrip("\n")
    if not line.strip(): continue
    if line.startswith("#"):
        print("\n" + line); continue
    name, _, rest = line.partition(" ")
    rest = rest.strip()
    args = json.loads(rest) if rest.startswith("{") else ({"expr": rest} if rest else {})
    r = rpc("tools/call", {"name": name, "arguments": args})
    if "error" in r:
        print(f"> {line}\n  !! {json.dumps(r['error'])[:300]}"); continue
    res = r["result"]
    txt = " | ".join(c.get("text", "<%s>" % c.get("type")) for c in res.get("content", []) if c.get("type") != "image")
    # keep only the canonical block for brevity unless it is an error or not a math tool
    import base64
    for c in res.get("content", []):
        if c.get("type") == "image":
            fn = os.path.join(os.environ.get("ACAS_OUT", "/tmp"), f"img_{_id}.png"); open(fn, "wb").write(base64.b64decode(c["data"])); print("  [image saved]", os.path.abspath(fn))
    blocks = [c.get("text", "") for c in res.get("content", []) if c.get("type") == "text"]
    short = blocks[0] if blocks else txt
    if len(blocks) > 1 and os.environ.get("ALL"): short = " || ".join(blocks)
    print(f"> {line}\n  {'ERR ' if res.get('isError') else ''}{short[:int(os.environ.get('W', 400))]}")
p.stdin.close()
