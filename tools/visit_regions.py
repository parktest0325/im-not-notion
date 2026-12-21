"""B146. Build offline country outlines and regional boundaries for INN from Natural Earth.

Input GeoJSON files from https://github.com/nvkelso/natural-earth-vector/tree/v5.1.2/geojson
Public domain, https://www.naturalearthdata.com/about/terms-of-use/
Run python tools/visit_regions.py PATH_TO_GEOJSON. No GIS packages or runtime downloads.
"""
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import sys

DEST = Path(__file__).resolve().parents[1] / "src/visits"
SOURCES = {
    "admin_0_countries": "239eec57ac17f100a11e2536cffc56752c318b50ae765b0918ff7aab4ce8f255",
    "admin_1_states_provinces_lines": "1a1f30ccaaf4cc9c4bde34266f0b8cbb955d3a4cf254b756912255f2ec7c75b6",
}


def features(folder, dataset):
    raw = (folder / f"ne_10m_{dataset}.geojson").read_bytes()
    if sha256(raw).hexdigest() != SOURCES[dataset]:
        raise ValueError("Check the source version, schema and boundaries before updating the digest.")
    return json.loads(raw)["features"]


def bounds(points):
    x, y = zip(*points)
    return min(x), min(y), max(x), max(y)


def area(box):
    return (box[2] - box[0]) * (box[3] - box[1])


def simplify(points, tolerance):
    """Ramer-Douglas-Peucker in projected 0.01 degree units. Preserve endpoints."""
    keep = {0, len(points) - 1}
    segments = [(0, len(points) - 1)]
    while segments:
        a, b = segments.pop()
        if b <= a + 1:
            continue
        x0, y0 = points[a]
        vx, vy = points[b][0] - x0, points[b][1] - y0
        norm = vx * vx + vy * vy or 1
        peak, split = tolerance ** 2, None
        for i in range(a + 1, b):
            dx, dy = points[i][0] - x0, points[i][1] - y0
            t = max(0, min(1, (vx * dx + vy * dy) / norm))
            d = (dx - vx * t) ** 2 + (dy - vy * t) ** 2
            if d > peak:
                peak, split = d, i
        if split is not None:
            keep.add(split)
            segments.extend([(a, split), (split, b)])
    return [points[i] for i in sorted(keep)]


def path(points, tolerance, closed=False):
    # Encode short deltas so even detailed coastlines stay compact in the client.
    pts = simplify(points, tolerance)
    if closed:
        pts = pts[:-1]
    if len(pts) < (3 if closed else 2):
        return ""
    x, y = pts[0]
    deltas = " ".join(f"{b[0]-a[0]},{b[1]-a[1]}" for a, b in zip(pts, pts[1:]))
    return f"M{x},{y}l{deltas}" + ("Z" if closed else "")


def project(points):
    return [(round((180 + lon) * 100), round((90 - lat) * 100)) for lon, lat, *_ in points]


def save(file, obj):
    with file.open("w", encoding="utf8", newline="\n") as output:
        json.dump(obj, output, ensure_ascii=False, separators=(",", ":"), sort_keys=True)
        output.write("\n")


def main(folder):
    lines = defaultdict(list)
    for feature in features(folder, "admin_1_states_provinces_lines"):
        g = feature["geometry"]
        if not g:
            continue
        paths = g["coordinates"]
        if g["type"] == "LineString":
            paths = [paths]
        lines[feature["properties"]["ADM0_A3"]].extend(project(p) for p in paths)
    catalog, parts = {}, defaultdict(dict)
    for feature in features(folder, "admin_0_countries"):
        props, g = feature["properties"], feature["geometry"]
        code = props["ISO_A2_EH"]
        if code == "-99":
            code = props["ADM0_A3"]
        polygons = g["coordinates"] if g["type"] == "MultiPolygon" else [g["coordinates"]]
        rings = [project(r) for polygon in polygons for r in polygon if len(r) >= 4]
        boxes = [bounds(r) for r in rings]
        main_box = max(boxes, key=area)
        if code in catalog and area(main_box) <= catalog[code]["size"]:
            continue
        # Exclude far-away territories from the initial zoom. Actual visits extend this box.
        x0, y0, x1, y1 = main_box
        dx, dy = max(x1-x0, 200), max(y1-y0, 200)
        nearby = [(x, y) for l, t, r, b in boxes for x, y in [(l, t), (r, b)]
                  if x0-dx*.6 <= x <= x1+dx*.6 and y0-dy*.6 <= y <= y1+dy*.6]
        box = bounds(nearby)
        aliases = sorted({props[key] for key in ("ADMIN", "NAME", "NAME_EN", "NAME_LONG")
                          if props[key] and props[key] != "-99"})
        catalog[code] = dict(name=props["NAME_KO"] or props["NAME"], aliases=aliases,
                             bounds=[n / 10 for n in box], size=area(main_box))
        tolerance = max(.4, min(5, max(x1-x0, y1-y0) / 550))
        outline = "".join(path(r, tolerance, True) for r in rings)
        divisions = "".join(path(p, tolerance) for p in lines[props["ADM0_A3"]])
        parts[code[0]][code] = dict(outline=outline, divisions=divisions)
    for meta in catalog.values():
        del meta["size"]
    assert len(catalog) >= 240 and parts["K"]["KR"]["divisions"]
    (DEST / "atlas").mkdir(exist_ok=True)
    for key, data in parts.items():
        save(DEST / "atlas" / f"{key}.json", data)
    save(DEST / "countryInfo.json", catalog)
    print(f"B146: {len(catalog)} local country maps in {len(parts)} lazy chunks")


if __name__ == "__main__":
    main(Path(sys.argv[1]))
