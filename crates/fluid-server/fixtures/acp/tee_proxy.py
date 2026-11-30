#!/usr/bin/env python3
"""Runs a real ACP agent and tees its JSON-RPC traffic to a file: `tee_proxy.py <out.jsonl> <cmd> [args]`.
Each line written is {"dir": "agent->client" | "client->agent", "msg": <json>}. Used to record fixtures."""
import json, subprocess, sys, threading

out = open(sys.argv[1], "w", buffering=1)
lock = threading.Lock()
child = subprocess.Popen(sys.argv[2:], stdin=subprocess.PIPE, stdout=subprocess.PIPE)

def log(direction, line):
    try:
        msg = json.loads(line)
    except ValueError:
        return
    with lock:
        out.write(json.dumps({"dir": direction, "msg": msg}) + "\n")

def pump_in():
    for line in sys.stdin.buffer:
        log("client->agent", line)
        child.stdin.write(line)
        child.stdin.flush()
    child.stdin.close()

threading.Thread(target=pump_in, daemon=True).start()
for line in child.stdout:
    log("agent->client", line)
    sys.stdout.buffer.write(line)
    sys.stdout.buffer.flush()
sys.exit(child.wait())
