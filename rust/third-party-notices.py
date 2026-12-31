#!/usr/bin/env python3
"""third-party-notices.py: the notices of the Rust crates built into a
program or module, for the package that ships it: each crate with the
license it is used under, of those it offers (MIT of MIT or Apache-2.0),
and that license's text from the crate's own package, its copyright lines
with it; the NOTICE files Apache-2.0 asks to be passed on; for a package
without a license file, the license's standard text. Sections of files
written by hand (fonts, data) come first, each file as it is.

  third-party-notices.py --crate <folder> --target wasm32-unknown-unknown \
      [--features f] [--title "..."] [--section "Title=file" ...] --out FILE

Exits 1, naming them, when a crate's license text cannot be found.
"""
import argparse
import hashlib
import json
import os
import re
import subprocess
import sys

# The license a crate is used under, of those it offers: the first of these
PREFERRED = ["MIT", "Zlib", "BSD-3-Clause", "BSD-2-Clause", "ISC", "Unicode-3.0", "Unicode-DFS-2016", "BSL-1.0",
             "Apache-2.0", "MPL-2.0", "0BSD", "Unlicense", "CC0-1.0"]
# The words of a license file's name that tell its license
FILE_WORDS = {
    "MIT": ["mit"], "Apache-2.0": ["apache"], "Zlib": ["zlib"], "BSD-3-Clause": ["bsd"], "BSD-2-Clause": ["bsd"],
    "ISC": ["isc"], "Unicode-3.0": ["unicode"], "Unicode-DFS-2016": ["unicode"], "BSL-1.0": ["boost", "bsl"],
    "MPL-2.0": ["mpl"], "Unlicense": ["unlicense"], "0BSD": ["0bsd"], "CC0-1.0": ["cc0"],
}
LICENSE_FILE = re.compile(r"^(licen[cs]e|copying|copyright|notice)", re.I)


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return f.read().replace("\r\n", "\n").strip() + "\n"


def chosen(expr):
    """The licenses a crate is taken under, of its SPDX expression: of each
    OR, the choice whose licenses come first in PREFERRED; of each AND, all
    of them. "(MIT OR Apache-2.0) AND Unicode-3.0" is "MIT AND Unicode-3.0".
    The old "MIT/Apache-2.0" is an OR."""
    if not expr:
        return None
    tokens = re.findall(r"\(|\)|[^\s()/]+|/", expr)
    at = 0

    def rank(names):
        return max((PREFERRED.index(n) if n in PREFERRED else len(PREFERRED)) for n in names)

    def primary():
        nonlocal at
        if tokens[at] == "(":
            at += 1
            names = either()
            at += 1  # ")"
            return names
        name = tokens[at]
        at += 1
        if at < len(tokens) and tokens[at] == "WITH":
            name += " WITH " + tokens[at + 1]
            at += 2
        return [name]

    def both():
        nonlocal at
        names = primary()
        while at < len(tokens) and tokens[at] == "AND":
            at += 1
            names += [n for n in primary() if n not in names]
        return names

    def either():
        nonlocal at
        options = [both()]
        while at < len(tokens) and tokens[at] in ("OR", "/"):
            at += 1
            options.append(both())
        return min(options, key=rank)

    return " AND ".join(either())


def license_files(folder, license):
    found = []
    for root, dirs, files in os.walk(folder):
        dirs[:] = [d for d in dirs if d.lower() in ("licenses", "license")]
        for f in files:
            if LICENSE_FILE.match(f) or root != folder:
                found.append(os.path.join(root, f))
    words = [w for part in license.split(" AND ") for w in FILE_WORDS.get(part.strip("() "), [])]
    named = [p for p in found if any(w in os.path.basename(p).lower() for w in words)]
    # NOTICE files, which Apache's license asks to be passed on, always
    notices = [p for p in found if os.path.basename(p).lower().startswith("notice")]
    if named:
        return sorted(set(named + (notices if "Apache" in license else [])))
    # Files with no license in their name (a plain LICENSE): all of them
    plain = [p for p in found if not any(w in os.path.basename(p).lower()
                                         for ws in FILE_WORDS.values() for w in ws)]
    return sorted(plain)


def crates(folder, target, features):
    # The crates as the build resolves them (cargo tree, as cargo metadata
    # counts optional features the build does not use), built into it: not
    # build scripts', the tests' or procedural macros'
    command = ["cargo", "tree", "--offline", "--target", target, "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}"]
    if features:
        command += ["--features", features]
    tree = subprocess.check_output(command, cwd=folder, text=True)
    built = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2 and "(/" not in line:
            built.add((parts[0], parts[1].lstrip("v")))
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--offline", "--format-version", "1", "--filter-platform", target], cwd=folder))
    found = [p for p in meta["packages"] if (p["name"], p["version"]) in built and p["source"] is not None]
    return sorted(found, key=lambda p: (p["name"], p["version"]))


MIT = """MIT License

Copyright (c) {authors}

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
"""


BSL = """Boost Software License - Version 1.0 - August 17th, 2003

Permission is hereby granted, free of charge, to any person or organization
obtaining a copy of the software and accompanying documentation covered by
this license (the "Software") to use, reproduce, display, distribute,
execute, and transmit the Software, and to prepare derivative works of the
Software, and to permit third-parties to whom the Software is furnished to
do so, all subject to the following:

The copyright notices in the Software and this entire statement, including
the above license grant, this restriction and the following disclaimer,
must be included in all copies of the Software, in whole or in part, and
all derivative works of the Software, unless such copies or derivative
works are solely in the form of machine-executable object code generated by
a source language processor.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE, TITLE AND NON-INFRINGEMENT. IN NO EVENT
SHALL THE COPYRIGHT HOLDERS OR ANYONE DISTRIBUTING THE SOFTWARE BE LIABLE
FOR ANY DAMAGES OR OTHER LIABILITY, WHETHER IN CONTRACT, TORT OR OTHERWISE,
ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""


# For a crate whose package has no license file: the standard text of a
# license that needs no copyright line (Apache 2.0, Boost), taken from a
# crate that ships it; else MIT's, with the authors its package names
def standard(p, shipped):
    offered = [t.strip("() ") for t in re.split(r"\s+OR\s+|/", p.get("license") or "")]
    for license in ("Apache-2.0", "BSL-1.0"):
        if license in offered and license in shipped:
            return license, shipped[license]
    if "BSL-1.0" in offered:
        return "BSL-1.0", BSL
    if "MIT" in offered:
        return "MIT", MIT.format(authors=", ".join(a.split(" <")[0] for a in p["authors"]) or p["name"] + " authors")
    return None, None


def main():
    a = argparse.ArgumentParser()
    a.add_argument("--crate", required=True)
    a.add_argument("--target", required=True)
    a.add_argument("--features", default="")
    a.add_argument("--title", default="Third-party notices")
    a.add_argument("--section", action="append", default=[])
    a.add_argument("--out", required=True)
    args = a.parse_args()
    out = [args.title]

    def section(title, text):
        out.append("\n\n" + "=" * 78 + "\n" + title + "\n" + "=" * 78 + "\n\n" + text.rstrip("\n"))

    for s in args.section:
        title, path = s.split("=", 1)
        section(title, read(path))
    texts = {}  # text's hash: (text, [crates])
    rows = []
    missing = []
    packages = crates(args.crate, args.target, args.features)
    # A license's standard text, from a crate that ships it alone in a file
    shipped = {}
    for p in packages:
        folder = os.path.dirname(p["manifest_path"])
        for license, words in (("Apache-2.0", ["apache"]), ("BSL-1.0", ["bsl", "boost"])):
            for f in license_files(folder, license):
                if license not in shipped and any(w in os.path.basename(f).lower() for w in words):
                    shipped[license] = read(f)
    for p in packages:
        name = f"{p['name']} {p['version']}"
        license = chosen(p.get("license")) or "see its license file"
        files = license_files(os.path.dirname(p["manifest_path"]), license)
        if p.get("license_file"):
            files.append(os.path.join(os.path.dirname(p["manifest_path"]), p["license_file"]))
        files = sorted(set(files))
        standard_text = None
        if not files:
            license, standard_text = standard(p, shipped)
            if standard_text is None:
                missing.append(name)
                license = "see its package"
        note = " (no license file in its package: the license's standard text)" if standard_text else ""
        rows.append(f"- {name}: {license}{note}" + (f" ({p['repository']})" if p.get("repository") else ""))
        for t in [read(f) for f in files] + ([standard_text] if standard_text else []):
            h = hashlib.sha256(t.encode()).hexdigest()
            texts.setdefault(h, (t, []))[1].append(name)
    section(f"Rust crates built in ({len(rows)})",
            "Each under the license named, chosen of those it offers; the texts follow.\n\n" + "\n".join(rows))
    for t, names in sorted(texts.values(), key=lambda v: v[1][0]):
        section("License text of: " + ", ".join(names), t)
    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(out) + "\n")
    print(f"{args.out}: {len(rows)} crates, {len(texts)} license texts, {os.path.getsize(args.out):,} bytes")
    if missing:
        print("No license file in their packages: " + ", ".join(missing), file=sys.stderr)
        sys.exit(1)


main()
