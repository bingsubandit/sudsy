"""Google Search Console part of the reach run: read-only API access with a service-account key.
The key, the service-account address and tokens are never printed, copied or written; errors name
only the step and the HTTP status. The pure parts (dates, row folding, comparison) are tested."""

import base64
import datetime as dt
import json
import os
import pathlib
import subprocess
import tempfile
import urllib.error
import urllib.parse
import urllib.request

KEY_ENV = "REACH_SEARCH_CONSOLE_KEY"
KEY_DEFAULT = "/persist/secrets/search-console.json"
SCOPE = "https://www.googleapis.com/auth/webmasters.readonly"
TOKEN_URL = "https://oauth2.googleapis.com/token"
API = "https://www.googleapis.com/webmasters/v3"
SITE_HINT = "https://bingsubandit.github.io/sudsy/"
LAG_DAYS = 3  # data lags 2-3 days: the last complete day is today - 3


class GscError(Exception):
    """A failed step; the message never holds a body, key or address."""


def key_path():
    return pathlib.Path(os.environ.get(KEY_ENV) or KEY_DEFAULT)


def b64url(data):
    if isinstance(data, str):
        data = data.encode()
    return base64.urlsafe_b64encode(data).rstrip(b"=").decode()


def jwt_signing_input(client_email, now, scope=SCOPE):
    header = {"alg": "RS256", "typ": "JWT"}
    claims = {"iss": client_email, "scope": scope, "aud": TOKEN_URL, "iat": int(now), "exp": int(now) + 3000}
    return b64url(json.dumps(header, separators=(",", ":"))) + "." + b64url(json.dumps(claims, separators=(",", ":")))


def sign(signing_input, private_key_pem):
    """RS256 signature through `openssl`; the key goes through a mode-600 temporary file that is removed."""
    fd, name = tempfile.mkstemp(prefix="rk.", dir="/scratch/tmp" if os.path.isdir("/scratch/tmp") else None)
    try:
        with os.fdopen(fd, "w") as f:
            f.write(private_key_pem)
        r = subprocess.run(["openssl", "dgst", "-sha256", "-sign", name], input=signing_input.encode(), capture_output=True)
        if r.returncode != 0:
            raise GscError("signing failed")
        return b64url(r.stdout)
    finally:
        os.unlink(name)


def _http(url, data=None, headers=None, method=None):
    req = urllib.request.Request(url, data=data, headers=headers or {}, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as r:
            return json.loads(r.read())
    except urllib.error.HTTPError as e:
        raise GscError(f"HTTP {e.code} from {urllib.parse.urlsplit(url).netloc}") from None
    except Exception as e:  # noqa: BLE001 - never echo the message
        raise GscError(f"{type(e).__name__} from {urllib.parse.urlsplit(url).netloc}") from None


def access_token(key, now):
    si = jwt_signing_input(key["client_email"], now)
    assertion = si + "." + sign(si, key["private_key"])
    body = urllib.parse.urlencode({"grant_type": "urn:ietf:params:oauth:grant-type:jwt-bearer", "assertion": assertion}).encode()
    return _http(TOKEN_URL, body, {"Content-Type": "application/x-www-form-urlencoded"})["access_token"]


def ranges(today):
    """(28-day range, 7-day range, the 7 days before it), each (start, end) as ISO dates, ending on the last complete day."""
    end = today - dt.timedelta(days=LAG_DAYS)
    iso = lambda d: d.isoformat()  # noqa: E731
    return (
        (iso(end - dt.timedelta(days=27)), iso(end)),
        (iso(end - dt.timedelta(days=6)), iso(end)),
        (iso(end - dt.timedelta(days=13)), iso(end - dt.timedelta(days=7))),
    )


def fold(rows, dims):
    """API rows -> [{<dim>: key, impressions, clicks, ctr, position}]."""
    out = []
    for r in rows or []:
        d = dict(zip(dims, r.get("keys", [])))
        d.update(impressions=r.get("impressions", 0), clicks=r.get("clicks", 0), position=round(r.get("position", 0), 1))
        out.append(d)
    return out


def analyse(cur, prev, pages):
    """What the report shows from two periods: totals against the earlier one, queries with
    impressions but a position worse than 10, queries not in the earlier period, site pages without impressions.
    cur/prev: {"totals": {...}, "queries": [...]}; pages: the known site page URLs."""
    ct, pt = cur.get("totals") or {}, prev.get("totals") or {}
    totals = {k: (ct.get(k, 0), pt.get(k, 0)) for k in ("impressions", "clicks")}
    worse = [q for q in cur.get("queries", []) if q["impressions"] > 0 and q["position"] > 10]
    old = {q["query"] for q in prev.get("queries", [])}
    new = [q for q in cur.get("queries", []) if q["query"] not in old]
    seen = {p["page"] for p in cur.get("pages", []) if p["impressions"] > 0}
    return {"totals": totals, "worse_than_10": worse, "new_queries": new, "pages_without_impressions": sorted(set(pages) - seen)}


def collect(today=None, out_dir=None, pages=()):
    """The Search Console data, or {"status": "no access"} (no key) or {"status": "error", ...}. Never raises."""
    kp = key_path()
    if not kp.exists():
        return {"status": "no access"}
    today = today or dt.date.today()
    try:
        key = json.loads(kp.read_text())
        token = access_token(key, dt.datetime.now(dt.timezone.utc).timestamp())
        del key
    except (GscError, ValueError, KeyError, OSError) as e:
        return {"status": "error", "error": str(e) if isinstance(e, GscError) else type(e).__name__}
    auth = {"Authorization": f"Bearer {token}", "Content-Type": "application/json"}
    notes = []

    def call(url, body=None):
        try:
            return _http(url, json.dumps(body).encode() if body is not None else None, auth, "POST" if body is not None else "GET")
        except GscError as e:
            notes.append(f"{urllib.parse.urlsplit(url).path.split('/')[-1]}: {e}")
            return None

    sites = call(f"{API}/sites")
    if sites is None:
        return {"status": "error", "error": "; ".join(notes)}
    urls = [s["siteUrl"] for s in sites.get("siteEntry", [])]
    site = SITE_HINT if SITE_HINT in urls else (urls[0] if urls else None)
    if site is None:
        return {"status": "no access", "error": "no property is shared with the account"}
    enc = urllib.parse.quote(site, safe="")
    q = f"{API}/sites/{enc}/searchAnalytics/query"
    res = {"status": "ok", "site": site, "periods": {}}
    for name, (start, end) in zip(("last28", "last7", "prev7"), ranges(today)):
        def rows(dims, limit=250):
            r = call(q, {"startDate": start, "endDate": end, "dimensions": dims, "rowLimit": limit})
            return fold((r or {}).get("rows"), dims)
        tot = call(q, {"startDate": start, "endDate": end})
        t = ((tot or {}).get("rows") or [{}])[0]
        res["periods"][name] = {
            "range": [start, end],
            "totals": {"impressions": t.get("impressions", 0), "clicks": t.get("clicks", 0), "position": round(t.get("position", 0), 1)},
            "queries": rows(["query"]),
            "pages": rows(["page"]),
            "query_pages": rows(["query", "page"]),
        }
    sm = call(f"{API}/sites/{enc}/sitemaps")
    res["sitemaps"] = [
        {k: s.get(k) for k in ("path", "lastSubmitted", "lastDownloaded", "isPending", "errors", "warnings")}
        for s in (sm or {}).get("sitemap", [])
    ]
    res["notes"] = notes  # refused or failed calls
    res["totals_note"] = "Google leaves rare queries out of the query rows; the totals are complete."
    res["analysis"] = analyse(res["periods"]["last7"], res["periods"]["prev7"], pages)
    return res
