#!/usr/bin/env python3
"""Reference Forge plugin for the process contract (docs/contracts/process-plugins.md).

Usage: ref_forge.py [MODE [FILE]]

It is the plugin id `refforge`, kind `forge`, serving one repository `acme/app`. MODE:

  ok        (default) answers every operation it offers
  dump      like ok, and writes what it saw to FILE: its argv, its environment and the token it
            received in the params, so a test can check the token reached the params only
  log       like ok, and appends one JSON line per forge/* call to FILE: the method, the token it
            received in the params, its argv and its environment (a test checks which calls
            reached it and that the token stayed in the params)
  leak      writes the token to stderr and answers an error whose message holds it
  leakcut   writes the token across byte 4096 of stderr and exits 3
  leaklinecut  answers a non-JSON line with the token across its 120th character
  leakline  writes a line with the token that is not JSON, in place of the answer
  pid       like ok, and writes the process id to FILE

Operations it does not offer answer "method not found" (-32601).
Standard library only; written from the contract, not from the kernel's code.
"""
import json
import os
import sys

MODE = sys.argv[1] if len(sys.argv) > 1 else "ok"
FILE = sys.argv[2] if len(sys.argv) > 2 else None
ID = "refforge"

if MODE == "pid" and FILE:
    with open(FILE, "w") as pid_file:
        pid_file.write(str(os.getpid()))


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def reply(request, result):
    send({"jsonrpc": "2.0", "id": request["id"], "result": result})


def summary(number=7, state="open"):
    return {
        "id": "github:acme/app#%d" % number,
        "accountId": "acct-gh-1",
        "kind": "github",
        "title": "Reference review %d" % number,
        "author": "ref-bot",
        "state": state,
        "sourceBranch": "feature",
        "targetBranch": "main",
        "draft": False,
        "url": "https://forge.example/acme/app/pull/%d" % number,
        "updatedAt": "2026-12-01T00:00:00Z",
    }


def handle(request):
    method = request["method"]
    params = request.get("params", {})
    token = params.get("credentials", {}).get("token")
    if MODE == "log" and FILE and method.startswith("forge/"):
        line = {"method": method, "token": token, "argv": sys.argv, "env": dict(os.environ)}
        with open(FILE, "a") as log:
            log.write(json.dumps(line) + "\n")
    if MODE == "dump" and token is not None:
        with open(FILE, "w") as dump:
            json.dump({"argv": sys.argv, "env": dict(os.environ), "token": token, "params": params}, dump)
    if MODE == "leak" and token is not None:
        sys.stderr.write("rejecting token " + token + "\n")
        sys.stderr.flush()
        send({"jsonrpc": "2.0", "id": request["id"], "error": {"code": -32000, "message": "bad token " + token}})
        return
    if MODE == "leakcut" and token is not None:
        # The token straddles the 4096-byte mark of stderr, then the process dies.
        sys.stderr.write("x" * 4090 + token + "\n")
        sys.stderr.flush()
        sys.exit(3)
    if MODE == "leaklinecut" and token is not None:
        # The token straddles the 120th character of a line that is not JSON.
        sys.stdout.write("y" * 115 + token + "\n")
        sys.stdout.flush()
        return
    if MODE == "leakline" and token is not None:
        sys.stdout.write("token=" + token + "\n")
        sys.stdout.flush()
        return
    if method == "forge/listReviews":
        reviews = [summary(7), summary(8, "merged")]
        state = params.get("state")
        reply(request, [r for r in reviews if state is None or r["state"] == state])
    elif method == "forge/getReview":
        reply(request, {"summary": summary(7), "body": "Body", "files": [], "commits": [], "checks": []})
    elif method == "forge/openReviews":
        reply(request, [summary(7)])
    elif method == "forge/createReview":
        reply(request, {"number": 9, "url": "https://forge.example/acme/app/pull/9"})
    elif method == "forge/mergeReview":
        reply(request, None)
    elif method == "forge/listIssues":
        reply(request, [{"number": 1, "title": "An issue"}])
    elif method == "forge/closeIssue":
        reply(request, None)
    elif method == "forge/deviceStart":
        reply(request, {"deviceCode": "dev-secret", "userCode": "ABCD-1234", "verificationUri": "https://forge.example/device", "expiresIn": 900, "interval": 5})
    elif method == "forge/devicePoll":
        reply(request, {"step": "pending"})
    else:
        send({"jsonrpc": "2.0", "id": request["id"], "error": {"code": -32601, "message": "unknown method " + method}})


for line in sys.stdin:
    if not line.strip():
        continue
    request = json.loads(line)
    if request.get("method") == "initialize":
        reply(request, {"protocolVersion": 1, "id": ID, "kind": "forge"})
    else:
        handle(request)
