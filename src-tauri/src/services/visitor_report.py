"""B74. A fixed, read-only report executed beside the active innk database."""
from contextlib import closing
import json
import os
from pathlib import Path
import re
import sqlite3
import sys
import time
from urllib.parse import quote

PAGE_SIZE = 25
MAX_POINTS = 600
AGGREGATES = ("posts", "regions")
COLUMNS = ("ip", "country", "region", "city", "path")


def inside(root, name):
    relative = Path(name)
    if not relative.parts or relative.is_absolute() or relative.drive or ".." in relative.parts:
        raise ValueError("invalid relative path")
    for part in relative.parts:
        root = root / part
        if root.is_symlink() or root.resolve() != root:
            raise ValueError("invalid site path")
    return root


def post_names(folder, records):
    """Fill legacy post IDs on one page from bounded local headers. Never read Markdown over SSH."""
    pending = {row["post_id"]: row for row in records}
    if not pending or not folder.is_dir():
        return
    for parent, folders, files in os.walk(folder, followlinks=False):
        root = Path(parent)
        folders[:] = [name for name in folders if not name.startswith(".")
                      and not name.endswith(".assets") and (root / name).resolve() == root / name]
        for name in files:
            if not name.endswith(".md") or name.startswith("."):
                continue
            path = root / name
            if path.is_symlink() or not path.is_file():
                continue
            try:
                with path.open("rb") as stream:
                    text = stream.read(16384).decode("utf-8-sig", errors="replace").replace("\r\n", "\n")
                if not text.startswith("---\n"):
                    continue
                header, end, _ = text[4:].partition("\n---")
                if not end:
                    continue
                match = re.search(r"""(?mi)^id:\s*["']?([0-9a-f-]{36})["']?\s*(?:#.*)?$""", header)
                if not match or match[1].lower() not in pending:
                    continue
                post = pending.pop(match[1].lower())
                title = re.search(r"(?m)^title:[ \t]*(.+)$", header)
                raw = title[1].strip() if title else path.stem
                if raw.startswith('"') and raw.endswith('"'):
                    try:
                        raw = json.loads(raw)
                    except ValueError:
                        pass
                elif raw.startswith("'") and raw.endswith("'"):
                    raw = raw[1:-1].replace("''", "'")
                post["title"] = raw[:300]
                relative = path.relative_to(folder)
                part = relative.parent if name == "index.md" and len(relative.parts) > 1 else relative.with_suffix("")
                route = part.as_posix()
                post["path"] = "/" + ("" if route.startswith("projects/") else "blog/") + quote(route) + "/"
                if not pending:
                    return
            except OSError:
                continue


def rows(db, sql, params=()):
    return [dict(row) for row in db.execute(sql, params)]


def read_report(db, q, out):
    now = int(time.time())
    group = q["group"]
    lifetime = group in AGGREGATES
    tables = {r[0] for r in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    if not {"region_views", "post_views"}.intersection(tables):
        raise ValueError("no innk counters")
    out["available"] = True
    if "region_views" in tables:
        out["all_views"] = db.execute("SELECT coalesce(sum(views),0) FROM region_views").fetchone()[0]
    if "post_views" in tables:
        out["all_reads"] = db.execute("SELECT coalesce(sum(views),0) FROM post_views").fetchone()[0]
    if "visit_log" in tables:
        out["has_history"] = db.execute("SELECT 1 FROM visit_log LIMIT 1").fetchone() is not None
    # B75. The destination is inferred by innk itself and never selected from visitor IPs.
    if (not lifetime and out["map_auto"] and out["tracking"] and out["details"]
            and out["geo"] and "visit_destination" in tables):
        destination = db.execute(
            "SELECT latitude,longitude,city FROM visit_destination WHERE id=1"
            " AND latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180").fetchone()
        if destination:
            out["destination"] = dict(destination)
    params = []
    if lifetime:
        if "region_views" in tables:
            out["countries"] = rows(db, "SELECT country,sum(views) AS views FROM region_views GROUP BY country")
        if group == "posts" and "post_views" in tables:
            query = "SELECT post_id,views FROM post_views"
            order = "views DESC,post_id"
        elif group == "regions" and "region_views" in tables:
            query = "SELECT country,city,views FROM region_views"
            order = "views DESC,country,city"
        else:
            return
    else:
        if not out["has_history"]:
            return
        where = []
        # B146. A rolling 24-hour range is represented by days=1. Nothing is expired.
        if q["days"]:
            where.append("visited_at >= ?")
            params.append(now - 86400 * q["days"])
        for name in COLUMNS:
            if q.get(name) is not None:
                where.append(("coalesce(region,'')" if name == "region" else name) + " = ?")
                params.append(q[name])
        # B147. Older servers have no column. NULL also marks pre-migration records.
        columns = {row[1] for row in db.execute("PRAGMA table_info(visit_log)")}
        referrer = "coalesce(referrer,'legacy')" if "referrer" in columns else "'legacy'"
        if q.get("referrer") is not None:
            where.append(referrer + " = ?")
            params.append(q["referrer"])
        source = " FROM visit_log" + (" WHERE " + " AND ".join(where) if where else "")
        totals = ("count(*) AS events,count(DISTINCT ip) AS visitors,"
                  "coalesce(sum(kind != 'unlock'),0) AS views,"
                  "coalesce(sum(kind IN ('post','unlock')),0) AS reads")
        out.update(db.execute("SELECT " + totals + source, params).fetchone())
        out["countries"] = rows(db, "SELECT country,country_code,count(*) AS views" + source
                                + " GROUP BY country,country_code ORDER BY views DESC,country", params)
        if q.get("country"):
            # B146. Rank localities from all matching visits, independent of the current table page.
            out["places"] = rows(db, "SELECT country,region,city,count(*) AS views" + source
                                 + " GROUP BY country,region,city ORDER BY views DESC,region,city LIMIT ?",
                                 params + [MAX_POINTS])
        # B146. Collapse countries before LIMIT so even a country with a single recorded
        # visit can appear next to a country with over 600 different locations.
        located = (source + (" AND " if where else " WHERE ")
                   + "latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180")
        counts = ("SELECT country,region,city,latitude,longitude,count(*) AS views" + located
                  + " GROUP BY country,region,city,latitude,longitude")
        if q.get("country"):
            # The map draws each distinct coordinate once. Retain the locality labels for ties.
            point_query = counts
        else:
            # Use an observed point, never a centroid in the ocean. Rank the most active
            # locality deterministically and show the country's entire located activity.
            point_query = (
                "WITH places AS (" + counts + "), ranked AS ("
                "SELECT *,sum(views) OVER (PARTITION BY country) AS country_views,"
                "row_number() OVER (PARTITION BY country ORDER BY views DESC,region,city,latitude,longitude) AS rank "
                "FROM places) "
                "SELECT country,region,city,latitude,longitude,country_views AS views FROM ranked WHERE rank=1")
        points = rows(db, point_query + " ORDER BY views DESC,country,region,city,latitude,longitude LIMIT ?",
                      params + [MAX_POINTS + 1])
        out["truncated_map"] = len(points) > MAX_POINTS
        out["points"] = points[:MAX_POINTS]
        if group == "events":
            query = ("SELECT id,visited_at,ip,country,region,city,path,title,kind,"
                     + referrer + " AS referrer" + source)
            order = "visited_at DESC,id DESC"
        else:
            # The latest visit supplies the label for a grouping. Use one MAX on the monotone id.
            fields, keys = {
                "addresses": ("ip,country,region,city,path,title", "ip"),
                "pages": ("path,title", "path"),
                "locations": ("country,region,city", "country,region,city"),
                "referrers": (referrer + " AS referrer", referrer),
            }[group]
            query = ("SELECT " + fields + ",visited_at,max(id) AS latest," + totals
                     + source + " GROUP BY " + keys)
            order = "events DESC, latest DESC"
    total = (out["events"] if group == "events" else
             db.execute("SELECT count(*) FROM (" + query + ")", params).fetchone()[0])
    out["total"] = total
    out["page"] = min(q["page"], max(0, (total - 1) // PAGE_SIZE))
    out["rows"] = rows(db, query + " ORDER BY " + order + " LIMIT ? OFFSET ?",
                       params + [PAGE_SIZE, out["page"] * PAGE_SIZE])


def report(args):
    cfg, q = args["config"], args["query"]
    out = dict(available=False, tracking=cfg["enabled"], details=cfg["details"], geo=cfg["geo"],
               map_auto=cfg["map_auto"], destination=None,
               has_history=False, all_views=0, all_reads=0, views=0, reads=0, visitors=0, events=0,
               total=0, page=0, page_size=PAGE_SIZE, countries=[], places=[], points=[], rows=[], truncated_map=False)
    if not cfg.get("database"):
        return out
    root = Path(args["root"]).resolve(strict=True)
    database = inside(root, cfg["database"])
    if not database.exists():
        return out
    if not database.is_file():
        raise ValueError("database is not a file")
    # Windows Rust paths can have an extended-length prefix that SQLite's URI parser cannot use.
    name = str(database)
    if os.name == "nt" and name.startswith("\\\\?\\"):
        name = name[4:]
    uri = Path(name).as_uri() + "?mode=ro"
    with closing(sqlite3.connect(uri, uri=True, timeout=3)) as db:
        deadline = time.monotonic() + 18
        db.set_progress_handler(lambda: int(time.monotonic() > deadline), 20000)
        db.row_factory = sqlite3.Row
        db.execute("PRAGMA query_only=ON")
        db.execute("PRAGMA trusted_schema=OFF")
        db.execute("BEGIN")
        read_report(db, q, out)
    if q["group"] == "posts":
        post_names(inside(root, args["content"]), out["rows"])
    return out


if __name__ == "__main__":
    try:
        print(json.dumps(report(json.load(sys.stdin)), ensure_ascii=True, allow_nan=False, separators=(",", ":")))
    except (OSError, ValueError, sqlite3.Error, TypeError, KeyError):
        sys.exit("Unable to read the selected innk statistics database.")
