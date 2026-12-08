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
  lead      a team lead (ADR-0055): ARG1 is a release file, ARG2 a cancel marker file, ARG3 a member
            id, ARG4... tasks. It announces one `delegate` tool call per task (as an agent does just
            before it calls the MCP tool), asks permission for each, then waits until the release
            file exists (answers) or session/cancel arrives (writes the marker, cancels). The test
            plays the MCP bridge by calling the delegate route itself.
  mcp       answers with the `mcpServers` its session/new declared, as JSON in the one message
  review    an AI review agent that advertises the session modes `default` and `auto` (like Claude, it
            starts in `auto`); it answers `{"findings": [], "probe": {...}}` where the probe says what it
            saw: its cwd, whether CARGO_MANIFEST_DIR reached its environment, the mode it was left in and
            the prompt it received
  review-bare   the same agent without any session mode (like opencode)
            Both take an optional ARG1: a marker file that gets a line when a prompt reaches the agent.
  hold      a team member: ARG1 is a gate file, ARG2 a log file, ARG3 a cancel marker file. It logs
            `start`, waits for the gate file or session/cancel, then logs `end` (or `cancelled`).

Written from the ACP v1 schema, not recorded from a live agent.
"""
import json
import os
import select
import sys

mode = sys.argv[1] if len(sys.argv) > 1 else "full"
args = sys.argv[2:]
SESSION = "sess-1"
model_set = None
session_new = {}
next_id = [100]
current_mode = ["auto"]
last_prompt = [""]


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


def wait_or_cancel(release, marker):
    """Waits for the release file or a session/cancel; returns "released" or "cancelled"."""
    while True:
        if os.path.exists(release):
            return "released"
        ready, _, _ = select.select([sys.stdin], [], [], 0.05)
        if ready:
            line = sys.stdin.readline()
            if not line:
                sys.exit(0)
            if json.loads(line).get("method") == "session/cancel":
                with open(marker, "w") as handle:
                    handle.write("cancelled")
                return "cancelled"


def prompt_lead(request_id):
    release, marker, member, tasks = args[0], args[1], args[2], args[3:]
    text("Delegating ")
    verdicts = []
    for number, task in enumerate(tasks, 1):
        call_id = "delegate-%d" % number
        tool(call_id, "fluid: delegate", "other", "in_progress", name="delegate",
             rawInput={"member": member, "task": task})
        response = call("session/request_permission", {
            "sessionId": SESSION,
            "toolCall": {"toolCallId": call_id, "kind": "other", "title": "fluid: delegate"},
            "options": [
                {"optionId": "allow", "name": "Allow", "kind": "allow_once"},
                {"optionId": "reject", "name": "Reject", "kind": "reject_once"},
            ],
        })
        outcome = response["result"]["outcome"]
        verdicts.append(outcome.get("optionId", outcome["outcome"]))
    if wait_or_cancel(release, marker) == "cancelled":
        reply(request_id, {"stopReason": "cancelled"})
        return
    for number in range(1, len(tasks) + 1):
        tool_done("delegate-%d" % number, "answered")
    finish(request_id, answer_json("lead done " + ",".join(verdicts)))


def prompt_mcp(request_id):
    finish(request_id, answer_json(json.dumps(session_new.get("mcpServers", []))))


def prompt_hold(request_id):
    gate, log, marker = args[0], args[1], args[2]
    with open(log, "a") as handle:
        handle.write("start\n")
    text("member working ")
    tool("member-1", "Work", "execute", "in_progress", rawInput={"command": "work"})
    state = wait_or_cancel(gate, marker)
    with open(log, "a") as handle:
        handle.write("end\n" if state == "released" else "cancelled\n")
    if state == "cancelled":
        reply(request_id, {"stopReason": "cancelled"})
        return
    tool_done("member-1", "ok")
    finish(request_id, answer_json("held ok"))


def prompt_review(request_id):
    if args:  # ARG1 is a marker file: a prompt that reached the agent leaves a line in it
        with open(args[0], "a") as handle:
            handle.write("prompt\n")
    probe = {"cwd": os.path.realpath(os.getcwd()), "secret": os.environ.get("CARGO_MANIFEST_DIR"),
             "mode": current_mode[0], "prompt": last_prompt[0]}
    finish(request_id, json.dumps({"findings": [], "probe": probe}))


PROMPTS = {"review": prompt_review, "review-bare": prompt_review, "mcp": prompt_mcp, "lead": prompt_lead, "hold": prompt_hold, "full": prompt_full, "fs": prompt_fs, "question": prompt_question,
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
        session_new = message["params"]
        modes = {}
        if mode == "review":
            modes = {"modes": {"currentModeId": "auto", "availableModes": [
                {"id": "default", "name": "Manual"}, {"id": "auto", "name": "Auto"}]}}
        reply(request_id, {**modes, "sessionId": SESSION, "configOptions": [{
            "id": "model", "name": "Model", "category": "model", "type": "select",
            "currentValue": "default-model",
            "options": [{"value": "default-model", "name": "Default"},
                        {"value": "opus-id", "name": "Opus"}]}]})
    elif method == "session/set_mode":
        current_mode[0] = message["params"]["modeId"]
        reply(request_id, {})
    elif method == "session/set_config_option":
        model_set = message["params"]["value"]
        reply(request_id, {"configOptions": []})
    elif method == "session/prompt":
        last_prompt[0] = "".join(block.get("text", "") for block in message["params"].get("prompt", []))
        PROMPTS[mode](request_id)
