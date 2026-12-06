#!/usr/bin/env python3
"""Build the meet CLI's bundled city list from GeoNames.

Source: GeoNames (https://www.geonames.org), licensed CC BY 4.0
(https://creativecommons.org/licenses/by/4.0/). Files, from
https://download.geonames.org/export/dump/:

  cities15000.zip     every city with more than 15 000 people, and capitals
  countryInfo.txt     country names
  admin1CodesASCII.txt  first-level region names

Usage (see crates/meet-cli/README.md, "City data"):

  mkdir -p /tmp/geonames && cd /tmp/geonames
  curl -sSfLO https://download.geonames.org/export/dump/cities15000.zip
  curl -sSfLO https://download.geonames.org/export/dump/countryInfo.txt
  curl -sSfLO https://download.geonames.org/export/dump/admin1CodesASCII.txt
  unzip -o cities15000.zip
  python3 -I scripts/cli-data/build_cities.py /tmp/geonames crates/meet-cli/data

Writes, sorted for stable diffs:

  countries.tsv   code, name
  cities.tsv.gz   one city per line, tab-separated:
                  geonameid, name, asciiname (empty when equal to name),
                  country code, region name, region code, lat, lng
                  (4 decimals, like the API's search_cities), population,
                  IANA time zone, aliases (";"-separated, cities of 1 million
                  people or more only: English-looking ASCII alternate names
                  such as "Bombay" for Mumbai)

The gzip header has no timestamp or file name, so the same input gives the
same bytes.
"""

import gzip
import io
import os
import re
import sys

ALIAS_MIN_POPULATION = 1_000_000
ALIAS_RE = re.compile(r"^[A-Z][A-Za-z' .-]{1,29}$")


def read_tsv(path):
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.startswith("#") or not line.strip():
                continue
            yield line.rstrip("\n").split("\t")


def clean(text):
    """No tabs, newlines or ';' inside a field."""
    return re.sub(r"[\t\n;]", " ", text).strip()


def main(src, out):
    countries = {}
    for row in read_tsv(os.path.join(src, "countryInfo.txt")):
        countries[row[0]] = clean(row[4])
    regions = {}
    for row in read_tsv(os.path.join(src, "admin1CodesASCII.txt")):
        regions[row[0]] = clean(row[1])

    rows = []
    for r in read_tsv(os.path.join(src, "cities15000.txt")):
        gid, name, ascii_name, alternates = r[0], clean(r[1]), clean(r[2]), r[3]
        lat, lng, cc, admin1 = float(r[4]), float(r[5]), r[8], r[10]
        population, tz = int(r[14] or 0), r[17]
        if not tz or cc not in countries:
            continue
        aliases = []
        if population >= ALIAS_MIN_POPULATION:
            seen = {name.lower(), ascii_name.lower()}
            for alt in alternates.split(","):
                alt = clean(alt)
                if ALIAS_RE.match(alt) and alt.lower() not in seen:
                    seen.add(alt.lower())
                    aliases.append(alt)
        rows.append(
            [
                gid,
                name,
                "" if ascii_name == name else ascii_name,
                cc,
                regions.get(f"{cc}.{admin1}", ""),
                admin1 if regions.get(f"{cc}.{admin1}") else "",
                f"{lat:.4f}",
                f"{lng:.4f}",
                str(population),
                tz,
                ";".join(aliases),
            ]
        )
    rows.sort(key=lambda row: int(row[0]))

    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "countries.tsv"), "w", encoding="utf-8") as f:
        for code in sorted(countries):
            f.write(f"{code}\t{countries[code]}\n")
    text = "".join("\t".join(row) + "\n" for row in rows).encode("utf-8")
    buf = io.BytesIO()
    with gzip.GzipFile(filename="", mode="wb", fileobj=buf, mtime=0, compresslevel=9) as gz:
        gz.write(text)
    with open(os.path.join(out, "cities.tsv.gz"), "wb") as f:
        f.write(buf.getvalue())
    print(f"{len(rows)} cities, {len(countries)} countries; "
          f"{len(text)} bytes, {len(buf.getvalue())} gzipped")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        sys.exit("usage: build_cities.py <geonames-dir> <out-dir>")
    main(sys.argv[1], sys.argv[2])
