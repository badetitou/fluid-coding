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
  unknown     answers `analysis/run` and `analysis/inspect` with "method not found"
  inspectfail answers `analysis/inspect` with a `failed` state (the run still works)

`analysis/inspect` (ADR-0067, entity sections): in ok mode it answers a `metrics` section about the
entity asked (its key, kind and how many relations touch it); slow, huge, garbage, wrongid and crash
misbehave as they do for the run.

Display modes answer a ready or typed state with data of a given shape, for the web's `plugin-result`
renderer (docs/contracts/process-plugins.md, "Display shapes"): failed, unsupported, indexing, empty,
tree (free data), bigtable (20000 rows), manyitems (300 metrics), longtext (very long strings), bad
(a table whose rows have the wrong length), hostile (markup in every string).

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
    out = {
        "state": "ready",
        "data": {
            # The `metrics` display shape of the contract: the web draws these as cards; the keys
            # below stay for callers that read the data themselves.
            "view": "metrics",
            "items": [
                {"label": "Entities", "value": len(model["entities"])},
                {"label": "Relations", "value": len(model["relations"])},
                {"label": "Changed paths", "value": len(params["changedPaths"])},
                {"label": "Base", "value": params.get("base") or "working tree"},
            ],
            "result": params["result"],
            "entities": len(model["entities"]),
            "relations": len(model["relations"]),
            "root": params["root"],
            "base": params.get("base"),
            "changedPaths": params["changedPaths"],
            "modelSnapshot": params["modelSnapshot"],
        },
    }
    if "reviewState" in params:
        out["data"]["reviewState"] = params["reviewState"]
    return out


def display(mode):
    """The `{ state, data }` of a display mode."""
    if mode == "failed":
        return {"state": "failed", "data": {"code": "ref_failed", "message": "the reference plugin was told to fail: no SCIP index"}}
    if mode == "unsupported":
        return {"state": "unsupported", "data": {"message": "this plugin only reads Rust projects"}}
    if mode == "indexing":
        return {"state": "indexing", "data": None}
    if mode == "empty":
        return {"state": "ready", "data": {}}
    if mode == "tree":
        return {"state": "ready", "data": {"summary": {"modules": 3, "ok": True, "note": None}, "hotspots": [{"path": "src/a.rs", "score": 0.82}, {"path": "src/b.rs", "score": 0.4}], "deep": {"a": {"b": {"c": {"d": {"e": {"f": {"g": 1}}}}}}}}}
    if mode == "bigtable":
        rows = [["src/file%d.rs" % i, i * 7 % 500, i % 3 == 0, None if i % 5 == 0 else "owner%d" % (i % 9)] for i in range(20000)]
        return {"state": "ready", "data": {"view": "table", "columns": ["Path", "Lines", "Changed", "Owner"], "rows": rows}}
    if mode == "manyitems":
        return {"state": "ready", "data": {"view": "metrics", "items": [{"label": "Metric %d" % i, "value": i * 3.14159, "unit": "ms"} for i in range(300)]}}
    if mode == "longtext":
        long = "very-long-unbroken-text-" * 40
        return {"state": "ready", "data": {"view": "metrics", "items": [{"label": "A label that goes on " + long[:120], "value": long}, {"label": "Short", "value": 1}], "note": long * 5}}
    if mode == "bad":
        return {"state": "ready", "data": {"view": "table", "columns": ["a", "b"], "rows": [[1, 2], [3]]}}
    return {"state": "ready", "data": {"view": "metrics", "items": [{"label": "<img src=x onerror=alert(1)>", "value": "<script>alert(1)</script>"}], "<b>key</b>": "<i>value</i>"}}


DISPLAY_MODES = {"failed", "unsupported", "indexing", "empty", "tree", "bigtable", "manyitems", "longtext", "bad", "hostile"}


def run(request):
    if MODE in DISPLAY_MODES:
        reply(request, display(MODE))
    elif MODE == "echo":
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


def inspect(request):
    params = request["params"]
    if MODE in ("slow", "huge", "garbage", "wrongid", "crash", "unknown"):
        run(request)
    elif MODE == "inspectfail":
        reply(request, {"state": "failed", "data": {"code": "ref_inspect_failed", "message": "the reference plugin was told to fail"}})
    else:
        with open(params["modelSnapshot"]) as snapshot:
            model = json.load(snapshot)
        touching = sum(1 for r in model["relations"] if params["key"] in json.dumps(r))
        reply(request, {"state": "ready", "data": {"view": "metrics", "items": [
            {"label": "Key", "value": params["key"]},
            {"label": "Kind", "value": params["kind"]},
            {"label": "Relations touching it", "value": touching},
            {"label": "Section", "value": params["section"]},
            {"label": "Generation", "value": params["generation"]},
        ]}})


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
    elif method == "analysis/inspect":
        inspect(request)
    else:
        send({"jsonrpc": "2.0", "id": request["id"], "error": {"code": -32601, "message": "unknown method " + str(method)}})
