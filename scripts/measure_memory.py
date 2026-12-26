#!/usr/bin/env python3
"""How much memory the service needs while somebody looks at the desks.

    python3 scripts/measure_memory.py                          7 minutes, with target/release
    python3 scripts/measure_memory.py --minutes 1 --size 200   a quick try
    python3 scripts/measure_memory.py --compare <program>      the same answers as another version?

It invents the conversations of one large project (15 with 141 helpers, 1.3 GB), starts a service
of its own on a free port, and asks like the page does, but three times as fast, while the
conversations go on. All of it lies in a temporary folder and is removed at the end. The service
you use, its settings and your conversations are not touched.

Ends with 1 if the service needed more than the limit at any time, or if an answer was different.
"""

import argparse
import ctypes
import json
import os
import random
import re
import shutil
import socket
import subprocess
import sys
import tempfile
import threading
import time
import urllib.parse
import urllib.request
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
NAME = "owo-git-agent.exe" if os.name == "nt" else "owo-git-agent"
# Megabytes of a large project as it was found on 2026-12-26, by file.
TALKS = (170, 111, 103, 94, 82, 71, 70, 18, 16, 13, 11, 7, 1, 1, 1)
HELPERS, HELPERS_MB = 141, 560
# What the page asks for, and after how many seconds again.
DESKS, LAMPS, QUEUE, PAGE, STATUS, SUMMARIES, LIST = 5, 5, 5, 15, 15, 20, 30

chance = random.Random(7)


def corpus() -> str:
    """Text with the letters, lines and words of real work."""
    files = sorted(ROOT.glob("crates/*/src/**/*.rs"))[:300]
    return "".join(file.read_text(encoding="utf-8") for file in files)


WORDS = corpus()


def text(mean: float) -> str:
    length = max(1, int(min(chance.expovariate(1 / mean), mean * 12)))
    start = chance.randrange(max(1, len(WORDS) - length))
    return WORDS[start:start + length]


def name() -> str:
    return str(uuid.UUID(int=chance.getrandbits(128), version=4))


def stamp(seconds: float) -> str:
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(seconds)) + f".{int(seconds % 1 * 1000):03}Z"


class Talk:
    """One file of Claude Code. It goes on where it is."""

    def __init__(self, path: Path, repo: Path, helper: bool, at: float):
        path.parent.mkdir(parents=True, exist_ok=True)
        self.path, self.repo, self.helper, self.at = path, repo, helper, at
        self.file = path.open("a", encoding="utf-8", newline="\n")
        self.size = self.useful = self.rounds = 0

    def put(self, event: dict, useful: bool = True) -> None:
        line = json.dumps(event, ensure_ascii=False, separators=(",", ":")) + "\n"
        size = self.file.write(line)
        self.size += size
        self.useful += size if useful else 0

    def say(self, kind: str, message: dict, **more) -> None:
        self.at += 0.4
        self.put({"isSidechain": self.helper, "type": kind, "uuid": name(), "timestamp": stamp(self.at),
                  "cwd": str(self.repo), "sessionId": self.path.stem, "gitBranch": "main", "message": message, **more})

    def answer(self, block: dict, stop: str) -> None:
        used = {"input_tokens": 3, "cache_creation_input_tokens": 900, "cache_read_input_tokens": 90_000,
                "output_tokens": 400}
        self.say("assistant", {"model": "claude-opus-5-6", "id": f"msg_{name()}", "role": "assistant",
                               "content": [block], "stop_reason": stop, "usage": used})

    def round(self) -> None:
        self.rounds += 1
        if self.rounds % 25 == 1:
            self.say("user", {"role": "user", "content": text(600)})
        if self.rounds % 25 == 0:
            self.answer({"type": "text", "text": text(250)}, "end_turn")
            return
        call, kind = f"toolu_{name()}", chance.random()
        file = str(self.repo / "src" / f"{chance.randrange(300)}.rs")
        if kind < 0.5:
            tool, given, out = "Bash", {"command": text(350), "description": text(45)}, text(2500)
        elif kind < 0.72:
            given = {"file_path": file, "old_string": text(400), "new_string": text(700)}
            tool, out = "Edit", text(4000)
        elif kind < 0.96:
            tool, given, out = "Read", {"file_path": file}, text(12_000)
        elif kind < 0.98 and not self.helper:
            tool, given, out = "SendMessage", {"to": f"local_{name()}", "message": text(900)}, "ok"
        else:
            steps = [{"content": text(40), "status": "pending"} for _ in range(8)]
            tool, given, out = "TodoWrite", {"todos": steps}, "ok"
        self.answer({"type": "tool_use", "id": call, "name": tool, "input": given}, "tool_use")
        result = {"tool_use_id": call, "type": "tool_result", "content": out, "is_error": False}
        self.say("user", {"role": "user", "content": [result]}, toolUseResult={"stdout": out})

    def fill(self, size: float) -> None:
        while self.size < size:
            # About half of a file is nothing that the program reads.
            if self.useful > self.size * 0.55:
                self.put({"type": "api-request-blob", "message": text(200_000)}, useful=False)
            else:
                self.round()
        self.file.flush()


def begin_again(old: Path, repo: Path, share: float) -> Path:
    """What Claude Code does when a conversation goes on in a new file, or is forked."""
    new = old.with_name(f"{name()}.jsonl")
    lines = old.read_text(encoding="utf-8").splitlines(keepends=True)
    with new.open("w", encoding="utf-8", newline="\n") as file:
        for line in lines[:max(1, int(len(lines) * share))]:
            file.write(line.replace(old.stem, new.stem))
    talk = Talk(new, repo, False, time.time() - 3 * 3600)
    for _ in range(60):
        talk.round()
    talk.file.close()
    return new


def invent(world: Path, megabytes: float) -> tuple[Path, list[Path]]:
    """A repository, and the conversations about it. The largest comes first."""
    repo = world / "app"
    repo.mkdir()
    (repo / "a.txt").write_text("a\n", encoding="utf-8")
    who = ["-c", "user.name=Ann", "-c", "user.email=ann@example.com", "-c", "commit.gpgsign=false"]
    for command in (["init", "-q", "-b", "main"], ["add", "a.txt"], [*who, "commit", "-q", "-m", "feat: begin"]):
        subprocess.run(["git", *command], cwd=repo, check=True)
    folder = re.sub(r"[^A-Za-z0-9]", "-", str(repo))
    place = world / "home" / "agents" / "claude" / "projects" / folder
    scale = megabytes / (sum(TALKS) + HELPERS_MB) * 1e6
    paths = []
    for at, size in enumerate(TALKS):
        path = place / f"{name()}.jsonl"
        talk = Talk(path, repo, False, time.time() - (2 + at * 8) * 3600)
        talk.put({"type": "custom-title", "customTitle": f"[WIP-Dev] Part {at}", "sessionId": path.stem})
        talk.fill(size * scale)
        talk.file.close()
        paths.append(path)
    for at in range(HELPERS):
        of = paths[at % 8]
        talk = Talk(of.with_suffix("") / "subagents" / f"agent-{at:04}.jsonl", repo, True,
                    time.time() - (2 + at) * 3600)
        # A few are large, and most are small.
        talk.fill(HELPERS_MB * scale / (at + 4) / sum(1 / (one + 4) for one in range(HELPERS)))
        talk.file.close()
    paths.append(begin_again(paths[7], repo, 1.0))
    paths.append(begin_again(paths[8], repo, 0.5))
    return repo, paths


def memory(process: subprocess.Popen) -> float:
    """Megabytes that the program has right now."""
    if sys.platform == "linux":
        status = Path(f"/proc/{process.pid}/status").read_text(encoding="utf-8")
        return int(re.search(r"VmRSS:\s+(\d+)", status)[1]) / 1000
    if os.name == "nt":
        class Counters(ctypes.Structure):
            _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32)] + [
                (field, ctypes.c_size_t) for field in ("peak", "now", "a", "b", "c", "d", "e", "f")]
        found = Counters(cb=ctypes.sizeof(Counters))
        ask = ctypes.windll.kernel32.K32GetProcessMemoryInfo
        ask.argtypes = [ctypes.c_void_p, ctypes.c_void_p, ctypes.c_uint32]
        if not ask(int(process._handle), ctypes.byref(found), found.cb):
            raise OSError("Windows does not say how much memory it has")
        return found.now / 1e6
    said = subprocess.run(["ps", "-o", "rss=", "-p", str(process.pid)], capture_output=True, text=True, check=True)
    return int(said.stdout) / 1000


class Service:
    """A service of its own, with folders of its own."""

    def __init__(self, program: Path, world: Path):
        self.home = world / "home"
        for item in self.home.iterdir():
            if item.name != "agents":
                shutil.rmtree(item) if item.is_dir() else item.unlink()
        settings = {"read_claude": True, "read_codex": False, "updates": "never", "fetch_minutes": 0,
                    "guide_done": True, "offer_skill_pack": False}
        (self.home / "settings.json").write_text(json.dumps({"schema_version": 1, "content": settings}),
                                                 encoding="utf-8")
        with socket.socket() as free:
            free.bind(("127.0.0.1", 0))
            self.port = free.getsockname()[1]
        self.token = None
        self.log = (world / "log").open("a", encoding="utf-8")
        self.process = subprocess.Popen([program, "serve", "--port", str(self.port)], env=self.surroundings(world),
                                        cwd=world, stdout=subprocess.PIPE, stderr=self.log, text=True)
        code = next((found[1] for line in self.process.stdout if (found := re.search(r"code=([0-9a-f]+)", line))), None)
        if code is None:
            sys.exit(f"The service did not start. It says:\n{(world / 'log').read_text(encoding='utf-8')[-2000:]}")
        threading.Thread(target=self.process.stdout.read, daemon=True).start()
        self.token = json.loads(self.ask("/session", body={"code": code}))["token"]

    def surroundings(self, world: Path) -> dict[str, str]:
        """Nothing of the user: no keys, no agents, no messages on the screen."""
        private = ("ANTHROPIC_", "CLAUDE", "CODEX", "OPENAI_", "OWO_", "DBUS_", "GIT_")
        env = {key: value for key, value in os.environ.items()
               if not key.startswith(private) and not key.endswith("_API_KEY")}
        user = world / "user"
        user.mkdir(exist_ok=True)
        for key in ("HOME", "USERPROFILE", "XDG_CONFIG_HOME", "XDG_CACHE_HOME", "XDG_STATE_HOME", "GNUPGHOME"):
            env[key] = str(user)
        for key in ("CLAUDE", "CLAUDE_APP_DATA", "CODEX", "GH", "SPEAKER"):
            env[f"OWO_GIT_AGENT_{key}"] = str(user / "nothing")
        for key in ("CHATGPT", "GITHUB_API", "MCP_MARKET", "SKILLS_API", "WIKIS"):
            env[f"OWO_GIT_AGENT_{key}"] = "http://127.0.0.1:1"
        return {**env, "OWO_GIT_AGENT_HOME": str(self.home), "GIT_CONFIG_GLOBAL": str(user / "gitconfig")}

    def ask(self, path: str, body: dict | None = None, **query: str) -> bytes:
        address = f"http://127.0.0.1:{self.port}/api/v1{path}"
        if query:
            address += "?" + urllib.parse.urlencode(query)
        headers = {"content-type": "application/json"}
        if self.token:
            headers["authorization"] = f"Bearer {self.token}"
        if body is not None:
            headers["idempotency-key"] = str(uuid.uuid4())
        data = None if body is None else json.dumps(body).encode()
        with urllib.request.urlopen(urllib.request.Request(address, data, headers), timeout=300) as answer:
            return answer.read()

    def add(self, repo: Path) -> str:
        """The address of the project."""
        self.ask("/projects", body={"paths": [str(repo)]})
        return f"/projects/{json.loads(self.ask('/projects'))['projects'][0]['id']}"

    def stop(self) -> None:
        self.process.terminate()
        try:
            self.process.wait(20)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        self.log.close()


def measure(options: argparse.Namespace, world: Path, repo: Path, paths: list[Path]) -> bool:
    service = Service(options.program, world)
    over, asked, wrong = threading.Event(), [], []

    def again(every: float, work) -> threading.Thread:
        def run() -> None:
            while not over.is_set():
                begun = time.monotonic()
                try:
                    work()
                except (OSError, ValueError) as error:
                    wrong.append(str(error))
                over.wait(max(0.01, every / options.faster - (time.monotonic() - begun)))
        thread = threading.Thread(target=run, daemon=True)
        thread.start()
        return thread

    try:
        project = service.add(repo)
        since = stamp(time.time() - 86_400)
        one = f"{project}/board/work/claude/{paths[1].stem}"

        def desks() -> None:
            service.ask(f"{project}/board/desks", since=since)
            asked.append(None)

        # The second conversation and a few helpers are at work.
        busy = [paths[1], *sorted(paths[0].with_suffix("").glob("subagents/*.jsonl"))[:4]]
        talks = [Talk(path, repo, path.stem.startswith("agent-"), time.time()) for path in busy]

        def write() -> None:
            for talk in talks:
                talk.at = time.time()
                talk.round()
                talk.file.flush()

        threads = [
            again(DESKS, desks),
            again(LAMPS, lambda: service.ask("/agents/lamps")),
            again(QUEUE, lambda: service.ask("/queue")),
            again(PAGE, lambda: service.ask(one, limit="500")),
            again(STATUS, lambda: service.ask(f"{project}/status")),
            again(SUMMARIES, lambda: service.ask("/projects/summaries")),
            again(LIST, lambda: service.ask(f"{project}/board/work", lately="week")),
            again(6, write),
        ]
        begun, most, shown = time.monotonic(), 0.0, 0
        while (passed := time.monotonic() - begun) < options.minutes * 60:
            now = memory(service.process)
            most = max(most, now)
            if passed >= shown:
                print(f"{passed:5.0f} s  {len(asked):4} times the desks  {now:6.0f} MB", flush=True)
                shown += 30
            time.sleep(1)
        over.set()
        for thread in threads:
            thread.join(60)
        for talk in talks:
            talk.file.close()
        most = max(most, last := memory(service.process))
        print(f"{'done':>7}  {len(asked):4} times the desks  {last:6.0f} MB")
    finally:
        over.set()
        service.stop()
    if wrong:
        print(f"{len(wrong)} requests failed, the first one: {wrong[0]}")
    if not asked:
        sys.exit("Nobody got an answer, so this says nothing.")
    good = most < options.limit and not wrong
    print(f"{'Good' if good else 'NOT GOOD'}: at most {most:.0f} MB, and the limit is {options.limit} MB.")
    return good


def compare(options: argparse.Namespace, world: Path, repo: Path, paths: list[Path]) -> bool:
    """Nobody writes meanwhile, so every byte has to be the same."""
    since, found = stamp(time.time() - 86_400), []
    helper = next(paths[0].with_suffix("").glob("subagents/*.jsonl"))
    actors = [path.stem for path in (paths[0], paths[7], paths[8], *paths[-2:])]
    actors.append(f"{paths[0].stem}:{helper.stem.removeprefix('agent-')}")
    for program in (options.compare, options.program):
        service = Service(program, world)
        try:
            board = f"{service.add(repo)}/board"
            answers = {"desks": service.ask(f"{board}/desks", since=since)}
            for lately in ("now", "week", "all"):
                answers[f"list, {lately}"] = service.ask(f"{board}/work", lately=lately)
            for at, actor in enumerate(actors):
                answers[f"conversation {at}"] = service.ask(f"{board}/work/claude/{actor}", limit="5000")
            answers["lamps"] = service.ask("/agents/lamps")
            # Again, from what is remembered by now.
            answers["desks, again"] = service.ask(f"{board}/desks", since=since)
        finally:
            service.stop()
        found.append(answers)
    old, new = found
    for what, answer in old.items():
        print(f"{'same     ' if answer == new[what] else 'DIFFERENT'}  {what:16} {len(answer):9} bytes")
    return old == new


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--program", type=Path, default=ROOT / "target" / "release" / NAME)
    parser.add_argument("--compare", type=Path, metavar="PROGRAM", help="another version of the program")
    parser.add_argument("--minutes", type=float, default=7)
    parser.add_argument("--size", type=float, default=sum(TALKS) + HELPERS_MB, help="megabytes of conversations")
    parser.add_argument("--faster", type=float, default=3, help="so many times as fast as the page")
    parser.add_argument("--limit", type=float, default=400, help="megabytes that are allowed")
    options = parser.parse_args()
    for program in filter(None, (options.program, options.compare)):
        if not program.is_file():
            sys.exit(f"{program} is not there. Build it first: cargo build --release")
    room = shutil.disk_usage(tempfile.gettempdir()).free / 1e6
    if room < options.size * 2:
        sys.exit(f"There are only {room:.0f} MB left in {tempfile.gettempdir()}.")
    # What Git calls the folder, also if a link leads there.
    with tempfile.TemporaryDirectory(prefix="owo-memory-", ignore_cleanup_errors=True) as folder:
        world = Path(folder).resolve()
        (world / "home").mkdir()
        print(f"Inventing {options.size:.0f} MB of conversations ...", flush=True)
        repo, paths = invent(world, options.size)
        good = (compare if options.compare else measure)(options, world, repo, paths)
    sys.exit(0 if good else 1)


if __name__ == "__main__":
    main()
