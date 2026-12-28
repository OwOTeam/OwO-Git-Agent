"""One disposable turn for the two stand-ins. Never loads agent settings."""

import json
import os
from pathlib import Path
import subprocess
import sys
import time


def send(**message):
    print(json.dumps(message), flush=True)


def receive():
    return json.loads(sys.stdin.readline())


def question(text):
    Path("ask-input").write_text(text, encoding="utf-8")
    if any(word in text for word in ("wait-copy", "use-tool", "get-permission")):
        # Without the whole process group this one remains after cancellation.
        child = subprocess.Popen(
            [sys.executable, "-c", "import time; time.sleep(120)"],
            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
        )
        Path("ask-child-pid").write_text(str(child.pid))
    # This file signals that the process is ready to be stopped.
    ready = Path(f"ask-pid-{os.getpid()}")
    ready.write_text(str(os.getpid()))
    ready.replace("ask-pid")
    if "wait-copy" in text:
        time.sleep(120)
        sys.exit(1)
    return "Answer " + "ghp_" + "w4VbN8sYc3Hd" * 3 + "\u202e" + "长" * 16000


def answer(name, args, key):
    Path("ask-args").write_text(json.dumps(args))
    assert "OWO_GIT_AGENT_TASK_URL" not in os.environ
    assert "OWO_GIT_AGENT_TASK_TOKEN" not in os.environ
    assert any(value.startswith("url.push-is-off://.") for var, value in os.environ.items()
               if var.startswith("GIT_CONFIG_KEY_"))
    if Path("ask-version").exists():
        sys.exit("unknown configuration field `future`")
    key = key or Path("ask-key").exists()
    if name == "claude":
        claude(args, key)
    else:
        codex(args, key)


def claude(args, key):
    def value(flag):
        return args[args.index(flag) + 1]

    for flag in ["-p", "--fork-session", "--no-session-persistence", "--safe-mode",
                 "--strict-mcp-config", "--disable-slash-commands", "--verbose"]:
        assert flag in args
    for flag in ["--permission-prompt-tool", "--allowedTools", "--mcp-config", "--model"]:
        assert flag not in args
    assert value("--resume") and value("--tools") == ""
    assert value("--disallowedTools") == "mcp__*"
    assert value("--permission-mode") == "dontAsk"
    assert value("--input-format") == value("--output-format") == "stream-json"
    def control(name, **reply):
        incoming = receive()
        assert incoming["type"] == "control_request" and incoming["request"]["subtype"] == name
        send(type="control_response", response={"request_id": incoming["request_id"],
             "subtype": "success", "response": reply})

    account = {"apiProvider": "firstParty", "tokenSource": "none" if key else "claude.ai",
               "apiKeySource": "ANTHROPIC_API_KEY" if key else "none"}
    if not key:
        account["subscriptionType"] = "max"
    control("initialize", account={} if Path("ask-no-account").exists() else account,
            current_permission_mode="default" if Path("ask-permissions").exists() else "dontAsk",
            claude_code_version="2.1.200" if Path("ask-old").exists() else "2.1.358")
    control("mcp_status", mcpServers=[{"name":"other"}] if Path("ask-forced-server").exists() else [])

    def usage(count):
        return {"claude-test": {"inputTokens": 1200 * count, "outputTokens": 340 * count,
                "cacheReadInputTokens": 8000 * count, "cacheCreationInputTokens": 0,
                "provider": "firstParty", "costUSD": 0.0125 * count}}

    limits = [{"kind": "weekly_all", "group": "weekly", "scope": None,
               "percent": 97 if Path("ask-fresh-quota").exists() else 70,
               "resets_at": "2100-01-03T00:00:00Z"}]
    control("get_usage", session={"model_usage": usage(1)}, subscription_type=None if key else "max",
            rate_limits_available=not key, rate_limits={"limits": limits})
    user = receive()
    assert user["type"] == "user"
    text = user["message"]["content"]
    assert text and text not in args
    send(type="system", subtype="init", session_id="copy-" + value("--resume"),
         permissionMode="dontAsk", apiKeySource=account["apiKeySource"], tools=[], mcp_servers=[])
    reply = question(text)
    if "use-tool" in text:
        block = {"type": "tool_use", "name": "Bash", "id": "tool"}
        send(type="assistant", message={"content": [{"type": "text", "text": "discard me"}, block]})
        time.sleep(120)
    if "get-permission" in text:
        send(type="control_request", request_id="permission", request={"subtype": "can_use_tool"})
        time.sleep(120)
    send(type="assistant", message={"model": "claude-test", "content": [{"type": "text", "text": reply}]})
    send(type="result", subtype="success", is_error=False, result=reply, modelUsage=usage(2))


def codex(args, key):
    assert "app-server" in args
    cli = [args[i+1] for i, flag in enumerate(args) if flag == "-c"]
    assert "features.hooks=false" in cli and "features.plugins=false" in cli

    def request(method):
        message = receive()
        assert message["method"] == method
        return message.get("id"), message.get("params", {})

    send(id=request("initialize")[0], result={})
    request("initialized")
    assert "features.skills=false" not in cli
    call, params = request("config/read")
    assert Path(params["cwd"]).resolve() == Path.cwd()
    settings = {"mcp_servers": {"personal": {"command": "private-config"},
                               "owo": {"url": "private-address"}},
                "plugins": {"test@home": {"enabled": True}},
                # The real one always reports this.
                "chatgpt_base_url": "https://chatgpt.com/backend-api/"}
    if Path("ask-gateway").exists():
        settings["openai_base_url"] = "private-address"
    if Path("ask-chatgpt-gateway").exists():
        settings["chatgpt_base_url"] = "https://gateway.example.com/backend-api/"
    send(id=call, result={"config": settings, "origins": {}})
    call, params = request("configRequirements/read")
    otel = {"exporter": {"otlp_http": {}}} if Path("ask-otel").exists() else None
    send(id=call, result={"requirements": {"otel": otel}})
    if otel:
        Path("ask-forked").write_text(str(receive()))
        sys.exit(1)

    def features(thread):
        call, params = request("experimentalFeature/list")
        assert params["threadId"] == thread and "in_app_browser" in params["names"]
        def active(name):
            return name == "unified_exec" or bool(thread and name == "hooks" and Path("ask-forced-hook").exists())
        send(id=call, result={"data": [{"name": name, "enabled": active(name)} for name in params["names"]]})

    features(None)
    call, params = request("skills/list")
    assert Path(params["cwds"][0]).resolve() == Path.cwd()
    send(id=call, result={"data": [{"cwd": params["cwds"][0], "skills": [{"name": "local"}], "errors": []}]})
    call, params = request("thread/fork")
    assert params["threadId"] and Path(params["path"]).is_file()
    assert params["ephemeral"] is True and params["excludeTurns"] is True
    assert params["sandbox"] == "read-only" and params["approvalPolicy"] == "never"
    assert "model" not in params and "modelProvider" not in params
    assert "deferGoalContinuation" not in params
    config = params["config"]
    assert "features.skills" not in config
    for entry in ("mcp_servers.personal", "mcp_servers.owo", "plugins.test@home"):
        assert config[entry + ".enabled"] is False
    for flag in ("shell_tool", "unified_exec", "apps", "plugins", "hooks", "image_generation",
                 "browser_use", "computer_use", "multi_agent", "goals", "memories"):
        assert config["features." + flag] is False
    assert config["web_search"] == "disabled"
    assert config["skills.config"] == [{"name": "local", "enabled": False}]
    assert "private-address" not in str(params) and "private-config" not in str(params)
    thread = "copy-" + params["threadId"]
    send(id=call, result={"thread": {"id": thread, "ephemeral": True, "forkedFromId": params["threadId"]},
         "sandbox": {"type": "readOnly"}, "approvalPolicy": "never",
         "model": "gpt-5.5", "modelProvider": "openai"})
    features(thread)
    for page in [1, 2]:
        call, params = request("mcpServerStatus/list")
        assert params["threadId"] == thread and params["detail"] == "toolsAndAuthOnly"
        assert params.get("cursor") == (None if page == 1 else "next")
        status = "ready" if page == 2 and Path("ask-forced-server").exists() else "disabled"
        tools = {"read": {}} if page == 2 and Path("ask-server-tools").exists() else {}
        entry = {"name": str(page), "runtimeStatus": status, "tools": tools}
        send(id=call, result={"data": [entry], "nextCursor": "next" if page == 1 else None})
    ids = {"threadId": thread, "turnId": "turn"}
    last = {"inputTokens": 10, "cachedInputTokens": 4, "outputTokens": 2}
    old = {"inputTokens": 11, "cachedInputTokens": 0, "outputTokens": 5}
    email = "other@example.com" if Path("ask-switched").exists() else "Someone@example.com"
    account = {"type": "apiKey"} if key else {"type": "chatgpt", "planType": "plus", "email": email}
    call, _ = request("account/read")
    if Path("ask-live-baseline").exists():
        old["inputTokens"] += 30
        send(method="thread/tokenUsage/updated", params={**ids, "tokenUsage": {"last": old, "total": old}})
    send(id=call, result={"account": account})
    if not key and not Path("ask-gateway").exists():
        percent = 97 if Path("ask-fresh-quota").exists() else 70
        period = {"usedPercent": percent, "windowDurationMins": 10080, "resetsAt": 4102444800}
        send(id=request("account/rateLimits/read")[0], result={"rateLimits": {"primary": period}})
    call, params = request("turn/start")
    assert params["threadId"] == thread and len(params["input"]) == 1
    text = params["input"][0]["text"]
    assert text and text not in args
    if "reject-turn" in text:
        send(id=call, error={"message": "turn rejected", "code": -32602})
        return
    total = {field: count + old[field] for field, count in last.items()}
    if "early-usage" in text:
        # A smaller last request than the increase of the total.
        part = {"inputTokens": 4, "cachedInputTokens": 1, "outputTokens": 1}
        send(method="thread/tokenUsage/updated", params={**ids, "tokenUsage": {"last": part, "total": total}})
        period["usedPercent"] = 71
        send(method="account/rateLimits/updated", params={"rateLimits": {"primary": period}})
    if "no-reply" not in text:
        send(id=call, result={"turn": {"id": "turn"}})
    reply = question(text)
    if "use-tool" in text:
        send(method="item/started", params={**ids, "item": {"type": "mcpToolCall", "id": "tool"}})
        time.sleep(120)
    if "get-permission" in text:
        send(id=543, method="item/commandExecution/requestApproval", params=ids)
        time.sleep(120)
    if "message-user" in text:
        item = {"type": "dynamicToolCall", "namespace": "message_user", "tool": "request_user_input"}
        send(method="item/started", params={**ids, "item": item})
        time.sleep(120)
    if "later-quota" in text:
        period["usedPercent"] = 99
        send(method="account/rateLimits/updated", params={"rateLimits": {"primary": period}})
    for _ in range(2):
        send(method="thread/tokenUsage/updated", params={**ids, "tokenUsage": {"last": last, "total": total}})
    send(method="item/completed", params={**ids, "item": {"type": "agentMessage", "text": reply}})
    send(method="turn/completed", params={"threadId": thread, "turn": {"id": "turn", "status": "completed"}})
