"""Shared helpers for tools that run headless Claude Code (`claude -p --output-format stream-json`):
version, event parsing, tool calls and results, the final result, one run with a timeout, a spend cap."""

import json
import subprocess
import threading


def claude_version():
    r = subprocess.run(["claude", "--version"], capture_output=True, text=True)
    return r.stdout.strip().split()[0] if r.returncode == 0 else None


def iter_events(text):
    """The JSON events of a stream-json transcript; lines that are not JSON are skipped."""
    for line in text.splitlines():
        try:
            ev = json.loads(line)
        except ValueError:
            continue
        if isinstance(ev, dict):
            yield ev


def final_result(events):
    """The last `result` event, or {}."""
    out = {}
    for ev in events:
        if ev.get("type") == "result":
            out = ev
    return out


def tool_uses(events):
    """Every tool call of the assistant: [{id, name, input}] in order."""
    out = []
    for ev in events:
        if ev.get("type") != "assistant":
            continue
        for b in (ev.get("message") or {}).get("content") or []:
            if b.get("type") == "tool_use":
                out.append({"id": b.get("id"), "name": b.get("name"), "input": b.get("input") or {}})
    return out


def tool_results(events):
    """Tool results by tool_use id, as text."""
    out = {}
    for ev in events:
        if ev.get("type") != "user":
            continue
        content = (ev.get("message") or {}).get("content")
        if not isinstance(content, list):
            continue
        for b in content:
            if b.get("type") != "tool_result":
                continue
            c = b.get("content")
            if isinstance(c, list):
                c = "\n".join(x.get("text", "") for x in c if isinstance(x, dict))
            out[b.get("tool_use_id")] = c if isinstance(c, str) else ""
    return out


def run_claude(args, cwd, env, timeout, stdout_path, stderr_path=None):
    """Run `claude` with the arguments; stdout goes to a file. Returns the exit code, or "timeout"."""
    with open(stdout_path, "w") as out, open(stderr_path or "/dev/null", "w") as err:
        try:
            return subprocess.run(
                ["claude", *args],
                cwd=cwd,
                env=env,
                stdout=out,
                stderr=err,
                stdin=subprocess.DEVNULL,
                timeout=timeout,
            ).returncode
        except subprocess.TimeoutExpired:
            return "timeout"


class Spend:
    """A thread-safe spend counter with a cap."""

    def __init__(self, cap):
        self.cap = cap
        self.total = 0.0
        self._lock = threading.Lock()

    def add(self, usd):
        with self._lock:
            self.total += usd or 0

    def exhausted(self):
        with self._lock:
            return self.total >= self.cap
