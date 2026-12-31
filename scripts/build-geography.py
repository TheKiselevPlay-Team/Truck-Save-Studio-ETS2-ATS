"""Regenerate the bundled offline GeoNames index (Python 3.10+, no dependencies).

Pass a directory containing cities500.zip, alternateNamesV2.zip and
countryInfo.txt from https://download.geonames.org/export/dump/ .
Only public geographical names and country codes are used.
"""
import gzip
import re
import sys
import unicodedata
import zipfile
from collections import defaultdict
from pathlib import Path


def key(value):
    return re.sub("[^a-z0-9а-я]", "", value.lower().translate(FOLD))


def lines(src, archive, name):
    with zipfile.ZipFile(src / archive) as z, z.open(name) as stream:
        yield from stream


def generate(src):
    countries = {}
    for line in (src / "countryInfo.txt").read_text(encoding="utf8").splitlines():
        if line and not line.startswith("#"):
            cols = line.split("\t")
            countries[cols[16]] = (cols[0], cols[4])
    cities = {}
    for line in lines(src, "cities500.zip", "cities500.txt"):
        fields = line.decode().split("\t")
        cities[fields[0]] = (fields[8], fields[1], fields[2])
    names = {}
    for line in lines(src, "alternateNamesV2.zip", "alternateNamesV2.txt"):
        if b"\tru\t" not in line and b"\ten\t" not in line:
            continue
        _, gid, lang, name, preferred, short, slang, historic, *_ = line.decode().split("\t")
        if gid not in cities and gid not in countries:
            continue
        if lang not in ("ru", "en") or short or slang or historic or len(name) > 100:
            continue
        if lang == "ru" and (not re.search("[А-Яа-я]", name) or re.search("[A-Za-z]", name)):
            continue
        if lang == "en" and not re.search("[a-zA-Z]", name):
            continue
        if preferred == "1" or (gid, lang) not in names:
            names[gid, lang] = name
    out = Path(__file__).resolve().parents[1] / "assets/geography"
    out.mkdir(exist_ok=True)
    regions = []
    labels = {"CD": "Демократическая Республика Конго", "GB": "Великобритания", "TH": "Таиланд"}
    for gid, (cc, original) in countries.items():
        if cc not in ("AN", "CS"):
            regions.append("\t".join([cc, original, labels.get(cc, names.get((gid, "ru"), original))]))
    (out / "countries.tsv").write_text("\n".join(sorted(regions)) + "\n", encoding="utf8", newline="\n")
    index = defaultdict(set)
    for gid, (cc, local, ascii_name) in cities.items():
        english = names.get((gid, "en"), ascii_name)
        russian = names.get((gid, "ru"), "")
        for alias in {key(s) for s in (local, ascii_name, english, russian)}:
            if 3 <= len(alias) <= 90 and cc:
                index[alias].add((cc, english, russian))
    # Keep homonyms. An ambiguous spelling alone must never select a country.
    with (out / "cities.tsv.gz").open("wb") as stream:
        with gzip.GzipFile(filename="", mode="wb", fileobj=stream, mtime=0, compresslevel=6) as z:
            for alias, rows in sorted(index.items()):
                for row in sorted(rows):
                    z.write(("\t".join((alias, *row)) + "\n").encode())


FOLD = {i: unicodedata.normalize("NFKD", chr(i))[0] for i in range(192, 592)}
FOLD.update(str.maketrans("łøđıё", "lodiе"))
if __name__ == "__main__":
    generate(Path(sys.argv[1]))
