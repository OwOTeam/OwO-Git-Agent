#!/usr/bin/env python3
"""Loopback-only model for real_copies. Never save requests or credentials."""
import json
import os
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import sys


def launch(name, home):
    url = (home / "url").read_text()
    assert url.startswith("http://127.0.0.1:")
    assert os.environ["OWO_GIT_AGENT_ASK_COPY"] == "1"
    env = {k: v for k, v in os.environ.items()
           if k.startswith("GIT_CONFIG_") or k in ("PATH", "OWO_GIT_AGENT_ASK_COPY",
                                                  "DISABLE_NONESSENTIAL_TRAFFIC",
                                                  "CLAUDE_CODE_ENABLE_TELEMETRY")}
    env.update(HOME=str(home), CODEX_HOME=str(home / "agents/codex"),
               CLAUDE_CONFIG_DIR=str(home / "agents/claude"),
               ANTHROPIC_BASE_URL=url, ANTHROPIC_API_KEY="fixture" + "-only",
               FAKE_WORD="test" + "-only", DISABLE_AUTOUPDATER="1",
               HTTP_PROXY=url, HTTPS_PROXY=url, ALL_PROXY=url, NO_PROXY="127.0.0.1",
               http_proxy=url, https_proxy=url, no_proxy="127.0.0.1")
    os.execvpe(name, [name, *sys.argv[1:]], env)


class Model(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_HEAD(self):
        self.send_response(200)
        self.end_headers()

    def do_POST(self):
        body = self.rfile.read(int(self.headers.get("content-length", 0)))
        data = json.loads(body or b"{}")
        path = self.path.split("?")[0]
        if path.endswith("/count_tokens"):
            self.plain({"input_tokens": 10})
            return
        if not path.endswith(("/messages", "/responses")):
            self.send_error(404)
            return
        claude = path.endswith("/messages")
        for tool in data.get("tools", []):
            if (claude or tool.get("type") != "namespace" or tool.get("name") != "message_user"
                    or any(sub.get("name") != "request_user_input" or sub.get("type") != "function"
                           for sub in tool.get("tools", []))):
                Path("unexpected-tool").touch()
        if b"notebook" in body and b"copy-probe" in body:
            Path("claude-seen" if claude else "codex-seen").touch()
        if claude and not data.get("stream"):
            self.plain(dict(id="m4", type="message", role="assistant", model=data["model"],
                            content=[dict(type="text", text="answer from fixture")],
                            stop_reason="end_turn", stop_sequence=None,
                            usage=dict(input_tokens=9, output_tokens=5)))
            return
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()
        if claude:
            self.event("message_start", message=dict(id="m4", type="message", role="assistant",
                       model=data["model"], content=[], stop_reason=None, stop_sequence=None,
                       usage=dict(input_tokens=9, output_tokens=1)))
            self.event("content_block_start", index=0, content_block=dict(type="text", text=""))
            self.event("content_block_delta", index=0, delta=dict(type="text_delta", text="answer from fixture"))
            self.event("content_block_stop", index=0)
            self.event("message_delta", delta=dict(stop_reason="end_turn", stop_sequence=None),
                       usage=dict(output_tokens=5))
            self.event("message_stop")
            return
        self.event("response.created", response={"id": "r4"})
        item = dict(type="message", id="i4", role="assistant",
                    content=[dict(type="output_text", text="answer from fixture")])
        self.event("response.output_item.added", output_index=0, item=item)
        self.event("response.output_item.done", output_index=0, item=item)
        usage = dict(input_tokens=10, output_tokens=5, total_tokens=15,
                     input_tokens_details=dict(cached_tokens=0),
                     output_tokens_details=dict(reasoning_tokens=0))
        self.event("response.completed", response=dict(id="r4", usage=usage))

    def event(self, kind, **fields):
        data = json.dumps(dict(type=kind, **fields))
        self.wfile.write(f"event: {kind}\ndata: {data}\n\n".encode())

    def plain(self, data):
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(data).encode())


script = Path(__file__).resolve()
if script.name in ("claude", "codex"):
    launch(script.name, script.parent)
else:
    server = ThreadingHTTPServer(("127.0.0.1", 0), Model)
    print(f"http://127.0.0.1:{server.server_port}", flush=True)
    server.serve_forever()
