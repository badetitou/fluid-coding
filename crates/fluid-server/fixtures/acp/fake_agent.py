#!/usr/bin/env python3
"""A scripted ACP agent over stdio, for the adapter's run tests (agents/acp/run_tests.rs).

Usage: fake_agent.py MODE [ARG ...]

Modes:
  full      text, a shell tool call, a permission request, a final JSON answer, usage
  fs        asks the client to read/write files: ARG1 is a path inside the workdir, ARG2 outside it
  question  asks a form question (elicitation/create) and echoes the accepted content
  cancel    starts a tool call, then waits for session/cancel; ARG1 is a marker file it writes on cancel
  early     exits with status 3 and a message on stderr right after initialize
  silent    initializes, then closes its pipes without answering session/new

Written from the ACP v1 schema, not recorded from a live agent.
"""
import json
import sys

mode = sys.argv[1] if len(sys.argv) > 1 else "full"
args = sys.argv[2:]
SESSION = "sess-1"
model_set = None
next_id = [100]


def send(message):
    sys.stdout.write(json.dumps(message) + "\n")
    sys.stdout.flush()


def reply(request_id, result):
    send({"jsonrpc": "2.0", "id": request_id, "result": result})


def update(body):
    send({"jsonrpc": "2.0", "method": "session/update",
          "params": {"sessionId": SESSION, "update": body}})


def text(chunk):
    update({"sessionUpdate": "agent_message_chunk", "content": {"type": "text", "text": chunk}})


def call(method, params):
    """Sends a request to the client and waits for its response; other lines are ignored."""
    next_id[0] += 1
    mine = next_id[0]
    send({"jsonrpc": "2.0", "id": mine, "method": method, "params": params})
    for line in sys.stdin:
        message = json.loads(line)
        if message.get("id") == mine and "method" not in message:
            return message
    sys.exit(0)


def tool(call_id, title, kind, status, **extra):
    update({"sessionUpdate": "tool_call", "toolCallId": call_id, "title": title,
            "kind": kind, "status": status, **extra})


def tool_done(call_id, output, status="completed"):
    update({"sessionUpdate": "tool_call_update", "toolCallId": call_id, "status": status,
            "content": [{"type": "content", "content": {"type": "text", "text": output}}]})


def finish(request_id, answer, stop="end_turn"):
    for part in (answer[: len(answer) // 2], answer[len(answer) // 2:]):
        if part:
            text(part)
    reply(request_id, {"stopReason": stop,
                       "usage": {"totalTokens": 30, "inputTokens": 20, "outputTokens": 10,
                                 "cachedReadTokens": 5}})


def answer_json(*messages):
    return json.dumps({"messages": list(messages), "patches": []})


def prompt_full(request_id):
    text("Working ")
    tool("call-1", "Run ls", "execute", "in_progress", rawInput={"command": "ls"})
    response = call("session/request_permission", {
        "sessionId": SESSION,
        "toolCall": {"toolCallId": "call-1", "kind": "execute", "title": "Run ls"},
        "options": [
            {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
            {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
        ],
    })
    outcome = response["result"]["outcome"]
    chosen = outcome.get("optionId", outcome["outcome"])
    tool_done("call-1", "permission:%s;model:%s" % (chosen, model_set))
    finish(request_id, answer_json("all done"))


def prompt_fs(request_id):
    inside, outside = args[0], args[1]
    results = []
    for label, method, params in [
        ("read-outside", "fs/read_text_file", {"path": outside}),
        ("write-outside", "fs/write_text_file", {"path": outside, "content": "x"}),
        ("write-inside", "fs/write_text_file", {"path": inside, "content": "written"}),
        ("read-inside", "fs/read_text_file", {"path": inside}),
    ]:
        response = call(method, {"sessionId": SESSION, **params})
        verdict = "error" if "error" in response else "ok"
        results.append("%s:%s" % (label, verdict))
    finish(request_id, answer_json(*results))


def prompt_question(request_id):
    tool("ask-1", "Ask the user", "other", "in_progress")
    response = call("elicitation/create", {
        "sessionId": SESSION, "toolCallId": "ask-1", "mode": "form",
        "message": "Which color?",
        "requestedSchema": {"type": "object", "properties": {
            "color": {"type": "string", "title": "Color",
                      "oneOf": [{"const": "red", "title": "Red"}, {"const": "blue", "title": "Blue"}]}}},
    })
    result = response.get("result", {})
    tool_done("ask-1", "answered")
    finish(request_id, answer_json("action=%s color=%s" % (
        result.get("action"), (result.get("content") or {}).get("color"))))


def prompt_cancel(request_id):
    tool("call-1", "Sleep", "execute", "in_progress", rawInput={"command": "sleep 60"})
    for line in sys.stdin:
        if json.loads(line).get("method") == "session/cancel":
            with open(args[0], "w") as marker:
                marker.write("cancelled")
            reply(request_id, {"stopReason": "cancelled"})
            return
    sys.exit(0)


PROMPTS = {"full": prompt_full, "fs": prompt_fs, "question": prompt_question,
           "cancel": prompt_cancel}

for line in sys.stdin:
    message = json.loads(line)
    method, request_id = message.get("method"), message.get("id")
    if method == "initialize":
        if mode == "early":
            sys.stderr.write("boom: cannot start\n")
            sys.exit(3)
        reply(request_id, {"protocolVersion": 1, "agentCapabilities": {},
                           "agentInfo": {"name": "fake", "version": "0"}})
    elif method == "session/new":
        if mode == "silent":
            sys.exit(0)
        reply(request_id, {"sessionId": SESSION, "configOptions": [{
            "id": "model", "name": "Model", "category": "model", "type": "select",
            "currentValue": "default-model",
            "options": [{"value": "default-model", "name": "Default"},
                        {"value": "opus-id", "name": "Opus"}]}]})
    elif method == "session/set_config_option":
        model_set = message["params"]["value"]
        reply(request_id, {"configOptions": []})
    elif method == "session/prompt":
        PROMPTS[mode](request_id)
