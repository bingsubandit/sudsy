"""Wall time of rustfmt on the whole Rust corpus, one thread (the bar of the Rust formatter: docs/ai/design/rust.md).

Usage: python3 -I scripts/evidence_rust_rustfmt_time.py <list.tsv> [runs]
The list is the one scripts/evidence_rust_tools.py writes (path, edition). One `rustfmt --check` process per file, the file
on stdin, the file's edition, the configuration of its project, run one after the other; best of `runs` (default 3). The
toolchain binary is called directly (no rustup proxy). Also prints the time of one run on an empty input (process start).
"""

import os
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import evidence_rust_tools as t

TOOLCHAIN = t.TOOLCHAIN


def main():
    rows = [l.rstrip("\n").split("\t") for l in open(sys.argv[1], encoding="utf-8")]
    runs = int(sys.argv[2]) if len(sys.argv) > 2 else 3
    exe = subprocess.run(
        ["rustup", "which", "rustfmt", "--toolchain", TOOLCHAIN],
        capture_output=True,
        text=True,
        check=True,
    ).stdout.strip()
    env = dict(os.environ, RUSTUP_TOOLCHAIN=TOOLCHAIN)
    jobs = []
    for path, ed in rows:
        f = Path(path)
        cfg = t.above(f, t.CONFIG_NAMES)
        args = [exe, "--check", "--edition", ed] + (
            ["--config-path", str(cfg)] if cfg else []
        )
        jobs.append((args, f.read_bytes()))
    work = Path(sys.argv[1]).parent
    best = None
    for _ in range(runs):
        t0 = time.perf_counter()
        for args, data in jobs:
            subprocess.run(
                args,
                cwd=work,
                env=env,
                input=data,
                capture_output=True,
                check=False,
                timeout=120,
            )
        d = time.perf_counter() - t0
        best = d if best is None else min(best, d)
    t0 = time.perf_counter()
    for _ in range(50):
        subprocess.run(
            [exe, "--check"],
            cwd=work,
            env=env,
            input=b"",
            capture_output=True,
            check=False,
        )
    start = (time.perf_counter() - t0) / 50
    mb = sum(len(d) for _, d in jobs) / 1e6
    print(
        f"files: {len(jobs)}, {mb:.1f} MB; rustfmt --check, one thread, best of {runs}: {best:.1f} s ({mb / best:.2f} MB/s)"
    )
    print(
        f"process start on empty input: {start * 1000:.1f} ms (x {len(jobs)} files = {start * len(jobs):.1f} s of the total)"
    )


main()
