#!/usr/bin/env python3
"""Latency of an MCP server on stdio, as a client sees it.

Start to first response: a new process per run, `initialize` written at once, the time until its
answer arrives (median and min of --runs). With --check FILE (run in FILE's directory): one
server, then --runs `tools/call check` of that file, each timed to its answer.

    scripts/mcp_latency.py [--runs N] [--check FILE] COMMAND [ARG...]
"""

import argparse
import json
import os
import statistics
import subprocess
import time

INIT = {
    "jsonrpc": "2.0",
    "id": 0,
    "method": "initialize",
    "params": {
        "protocolVersion": "2025-11-25",
        "capabilities": {},
        "clientInfo": {"name": "latency", "version": "0"},
    },
}


def start(command, cwd):
    return subprocess.Popen(
        command,
        cwd=cwd,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        text=True,
        bufsize=1,
    )


def ask(proc, message):
    """Writes `message`, returns (seconds to the answer with its id, the answer)."""
    began = time.perf_counter()
    proc.stdin.write(json.dumps(message) + "\n")
    proc.stdin.flush()
    while True:
        line = proc.stdout.readline()
        if not line:
            raise SystemExit("the server closed its output")
        answer = json.loads(line)
        if answer.get("id") == message["id"]:
            return time.perf_counter() - began, answer


def stop(proc):
    proc.stdin.close()
    proc.wait(timeout=10)


def show(label, seconds):
    ms = sorted(s * 1000 for s in seconds)
    print(f"{label}: median {statistics.median(ms):.1f} ms, min {ms[0]:.1f} ms ({len(ms)} runs)")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--runs", type=int, default=11)
    parser.add_argument("--check")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    cwd = os.path.dirname(os.path.abspath(args.check)) if args.check else None
    firsts = []
    for _ in range(args.runs):
        proc = start(args.command, cwd)
        firsts.append(ask(proc, INIT)[0])
        stop(proc)
    show("start to first response", firsts)
    if not args.check:
        return
    proc = start(args.command, cwd)
    ask(proc, INIT)
    proc.stdin.write(json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n")
    name = os.path.basename(args.check)
    calls = []
    for i in range(args.runs):
        call = {
            "jsonrpc": "2.0",
            "id": i + 1,
            "method": "tools/call",
            "params": {"name": "check", "arguments": {"paths": [name]}},
        }
        seconds, answer = ask(proc, call)
        if "result" not in answer:
            raise SystemExit(f"check failed: {answer}")
        calls.append(seconds)
    stop(proc)
    show(f"tools/call check {name} ({os.path.getsize(args.check)} bytes)", calls)


if __name__ == "__main__":
    main()
