#!/usr/bin/env python3
# Regenerates ../fonts/*.woff2 from the variable TTFs next to this file, one per row of faces.tsv.
# Run: nix shell --impure --expr 'with import (builtins.getFlake "nixpkgs") {}; python3.withPackages (p: [ p.fonttools p.brotli ])' -c python3 build.py
import pathlib, re
from fontTools import subset
from fontTools.ttLib import TTFont

here = pathlib.Path(__file__).parent
out = here.parent / "fonts"
out.mkdir(exist_ok=True)
for line in (here / "faces.tsv").read_text().splitlines():
    stem, _family, _style, _weight, name, ranges = line.split("\t")
    unicodes = []
    for part in re.findall(r"U\+([0-9A-Fa-f]+)(?:-([0-9A-Fa-f]+))?", ranges):
        lo = int(part[0], 16)
        unicodes.extend(range(lo, int(part[1] or part[0], 16) + 1))
    opts = subset.Options()
    opts.flavor = "woff2"
    opts.hinting = False
    opts.notdef_outline = True
    opts.name_IDs = ["*"]
    font = TTFont(here / f"{stem}.ttf")
    sub = subset.Subsetter(opts)
    sub.populate(unicodes=unicodes)
    sub.subset(font)
    font.flavor = "woff2"
    font.save(out / f"{stem}-{name}.woff2")
    print(stem, name, (out / f"{stem}-{name}.woff2").stat().st_size)
