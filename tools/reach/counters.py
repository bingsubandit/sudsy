"""Weekly counters: npm and PyPI downloads, GitHub traffic (kept 14 days only), stars."""

import json
import subprocess
import urllib.request

REPO = "bingsubandit/sudsy"
NPM = "@sudsylint/sudsy"
PYPI = "sudsy"


def _get(url):
    try:
        with urllib.request.urlopen(url, timeout=30) as r:
            return json.loads(r.read())
    except Exception:  # noqa: BLE001
        return None


def _gh(path):
    r = subprocess.run(["gh", "api", f"repos/{REPO}/{path}"], capture_output=True, text=True)
    if r.returncode != 0:
        return None
    try:
        return json.loads(r.stdout)
    except ValueError:
        return None


def collect():
    npm = _get(f"https://api.npmjs.org/downloads/point/last-week/{NPM}") or {}
    pypi = (_get(f"https://pypistats.org/api/packages/{PYPI}/recent") or {}).get("data") or {}
    repo = _gh("") or {}
    views, clones = _gh("traffic/views"), _gh("traffic/clones")
    return {
        "npm_week": npm.get("downloads"),
        "pypi_week": pypi.get("last_week"),
        "stars": repo.get("stargazers_count"),
        "views": views and {"count": views.get("count"), "uniques": views.get("uniques"), "days": views.get("views")},
        "clones": clones and {"count": clones.get("count"), "uniques": clones.get("uniques"), "days": clones.get("clones")},
        "referrers": _gh("traffic/popular/referrers"),
        "paths": _gh("traffic/popular/paths"),
    }
