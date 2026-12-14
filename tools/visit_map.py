"""B74. Convert Natural Earth 1:110m countries to a small, local equirectangular SVG path table.

Source https://raw.githubusercontent.com/nvkelso/natural-earth-vector/master/geojson/ne_110m_admin_0_countries.geojson
Public domain https://www.naturalearthdata.com/about/terms-of-use/
Run with an existing GeoJSON file. Building and using INN never downloads maps.
"""
from hashlib import sha256
import json
from pathlib import Path
import sys


def svg_ring(ring):
    points = []
    for lon, lat, *_ in ring:
        point = (round((lon + 180) * 10), round((90 - lat) * 10))
        if not points or point != points[-1]:
            points.append(point)
    if len(points) < 4:
        return ""
    return "M" + " ".join(f"{x},{y}" for x, y in points[:-1]) + "Z"


def convert(feature):
    props, geometry = feature["properties"], feature["geometry"]
    code = props["ISO_A2_EH"]
    if code == "-99":
        code = props["ADM0_A3"]
    polygons = geometry["coordinates"]
    if geometry["type"] == "Polygon":
        polygons = [polygons]
    paths = "".join(svg_ring(ring) for polygon in polygons for ring in polygon)
    names = sorted({props[k] for k in ("ADMIN", "NAME", "NAME_LONG", "FORMAL_EN", "NAME_EN")
                    if props[k] and props[k] != "-99"})
    return {"code": code, "name": props.get("NAME_KO") or props["NAME"], "aliases": names, "d": paths}


def main():
    data = Path(sys.argv[1]).read_bytes()
    if sha256(data).hexdigest() != "6866c877d39cba9c357620878839b336d569f8c662d3cfab4cb1dbe2d39c977f":
        raise ValueError("Review the new boundaries and schema before changing the source digest.")
    features = [convert(f) for f in json.loads(data)["features"]]
    assert len({f["code"] for f in features}) == len(features) == 177
    output = Path(__file__).resolve().parents[1] / "src/visits/countries.json"
    output.parent.mkdir(exist_ok=True, parents=True)
    text = ",\n".join(json.dumps(f, separators=(",", ":"), ensure_ascii=False) for f in features)
    output.write_bytes(("[\n" + text + "\n]\n").encode())


if __name__ == "__main__":
    main()
