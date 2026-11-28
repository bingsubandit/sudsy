from __future__ import annotations

import humanize


def test_naturalcount() -> None:
    assert humanize.naturalcount(1, "file") == "1 file"
    assert humanize.naturalcount(1234, "file") == "1,234 files"
    assert humanize.naturalcount(0, "task") == "0 tasks"
