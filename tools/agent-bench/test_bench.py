"""test_bench.py: checks of the harness itself (no subject, no cost). Run: python3 tools/agent-bench/test_bench.py"""

import json
import pathlib
import tempfile

import bench


def test_a_run_that_crashes_before_verification_is_recorded():
    """A full disk during setup dropped runs silently (6 of 32 in one smoke batch)."""

    def full_disk(*a, **k):
        raise OSError(28, "No space left on device")

    real, bench.setup = bench.setup, full_disk
    try:
        with tempfile.TemporaryDirectory() as d:
            out = pathlib.Path(d) / "batch.jsonl"
            ctx = {
                "root": d,
                "sudsy": "sudsy",
                "version": "v2",
                "batch_info": {"batch": "t"},
                "out": out,
                "spent": 0.0,
            }
            bench.run_one(("chi-mount-self", "sudsy", 1, 0), ctx)
            rows = [json.loads(l) for l in out.read_text().splitlines()]
    finally:
        bench.setup = real
    assert len(rows) == 1, rows
    assert rows[0]["success"] is False and "No space left" in rows[0]["run_error"], (
        rows[0]
    )
    assert rows[0]["task"] == "chi-mount-self" and rows[0]["pairs"], rows[0]


if __name__ == "__main__":
    test_a_run_that_crashes_before_verification_is_recorded()
    print("ok")
