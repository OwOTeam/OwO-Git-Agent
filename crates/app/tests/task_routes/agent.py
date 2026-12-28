#!/usr/bin/env python3
"""Both wire protocols, only the loopback relay. No real client is run."""
import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import time
import tomllib
import urllib.request

args = sys.argv[1:]
here = Path(__file__).parent
env = os.environ
claude = "--mcp-config" in args
get = lambda key: args[args.index(key) + 1]


def send(**fields):
    print(json.dumps(fields), flush=True)


def read():
    return json.loads(sys.stdin.readline())


def post(url, data, headers):
    assert url.startswith("http://127.0.0.1:")
    req = urllib.request.Request(url, json.dumps(data).encode(), {"Content-Type": "application/json", **headers})
    return urllib.request.urlopen(req, timeout=30).read()


if args == ["verify"]:
    assert not list((here / "bin").glob("turn-*"))
    hashes = (here / "digests").read_text().splitlines()
    for folder in ("routed-tasks", "logs", "task-models"):
        paths = [p for p in (here / folder).rglob("*") if p.is_file()]
        assert paths
        for path in paths:
            raw = path.read_bytes()
            assert ("only" + "-fixture").encode() not in raw
            for match in re.findall(rb"[a-f0-9]{64}", raw):
                assert hashlib.sha256(match).hexdigest() not in hashes
    sys.exit()

if claude:
    assert "--strict-mcp-config" in args
    for name in ("SUBPROCESS_ENV_SCRUB", "PROVIDER_MANAGED_BY_HOST", "DISABLE_NONESSENTIAL_TRAFFIC"):
        assert env["CLAUDE_CODE_" + name] == "1"
    word = env["ANTHROPIC_AUTH_TOKEN"]
    url = env["ANTHROPIC_BASE_URL"] + "/v1/messages"
    profile = Path(env["CLAUDE_CONFIG_DIR"])
    model = get("--model")
    mode = get("--permission-mode")
    server = json.loads(Path(get("--mcp-config")).read_text())["mcpServers"]["owo"]
    assert mode == "default" and get("--setting-sources") == ""
    resume = get("--resume") if "--resume" in args else None
elif "OWO_TASK_WORD" in env:
    assert args == ["app-server"]
    word = env["OWO_TASK_WORD"]
    profile = Path(env["CODEX_HOME"])
    config = tomllib.loads((profile / "config.toml").read_text())
    assert config["model_provider"] == "owo_task"
    model = config["model"]
    url = config["model_providers"]["owo_task"]["base_url"] + "/responses"
    init = read()
    assert init["method"] == "initialize"
    send(id=init["id"], result={})
    assert read()["method"] == "initialized"
    start = read()
    assert start["method"] in ("thread/start", "thread/resume")
    if (here / "edit-before-failure").exists():
        Path("notes.txt").write_text("keep this")
        sys.exit(1)
    if (here / "prevent-cleanup").exists():
        clean = {"PATH": os.pathsep.join(env["PATH"].split(os.pathsep)[1:])}
        subprocess.run(["git", "worktree", "unlock", "."], check=True, env=clean)
        subprocess.run(["git", "worktree", "lock", "--reason", "owner", "."], check=True, env=clean)
        sys.exit(1)
    params = start["params"]
    assert params["model"] == model and params["modelProvider"] == "owo_task"
    assert params["approvalsReviewer"] == "user"
    assert "mcp_servers.owo" in params["config"]
    resume = params.get("threadId")
    assert (start["method"] == "thread/resume") == bool(resume)
else:
    # Only the existing stand-ins read the subscription limits.
    runpy.run_path(str(here / (Path(__file__).name + "-plan")))
    sys.exit()

assert not env.get("OWO_GIT_AGENT_TASK_TOKEN") and not env.get("OWO_GIT_AGENT_TASK_APPROVAL")
assert profile.parent.resolve() == here.resolve() / "relay"
mcp = (server["headers"] if claude else params["config"]["mcp_servers.owo"]["http_headers"])["Authorization"].split()[1]
assert not any(word in arg or mcp in arg for arg in args)
assert not any(mcp in value for value in env.values())
bin_dir = Path(env["PATH"].split(os.pathsep)[0])
assert not (bin_dir / "gate.json").exists()
gate = bin_dir.parent / "gate.json"
bridge = bin_dir.parent / "bridge.json"
assert not (gate.stat().st_mode & 0o077 or bridge.stat().st_mode & 0o077)
bridge_key = json.loads(bridge.read_text())["content"][1]
assert bridge_key != mcp and not any(bridge_key in value for value in env.values())
git_key = json.loads(gate.read_text())["content"]["key"]
assert git_key != mcp and not any(git_key in value for value in env.values())
assert ("only" + "-fixture") not in str([args, dict(env)])
assert "ANTHROPIC_API_KEY" not in env and "OPENAI_API_KEY" not in env
session = profile / "fixture-session"
if resume:
    assert session.read_text() == resume
else:
    assert not session.exists()
    session.write_text(profile.name)
for folder in ("routed-tasks", "logs"):
    for file in (here / folder).rglob("*"):
        if file.is_file():
            assert word.encode() not in file.read_bytes()
with (here / "digests").open("a") as out:
    for secret in (word, mcp, git_key, bridge_key):
        print(hashlib.sha256(secret.encode()).hexdigest(), file=out)
if claude:
    msg = read()
    assert msg["type"] == "user"
    text = msg["message"]["content"]
    actual = "acceptEdits" if text == "wrong-mode" else "default"
    send(type="system", subtype="init", session_id=profile.name, model=model, permissionMode=actual)
    if actual != "default":
        time.sleep(120)
        sys.exit(1)
    body = dict(model=model, stream=True, max_tokens=128, messages=[dict(role="user", content=text)])
else:
    send(id=start["id"], result=dict(thread=dict(id=profile.name), model=model, modelProvider="owo_task"))
    msg = read()
    assert msg["method"] == "turn/start"
    text = msg["params"]["input"][0]["text"]
    send(id=msg["id"], result={})
    send(method="turn/started", params=dict(turn=dict(id="turn")))
    body = dict(model=model, stream=True, store=False, input=[dict(type="message", role="user", content=text)])
headers = {"Authorization": "Bearer " + word, "anthropic-version": "2023-06-01"}
if text == "retry":
    try:
        post(url, dict(body, reject=True), headers)
        raise AssertionError()
    except urllib.error.HTTPError as error:
        assert error.code == 429
reply = post(url, body, headers)
if text in ("drop-wire", "stream-failure"):
    time.sleep(120)
assert b"finished" in reply
if text == "wait":
    child = subprocess.Popen(["sleep", "120"], env={"PATH": env["PATH"]})
    (here / "waiting").write_text(str(child.pid))
    time.sleep(120)

if text == "only talk" and not claude:
    send(method="item/completed", params=dict(item=dict(type="agentMessage", id="reply", text="done")))
if text != "only talk":
    item = dict(id="edit", type="fileChange", changes=[dict(path="answer.txt")])
    change = dict(file_path="answer.txt", content="ok")
    if claude:
        tool = dict(id="edit", type="tool_use", name="AskUserQuestion" if text == "question" else "Write", input=change)
        send(type="assistant", message=dict(model=model, content=[tool]))
    else:
        send(method="item/started", params=dict(item=item))
    allow = text != "fail"
    if text == "late":
        args = dict(tool_name="Write", tool_use_id="missing", input=change)
        req = dict(jsonrpc="2.0", id=1, method="tools/call", params=dict(name="approve", arguments=args))
        (here / "pending").touch()
        post(server["url"], req, server["headers"])
        time.sleep(120)
    if text == "approve" or (claude and (text in ("auto", "protected", "full", "plan") or
                                        text.startswith("The check of this project failed"))):
        if claude:
            if text in ("protected", "full"):
                change["file_path"] = ".codex/config.toml"
            arguments = dict(tool_name="Write", tool_use_id="edit", input=change)
            req = dict(jsonrpc="2.0", id=1, method="tools/call", params=dict(name="approve", arguments=arguments))
            answer = json.loads(post(server["url"], req, server["headers"]))
            allow = json.loads(answer["result"]["content"][0]["text"])["behavior"] == "allow"
        else:
            send(id=99, method="item/fileChange/requestApproval", params=dict(itemId="edit"))
            allow = read()["result"]["decision"] == "accept"
    if allow and text not in ("question", "look"):
        Path("answer.txt").write_text("ok")
    if text == "stage":
        service = env["OWO_GIT_AGENT_TASK_URL"]
        query = dict(id=1, method="tools/list", params={"_meta": {"owo-git-agent/connection": "inside"}})
        tools = json.loads(post(service, query, {"Authorization": "Bearer " + bridge_key}))
        names = {tool["name"] for tool in tools["result"]["tools"]}
        assert "project_status" in names and not names.intersection({"approve", "request_git"})
        wish = dict(args=["status"], folder=".", input="", editor=False)
        for endpoint, secret, data in [(service, git_key, dict(id=1, method="tools/list")),
            (service, bridge_key, dict(id=1, method="tools/list")),
            (service.removesuffix("/mcp") + "/git-wishes", mcp, wish)]:
            try:
                post(endpoint, data, {"Authorization": "Bearer " + secret})
                raise AssertionError()
            except urllib.error.HTTPError as error:
                assert error.code == 401
        clean = dict(env)
        for key in ("ANTHROPIC_AUTH_TOKEN", "OWO_TASK_WORD"):
            clean.pop(key, None)
        clean["OWO_GIT_AGENT_TASK_URL"] = "http://127.0.0.1:1/api/v1/mcp"
        staged = subprocess.run(["git", "add", "answer.txt"], env=clean)
        (here / "stage-status").write_text(str(staged.returncode))
    if text.startswith("The check of this project failed"):
        Path("fixed").touch()
    if claude:
        result = dict(type="tool_result", tool_use_id="edit", is_error=not allow)
        send(type="user", message=dict(content=[result]))
    else:
        item["status"] = "completed" if allow else "declined"
        send(method="item/completed", params=dict(item=item))

if claude:
    send(type="assistant", message=dict(model=model, content=[dict(type="text", text="done")]))
    send(type="result", subtype="success", is_error=False, result="", modelUsage={model: {"inputTokens": 999}})
else:
    send(method="thread/tokenUsage/updated", params=dict(tokenUsage=dict(total=dict(inputTokens=999))))
    send(method="turn/completed", params=dict(turn=dict(id="turn", status="completed")))
time.sleep(120)
