"""B150. Rebuild INN's offline Korean labels and shared boundaries.

python tools/visit_korea.py PATH/TO/HangJeongDong_ver20261001.geojson
Python 3.11, NumPy 2.3.5 and Shapely 2.1.2 are only needed for regeneration.
See src/visits/korea/README.md for the pinned source, changes and attribution.
"""
from collections import defaultdict
from hashlib import sha256
import json
from pathlib import Path
import re
import sys

import numpy as np
import shapely as sh
from shapely.geometry import shape

SHA = "843ece3a0b3429742cd4a1b699cc13987a88b5e5401f382e7fdaaa194ea5e605"


def partition(filename):
    raw = filename.read_bytes()
    if sha256(raw).hexdigest() != SHA:
        raise ValueError("Review the source, license, attributes and accuracy before updating the snapshot.")
    features = sorted(json.loads(raw)["features"], key=lambda f: f["properties"]["adm_cd2"])
    rows = [f["properties"] for f in features]
    assert len({p["adm_cd2"] for p in rows}) == len(rows) == 3559
    assert len({p["sgg"] for p in rows}) == 256
    original = []
    for f in features:
        geom = shape(f["geometry"])
        if not geom.is_valid:
            geom = sh.make_valid(geom)
        original.append(sh.union_all([p for p in sh.get_parts(geom) if sh.get_dimensions(p) == 2]))
    # A few source boundaries overlap by tiny slivers. Subdivide the shared
    # linework once and assign each face to at most one source polygon.
    grid = .00001
    geometry = sh.set_precision(original, grid)
    edges = sh.union_all(sh.boundary(geometry), grid_size=grid)
    faces = sh.get_parts(sh.polygonize(sh.get_parts(edges)))
    ids, owners = sh.STRtree(geometry).query(sh.point_on_surface(faces), predicate="within")
    parts = defaultdict(list)
    seen = set()
    for face, owner in sorted(zip(ids, owners)):
        if face not in seen:
            parts[owner].append(faces[face])
            seen.add(face)
    mesh = np.array([sh.union_all(parts[i]) for i in range(len(rows))])
    assert sh.coverage_is_valid(mesh) and sh.is_valid(mesh).all() and not sh.is_empty(mesh).any()
    return rows, mesh


# Relative to 124 E, 39 N. Keep the same grid for labels, polygons and seams.
def xy(lon, lat):
    return round((lon - 124) * 100000), round((39 - lat) * 100000)


def box(g):
    left, bottom, right, top = g.bounds
    return [*xy(left, top), *xy(right, bottom)]


def encode(coords, closed):
    points = [xy(*p) for p in coords]
    if closed:
        points.pop()
    x, y = points[0]
    steps = " ".join(f"{b[0]-a[0]},{b[1]-a[1]}" for a, b in zip(points, points[1:]))
    return f"M{x},{y}l{steps}" + ("Z" if closed else "")


def path(g):
    return "".join(encode(ring.coords, True)
                   for poly in sh.get_parts(sh.normalize(g)) for ring in sh.get_rings(poly))


def anchor(g):
    # A centroid can be outside a concave district or in the sea.
    main = max(sh.get_parts(g), key=lambda part: part.area)
    circle = sh.maximum_inscribed_circle(main, tolerance=.0002)
    return [*xy(*circle.coords[0]), round(circle.length * 100000)]


def build(filename):
    rows, mesh = partition(filename)
    shapes = sh.coverage_simplify(mesh, .0008)
    assert sh.coverage_is_valid(shapes) and sh.is_valid(shapes).all() and not sh.is_empty(shapes).any()
    error = np.abs(1 - sh.area(shapes) / sh.area(mesh))
    print("Area change, median / max", np.median(error), np.max(error))
    assert np.max(error) < .08
    by_code = defaultdict(list)
    for row, shape in zip(rows, shapes):
        by_code[row["sgg"]].append((row, shape))

    regions = defaultdict(list)
    cities = defaultdict(list)
    titles = {}
    areas = {p["sido"]: p["sidonm"] for p in rows}
    neighborhoods = defaultdict(dict)
    for code, members in sorted(by_code.items()):
        row = members[0][0]
        parent, area, name = row["sido"], row["sidonm"], row["sggnm"]
        assert code.startswith(parent)
        units = [g for _, g in members]
        district = sh.coverage_union_all(units)
        # Keep closed polygons for pointer hits, even when a small label is hidden.
        towns = [dict(name=p["adm_nm"].split()[-1], point=anchor(g), box=box(g), d=path(g))
                 for p, g in members]
        assert len({t["name"] for t in towns}) == len(towns)
        neighborhoods[parent][code] = towns
        city = name
        # Preserve e.g. '수원시 팔달구' at district scale and '수원시' at city scale.
        match = re.fullmatch(r"(.+시)(.+구)", name)
        if match:
            city, name = match.groups()
            titles[code] = f"{area} {city} {name}"
        else:
            titles[code] = f"{area} {name}"
            if name.endswith("구") and area.endswith(("특별시", "광역시")):
                city = "광주시" if area == "전남광주통합특별시" else re.sub("(?:특별|광역)시$", "시", area)
        cities[parent, city].append(district)
        regions[parent].append((code, name, district))

    atlas = dict(date="2026-10-01", regions=[], cities=[])
    for (_, name), group in cities.items():
        atlas["cities"].append(dict(name=name, point=anchor(sh.coverage_union_all(group)),
                                    major=len(group) > 1))
    # Separate the small country index, regional geometry and close-up dong polygons.
    # A user looking at Seoul never has to load the southern coastline.
    files = {}
    provinces = {key: sh.coverage_union_all([g for _, _, g in group]) for key, group in regions.items()}
    coast = sh.coverage_union_all(list(provinces.values())).boundary
    for parent, group in regions.items():
        province = provinces[parent]
        area = areas[parent]
        label = re.sub("(?:특별자치도|통합특별시|특별자치시|특별시|광역시)$", "", area)
        atlas["regions"].append(dict(code=parent, name=label, major=True, box=box(province),
                                    point=anchor(province)))
        metro = area.endswith("광역시") or area in {"서울특별시", "세종특별자치시"}
        borders = sh.line_merge(sh.difference(province.boundary, coast))
        seams = "".join(encode(line.coords, False) for line in sh.get_parts(sh.normalize(borders)))
        districts = [dict(code=code, name=name, title=titles[code], metro=metro,
                          box=box(g), point=anchor(g), d=path(g))
                     for code, name, g in group]
        files[f"regions/{parent}.json"] = dict(seams=seams, districts=districts)
        files[f"towns/{parent}.json"] = neighborhoods[parent]
    assert len(files["regions/11.json"]["districts"]) == 25
    assert len(files["towns/11.json"]["11710"]) == 27
    files["index.json"] = atlas
    return files


def generate(filename, folder):
    files = build(filename)
    size = 0
    for name, data in files.items():
        out = folder / name
        out.parent.mkdir(parents=True, exist_ok=True)
        raw = (json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n").encode("utf-8")
        out.write_bytes(raw)
        size += len(raw)
    print(f"B150: {len(files)} local boundary files, {size} bytes")


if __name__ == "__main__":
    generate(Path(sys.argv[1]), Path(__file__).resolve().parents[1] / "src/visits/korea")
