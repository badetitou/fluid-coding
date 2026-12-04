#!/usr/bin/env python3
"""Reference Analysis plugin for the process contract (docs/contracts/process-plugins.md).

Usage: ref_analysis.py [MODE [PID_FILE]]

It is the plugin id `refstats`, kind `analysis`, and offers `refstats.report`: how many entities
the Model snapshot holds, plus what the kernel handed over. MODE scripts a misbehaviour so the
kernel's limits can be tested:

  ok          (default) answers everything correctly
  slow        answers the handshake, then never answers the run
  huge        answers the run with a 200 KB line
  garbage     answers the run with a line that is not JSON
  wrongid     answers the run with another request id
  crash       exits 3 with a message on stderr when the run arrives
  badversion  answers the handshake with another protocolVersion
  badid       answers the handshake with another id
  badkind     answers the handshake with another kind
  echo        answers the run with its cwd, its argv (MODE onwards) and REF_EXTRA from its env
  flaky-handshake  answers the handshake with another id once the file named by REF_FLAG exists
  hangresults answers the handshake, then never lists its results
  unknown     answers `analysis/run` with "method not found"

PID_FILE receives the process id at start, so a test can check no child is left behind.
Standard library only; written from the contract, not from the kernel's code.
"""
import json
import os
import sys
import time

MODE = sys.argv[1] if len(sys.argv) > 1 else "ok"
if len(sys.argv) > 2 and MODE != "echo":
    with open(sys.argv[2], "w") as pid_file:
        pid_file.write(str(os.getpid()))

# The manifest's `env` can rename the plugin (REF_ID), so tests can install several copies.
ID = os.environ.get("REF_ID", "refstats")
RESULTS = [ID + ".report"]


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def reply(request, result):
    send({"jsonrpc": "2.0", "id": request["id"], "result": result})


def initialize(request):
    hello = {"protocolVersion": 1, "id": ID, "kind": "analysis"}
    if MODE == "badversion":
        hello["protocolVersion"] = 2
    elif MODE == "badid":
        hello["id"] = "someone-else"
    elif MODE == "badkind":
        hello["kind"] = "forge"
    elif MODE == "flaky-handshake" and os.path.exists(os.environ.get("REF_FLAG", "")):
        hello["id"] = "someone-else"
    reply(request, hello)


def report(params):
    with open(params["modelSnapshot"]) as snapshot:
        model = json.load(snapshot)
    return {
        "state": "ready",
        "data": {
            "result": params["result"],
            "entities": len(model["entities"]),
            "relations": len(model["relations"]),
            "root": params["root"],
            "base": params.get("base"),
            "changedPaths": params["changedPaths"],
            "modelSnapshot": params["modelSnapshot"],
        },
    }


def run(request):
    if MODE == "echo":
        # What the process saw: its working directory, its args as given, a manifest env value.
        reply(request, {"state": "ready", "data": {
            "cwd": os.getcwd(),
            "argv": sys.argv[1:],
            "refExtra": os.environ.get("REF_EXTRA"),
            "hasGithubToken": "GITHUB_TOKEN" in os.environ,
        }})
    elif MODE == "slow":
        time.sleep(60)
    elif MODE == "huge":
        sys.stdout.write(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": "x" * 200000}) + "\n")
        sys.stdout.flush()
    elif MODE == "garbage":
        sys.stdout.write("this is not json\n")
        sys.stdout.flush()
    elif MODE == "wrongid":
        send({"jsonrpc": "2.0", "id": 99, "result": {"state": "ready", "data": None}})
    elif MODE == "crash":
        sys.stderr.write("reference plugin crashed on purpose\n")
        sys.stderr.flush()
        sys.exit(3)
    elif MODE == "unknown":
        send({"jsonrpc": "2.0", "id": request["id"], "error": {"code": -32601, "message": "no such method"}})
    else:
        reply(request, report(request["params"]))


for line in sys.stdin:
    if not line.strip():
        continue
    request = json.loads(line)
    method = request.get("method")
    if method == "initialize":
        initialize(request)
    elif method == "analysis/results":
        if MODE == "hangresults":
            time.sleep(60)
        reply(request, RESULTS)
    elif method == "analysis/run":
        run(request)
    else:
        send({"jsonrpc": "2.0", "id": request["id"], "error": {"code": -32601, "message": "unknown method " + str(method)}})
