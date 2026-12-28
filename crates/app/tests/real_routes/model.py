#!/usr/bin/env python3
"""Loopback Chat/Messages model and isolated launchers. Never log request data."""
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
import json
import os
from pathlib import Path
import re
import sys
import tomllib
import uuid


def launch(name, home):
    env = os.environ.copy()
    # Ignore probes by the service unrelated to the routed task.
    if name == "claude":
        endpoint = env.get("ANTHROPIC_BASE_URL", "")
        profile = env.get("CLAUDE_CONFIG_DIR", "")
        word = env.get("ANTHROPIC_AUTH_TOKEN")
    else:
        word = env.get("OWO_TASK_WORD")
        if not word:
            sys.exit(1)
        profile = env["CODEX_HOME"]
        config = tomllib.loads((Path(profile) / "config.toml").read_text())
        assert config["model_provider"] == "owo_task"
        endpoint = config["model_providers"]["owo_task"]["base_url"]
    if not word or not re.fullmatch(r"http://127\.0\.0\.1:[0-9]+/relay/[a-f0-9]+(/v1)?", endpoint):
        sys.exit(1)
    assert Path(profile).resolve().parent == home / "relay"
    assert all(word not in arg for arg in sys.argv)
    assert "ANTHROPIC_API_KEY" not in env and "OPENAI_API_KEY" not in env
    # Block accidental remote traffic even if the client ignores a setting.
    sink = (home / "endpoint").read_text()
    env.update(HOME=str(home / "profile"), DISABLE_AUTOUPDATER="1",
               HTTP_PROXY=sink, HTTPS_PROXY=sink, ALL_PROXY=sink, NO_PROXY="127.0.0.1",
               http_proxy=sink, https_proxy=sink, no_proxy="127.0.0.1")
    os.execvpe(name, [name, *sys.argv[1:]], env)


class Provider(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def plain(self, content):
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(content).encode())

    def do_GET(self):
        if self.path == "/api/tags":
            if Path("unknown").exists():
                return self.send_error(404)
            remote = "remote" if Path("remote").exists() else ""
            return self.plain({"models": [{"name": name, "remote_host": remote}
                                          for name in ("fixture-model", "claude-sonnet-4-6")]})
        if self.path.endswith("/models"):
            return self.plain({"data": [{"id": "fixture-model"}]})
        return self.send_error(404)

    def do_POST(self):
        raw = self.rfile.read(int(self.headers.get("content-length", 0)))
        path = self.path.split("?")[0]
        if path == "/api/show":
            if Path("flip").exists():
                Path("remote").touch()
            if Path("stall").exists():
                import time
                Path("stalled").touch()
                time.sleep(5)
            return self.plain({"model_info": {"fixture.context_length": 8192 if Path("small").exists() else 65536}})
        if path == "/v1/messages/count_tokens":
            return self.plain({"input_tokens": 10})
        if not path.endswith(("/messages", "/chat/completions")):
            return self.send_error(404)
        claude = path.endswith("/messages")
        key = "only" + "-fixture"
        if claude:
            assert self.headers.get("x-api-key") == key and "authorization" not in self.headers
        else:
            assert self.headers.get("authorization") == "Bearer " + key
        data = json.loads(raw)
        model = data["model"]
        assert model.removesuffix("-cloud") == ("claude-sonnet-4-6" if claude else "fixture-model")
        call, text = None, "finished"
        history = json.dumps(data["messages"])
        probe = re.search(r"Call echo once with word (\w+)", history)
        if "drop-wire" in history:
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.end_headers()
            return
        if data.get("reject"):
            return self.send_error(429)
        if probe:
            Path("tried").touch()
            if len(data["messages"]) > 1:
                Path("second-probe").touch()
            elif Path("stall-probe").exists():
                import time
                Path("stalled").touch()
                time.sleep(5)
        if probe and Path("limited").exists():
            return self.send_error(429)
        if probe and not Path("no-tools").exists():
            text = probe[1]
            if len(data["messages"]) == 1:
                call = ("echo", {"word": text})
        elif "route-write-933" in history and data.get("tools"):
            if claude:
                assert b"project-instructions-938" in raw
            if "route-resume-932" in history:
                if "sh check.sh" not in history:
                    call = ("Bash", {"command": "sh check.sh"}) if claude else (
                        "exec_command", {"cmd": "sh check.sh"})
                elif "checked-937" in history:
                    Path("checked").touch()
            elif "made-by-tool" not in history:
                call = ("Write", {"file_path": str(project / "routed.txt"),
                                  "content": "made-by-tool\n"}) if claude else (
                    "exec_command", {"cmd": "echo made-by-tool > routed.txt"})
                if not claude and Path("permission").read_text() == "manual":
                    call[1].update(sandbox_permissions="require_escalated",
                                   justification="Write the test file routed.txt?")
        if not data.get("stream"):
            return self.plain(dict(id="msg_aux", type="message", role="assistant", model=model,
                                   content=[dict(type="text", text=text)], stop_reason="end_turn",
                                   usage=dict(input_tokens=8, output_tokens=2)))
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        uid = uuid.uuid4().hex
        if claude:
            self.event("message_start", message=dict(id="msg_" + uid, type="message",
                       role="assistant", model=model, content=[], stop_reason=None,
                       stop_sequence=None, usage=dict(input_tokens=8, output_tokens=1)))
            if "stream-failure" in history:
                self.event("error", error=dict(message="private"))
                return
            if call:
                block = dict(type="tool_use", id="toolu_" + uid, name=call[0], input={})
                delta = dict(type="input_json_delta", partial_json=json.dumps(call[1]))
            else:
                block = dict(type="text", text="")
                delta = dict(type="text_delta", text=text)
            self.event("content_block_start", index=0, content_block=block)
            self.event("content_block_delta", index=0, delta=delta)
            self.event("content_block_stop", index=0)
            self.event("message_delta", delta=dict(stop_reason="tool_use" if call else "end_turn",
                       stop_sequence=None), usage=dict(output_tokens=2))
            self.event("message_stop")
        else:
            if call:
                function = dict(name=call[0], arguments=json.dumps(call[1]))
                delta = dict(tool_calls=[dict(id="call_" + uid, index=0,
                                             type="function", function=function)])
            else:
                delta = dict(content=text)
            choice = dict(index=0, delta=delta, finish_reason="tool_calls" if call else "stop")
            chunk = dict(choices=[choice], usage=dict(prompt_tokens=8, completion_tokens=2))
            self.wfile.write(f"data: {json.dumps(chunk)}\n\ndata: [DONE]\n\n".encode())

    def event(self, kind, **fields):
        data = json.dumps(dict(type=kind, **fields))
        self.wfile.write(f"event: {kind}\ndata: {data}\n\n".encode())


script = Path(__file__).resolve()
if script.name.startswith("launch-"):
    launch(script.name.removeprefix("launch-"), script.parent)
else:
    project = Path(sys.argv[1]).resolve()
    server = ThreadingHTTPServer(("127.0.0.1", 0), Provider)
    print(f"http://127.0.0.1:{server.server_port}", flush=True)
    server.serve_forever()
