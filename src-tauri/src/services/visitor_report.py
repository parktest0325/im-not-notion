"""B74. A fixed, read-only report executed beside the active innk database."""
from contextlib import closing
from functools import lru_cache
import json
import os
from pathlib import Path
import re
import sqlite3
import sys
import time
from urllib.parse import quote, urlsplit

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


def encode_path(value):
    # The innk path encoder retains /, -, . and _. urllib always leaves ~ unescaped.
    return quote(value, safe="/-_.").replace("~", "%7E")


def post_header(path):
    """B169. Read the bounded header on the host, never the file over SSH."""
    if path.is_symlink() or not path.is_file():
        return None, None
    with path.open("rb") as stream:
        data = stream.read(16384)
        if b"\n---" not in data and len(data) == 16384:
            data += stream.read(256 * 1024 - len(data))
    text = data.decode("utf-8-sig", errors="replace").replace("\r\n", "\n")
    header, end, _ = text[4:].partition("\n---")
    if not text.startswith("---\n") or not end:
        return None, None
    match = re.search(r"""(?mi)^id:[ \t]*["']?([0-9a-f-]{36})["']?[ \t]*(?:#.*)?$""", header)
    return (match[1].lower() if match else None), header


def post_files(folder):
    for parent, folders, files in os.walk(folder, followlinks=False):
        root = Path(parent)
        folders[:] = [name for name in folders if not name.startswith((".", "_"))
                      and not name.lower().endswith(".assets") and not (root / name).is_symlink()
                      and (root / name).resolve() == root / name]
        for name in files:
            if not name.endswith(".md") or name.startswith((".", "_")):
                continue
            path = root / name
            try:
                key, header = post_header(path)
                if key:
                    yield path, key, header
            except OSError:
                continue


def resolve_post(folder, request):
    """B169. Only a click may trigger a moved-post lookup. Never return the header."""
    expected = request.get("id")
    for name in request["paths"]:
        try:
            path = inside(folder, name)
            key, header = post_header(path)
        except (OSError, ValueError):
            continue
        if header is not None and (not expected or key == expected):
            return name
    if expected:
        for path, key, _ in post_files(folder):
            if key == expected:
                return path.relative_to(folder).as_posix()


def post_names(folder, records, routes):
    """Fill legacy post IDs on one page from bounded local headers."""
    pending = {row["post_id"]: row for row in records}
    if not pending or not folder.is_dir():
        return
    for path, key, header in post_files(folder):
        if key not in pending:
            continue
        post = pending.pop(key)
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
        # B187. The main blog's index.md remains a real article when its
        # files move to a dedicated directory. Resolve nested routes first.
        relative = path.relative_to(folder)
        for directory, prefix, paths in routes:
            if directory and not relative.as_posix().startswith(directory + "/"):
                continue
            member = relative.relative_to(directory) if directory else relative
            part = member.parent if member.name == "index.md" and len(member.parts) > 1 else member.with_suffix("")
            slug = part.as_posix() + "/"
            for subpath, target in paths:
                if slug.startswith(subpath + "/"):
                    prefix, slug = target, slug[len(subpath) + 1:]
                    break
            post["path"] = prefix + encode_path(slug)
            break
        if not pending:
            return


def rows(db, sql, params=()):
    return [dict(row) for row in db.execute(sql, params)]


# B160. Bind only values. The field expressions are fixed by the report.
# SQL NULL (e.g. no program on an old record) must survive ordinary exclusions.
def exclude_visits(items, where, params, fields, general):
    grouped = {}
    for item in items:
        field, value = item["field"], item["value"]
        if field == "country" and item.get("city") is not None:
            where.append("NOT (country IS ? AND coalesce(region,'') IS ? AND city IS ?)")
            params.extend((value, item.get("region") or "", item["city"]))
        elif field == "activity" and value in general:
            where.append("NOT (" + general[value] + ")")
        elif field == "scope" and value == "private":
            where.append(fields["scope"] + " IS NOT 1")
        elif field not in fields or field == "scope":
            raise ValueError("unknown visit exclusion")
        else:
            if field == "referrer":
                value = referrer_domain(value)
            grouped.setdefault(field, set()).add(value)
    for field, values in grouped.items():
        marks = ",".join("?" for _ in values)
        where.append("coalesce((" + fields[field] + ") IN (" + marks + "),0)=0")
        params.extend(values)


# B154. One predicate supplies every table, counter and map. Unrecorded
# facts remain unknown on older servers; today's post metadata may differ.
def activity_filters(columns, q, where, params, referrer, domain):
    def column(name, default="NULL"):
        return name if name in columns else default

    old_activity = ("CASE kind WHEN 'page' THEN 'page_view' WHEN 'locked' THEN 'protected_view'"
                    " WHEN 'unlock' THEN 'protected_read' ELSE 'read' END")
    activity = "coalesce(" + column("activity") + "," + old_activity + ")"
    private = column("is_private")
    old_source = ("CASE " + referrer + " WHEN 'legacy' THEN 'legacy' WHEN 'direct' THEN 'unattributed'"
                  " WHEN 'unattributed' THEN 'unattributed' WHEN 'internal' THEN 'internal'"
                  " WHEN 'inn' THEN 'inn' ELSE 'external' END")
    source = "coalesce(" + column("source_kind") + "," + old_source + ")"
    client = "coalesce(" + column("client") + ",'legacy')"
    failed = "coalesce(" + column("activity") + "='password_failed',0)"

    event = q.get("activity") or "any"
    general = {"article": "kind!='page'", "read": "kind IN ('post','unlock')",
               "protected_read": "kind='unlock'", "protected_view": "kind='locked' AND NOT " + failed,
               "page_view": "kind='page'"}
    if event in general:
        where.append(general[event])
    elif event in ("public_read", "private_read", "password_read", "shared_read", "password_failed"):
        where.append(column("activity") + " = ?")
        params.append(event)
    elif event != "any":
        raise ValueError("unknown activity")

    scope = q.get("scope") or "any"
    if scope in ("protected", "unprotected"):
        where.append("kind IN ('locked','unlock')" if scope == "protected" else "kind='post'")
    elif scope in ("private", "public"):
        where.append(private + " = ?")
        params.append(int(scope == "private"))
    elif scope != "any":
        raise ValueError("unknown visibility")

    for field, expr, exclude, value in (("source", source, "not_inn", "inn"),
                                        ("client", client, "no_bots", "bot")):
        choice = q.get(field)
        if choice and choice != "any":
            where.append(expr + (" != ?" if choice == exclude else " = ?"))
            params.append(value if choice == exclude else choice)

    # B157. Unknown programs have no name. The named
    # filter is applied before pagination, counters and geographic aggregation.
    if q.get("client_name"):
        where.append(column("client_name") + " = ?")
        params.append(q["client_name"])

    exclude_visits(q.get("exclude") or [], where, params, {
        "ip": "ip", "path": "path", "country": "country", "referrer": domain,
        "source": source, "client": client, "client_name": column("client_name"),
        "activity": activity, "scope": private,
    }, general)

    prefix = q.get("prefix")
    if prefix:
        # No LIKE wildcard interpretation. Compare encoded and literal filenames.
        escaped = encode_path(prefix)
        where.append("(instr(path,?)=1 OR instr(path,?)=1)")
        params.extend((prefix, escaped))
    text = (q.get("search") or "").strip()
    if text:
        where.append("(instr(lower(title),lower(?))>0 OR instr(lower(path),lower(?))>0"
                     " OR instr(lower(path),lower(?))>0 OR instr(post_id,?)>0)")
        params.extend((text, text, encode_path(text), text))
    fields = (activity + " AS activity," + private + " AS is_private," + source + " AS source_kind,"
              + client + " AS client," + column("client_name") + " AS client_name,"
              + column("user_agent") + " AS user_agent")
    return fields, failed, source


# B159. An old or new referrer is an origin, never the detailed URL.
# Keep a distinct namespace for single-label hosts such as http://internal.
@lru_cache(maxsize=512)
def referrer_domain(origin):
    if origin and origin.startswith(("https://", "http://")):
        try:
            host = urlsplit(origin).hostname
            if host:
                return "//" + host
        except ValueError:
            pass
    return origin


def read_report(db, q, out, map_country=None):
    now = int(time.time())
    group = q["group"]
    lifetime = group in AGGREGATES
    tables = {r[0] for r in db.execute("SELECT name FROM sqlite_master WHERE type='table'")}
    if not {"region_views", "post_views"}.intersection(tables):
        raise ValueError("no innk counters")
    out["available"] = True
    if not map_country and "region_views" in tables:
        out["all_views"] = db.execute("SELECT coalesce(sum(views),0) FROM region_views").fetchone()[0]
    if not map_country and "post_views" in tables:
        out["all_reads"] = db.execute("SELECT coalesce(sum(views),0) FROM post_views").fetchone()[0]
    if "visit_log" in tables:
        out["has_history"] = db.execute("SELECT 1 FROM visit_log LIMIT 1").fetchone() is not None
    # B75. The destination is inferred by innk itself and never selected from visitor IPs.
    if (not lifetime and not map_country and out["map_auto"] and out["tracking"] and out["details"]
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
        if "source_kind" in columns and "referrer" in columns:
            # Old direct records have no fetch metadata. Group them separately
            # so selecting one source applies precisely the count in its row.
            referrer = ("CASE WHEN source_kind IS NULL AND referrer='direct' THEN 'unattributed'"
                        " ELSE coalesce(referrer,'legacy') END")
        # B159. Only source summaries or explicit domain filters need the host.
        domain = referrer
        address = "referrer_url" if "referrer_url" in columns else "NULL AS referrer_url"
        key = q.get("referrer")
        external = key and key.startswith(("https://", "http://"))
        exclude_domain = any(x["field"] == "referrer" and x["value"].startswith(("https://", "http://"))
                             for x in q.get("exclude") or [])
        if "referrer" in columns and (group == "referrers" or external or exclude_domain):
            db.create_function("referrer_domain", 1, referrer_domain, deterministic=True)
            # Direct and internal rows need no Python callback on any of the map/count scans.
            domain = ("CASE WHEN referrer GLOB 'http*://*' THEN referrer_domain(referrer)"
                      " ELSE " + referrer + " END")
        if key is not None:
            where.append((domain if external else referrer) + " = ?")
            params.append(referrer_domain(key))
        detail, failed, source_kind = activity_filters(columns, q, where, params, referrer, domain)
        # B169. A map-only request never changes the report query or fetches a
        # page of IPs, headers and article titles just to draw a country.
        if map_country:
            where.append("country = ?")
            params.append(map_country)
        source = " FROM visit_log" + (" WHERE " + " AND ".join(where) if where else "")
        totals = ("count(*) AS events,count(DISTINCT ip) AS visitors,"
                  "coalesce(sum(kind != 'unlock' AND NOT " + failed + "),0) AS views,"
                  "coalesce(sum(" + failed + "),0) AS failures,"
                  "coalesce(sum(kind IN ('post','unlock')),0) AS reads")
        if not map_country:
            out.update(db.execute("SELECT " + totals + source, params).fetchone())
            out["countries"] = rows(db, "SELECT country,country_code,count(*) AS views" + source
                                    + " GROUP BY country,country_code ORDER BY views DESC,country", params)
        if map_country or q.get("country"):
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
        if map_country or q.get("country"):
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
        if map_country:
            return
        post_id = "post_id" if "post_id" in columns else "NULL AS post_id"
        # B158. User-Agent is part of the bounded event page only. No hover RPC.
        if group == "events":
            query = ("SELECT id,visited_at,ip,country,region,city,path,title,kind," + post_id + ","
                     + referrer + " AS referrer, " + address + "," + detail + source)
            order = "visited_at DESC,id DESC"
        else:
            # The latest visit supplies the label for a grouping. Use one MAX on the monotone id.
            fields, keys = {
                "addresses": ("ip,country,region,city,path,title,kind," + post_id, "ip"),
                "pages": ("path,title,kind," + post_id, "path"),
                "locations": ("country,region,city", "country,region,city"),
                # The single max(id) below selects the latest matching row's URL.
                "referrers": (referrer + " AS referrer," + source_kind + " AS source_kind," + address,
                              domain + "," + source_kind),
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
    if "resolve_post" in args:
        root = Path(args["root"]).resolve(strict=True)
        return resolve_post(inside(root, args["content"]), args["resolve_post"])
    cfg, q = args["config"], args["query"]
    out = dict(available=False, tracking=cfg["enabled"], details=cfg["details"], geo=cfg["geo"],
               map_auto=cfg["map_auto"], destination=None,
               has_history=False, all_views=0, all_reads=0, views=0, reads=0, visitors=0, events=0, failures=0,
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
        read_report(db, q, out, args.get("map_country"))
    if q["group"] == "posts":
        routes = args.get("routes")
        if routes is None:
            routes = [(s, "/" + s + "/", []) for s in args.get("roots", ())] + [("", "/blog/", [])]
        post_names(inside(root, args["content"]), out["rows"], sorted(routes, key=lambda r: -len(r[0])))
    return out


if __name__ == "__main__":
    try:
        print(json.dumps(report(json.load(sys.stdin)), ensure_ascii=True, allow_nan=False, separators=(",", ":")))
    except (OSError, ValueError, sqlite3.Error, TypeError, KeyError):
        sys.exit("Unable to read the selected innk statistics database.")
