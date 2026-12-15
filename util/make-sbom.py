#!/usr/bin/env python3
"""Writes the SBOM of a PDFjet package: a CycloneDX 1.6 JSON file that names
the parts of the library, with the license and version of each.

What it covers: the library (PDFjet.jar or PDFjet.dll), with the SHA-256 of
its binary; the code and data of others built into it, as THIRD-PARTIES.TXT
names them; the fonts and dictionaries it reads at run time, each family's
version read from its files; and, for .NET, net48/PDFjet.dll with the
System.Memory DLLs beside it and the PDFjet.HarfBuzz add-on with the
HarfBuzzSharp packages NuGet fetches for it, from the project.assets.json of
their builds. PDFjet Pro adds itself and the hyphenation patterns. The
examples, the fonts and data they read, and the API reference pages are not
part of the library, and the SBOM leaves them out: it says so in its
metadata.

Keep the parts below in step with THIRD-PARTIES.TXT and with pdfjet-pro's
NOTICE: a part added there is added here.

The output depends only on its input (no clock, no random number): the same
files give the same SBOM.

Usage, as the package scripts call it:
  make-sbom.py --platform java --edition core --version 9.2.9 \\
      --timestamp 2026-12-20T17:00:00Z --main PDFjet.jar \\
      --fonts resources/fonts --fonts resources/fonts/world --out SBOM.cdx.json
"""

import argparse
import hashlib
import json
import os
import re
import struct
import sys
import uuid

SUPPLIER = {"name": "PDFjet Software", "url": ["https://pdfjet.com"]}
MICROSOFT = {"name": "Microsoft"}
WEBSITE = "https://pdfjet.com"
REPOSITORY = "https://github.com/edragoev1/pdfjet"
SCOPE = ("The library and the files it reads at run time: the fonts and dictionaries of resources/fonts, "
         "and for .NET the DLLs beside PDFjet.dll. Not the examples, the fonts and data they read, "
         "or the API reference pages.")


def spdx(license_id):
    return [{"license": {"id": license_id}}]


def named(name, url=None):
    license = {"name": name}
    if url:
        license["url"] = url
    return [{"license": license}]


def authors(*names):
    return [{"name": name} for name in names]


# The code and data of others built into the library, in the four ports
# (THIRD-PARTIES.TXT). None is a package the library loads: each is part of
# PDFjet's own source.
BUILT_IN = [
    {
        "type": "library",
        "bom-ref": "built-in:qrcode",
        "name": "QRCode for Java",
        "authors": authors("Kazuhiko Arase"),
        "description": "The QR code encoder, modified and carried in each port of PDFjet.",
        "licenses": spdx("MIT"),
        "pedigree": {"notes": "Modified, and translated into C#, Go and Swift."},
        "externalReferences": [{"type": "website", "url": "http://www.d-project.com/"}],
    },
    {
        "type": "library",
        "bom-ref": "built-in:ijg",
        "name": "The Independent JPEG Group's software",
        "description": "The JPEG reader of PDFjet (JPGImage) is based in part on it.",
        "licenses": spdx("IJG"),
        "pedigree": {"notes": "Based in part on; not the IJG library itself."},
    },
    {
        "type": "library",
        "bom-ref": "built-in:icu-dictbe",
        "name": "ICU dictionary break engines",
        "authors": authors("Unicode, Inc. and others"),
        "description": "How lines of Thai, Lao, Khmer and Burmese break between words (DictionaryBreaks).",
        "licenses": spdx("Unicode-3.0"),
        "pedigree": {"notes": "Ported from icu4c/source/common/dictbe.cpp and dictionarydata.cpp "
                              "into Java, C#, Go and Swift."},
        "externalReferences": [{"type": "website", "url": "https://icu.unicode.org"}],
    },
    {
        "type": "data",
        "bom-ref": "built-in:afm",
        "name": "Adobe Core 14 AFM font metrics",
        "authors": authors("Adobe Systems"),
        "description": "Font metrics machine-extracted from the 14 PostScript AFM files.",
        "licenses": spdx("APAFML"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:icc-srgb",
        "name": "sRGB IEC61966-2-1 black scaled",
        "authors": authors("International Color Consortium"),
        "description": "The ICC color profile embedded, unchanged, in every PDF/A document PDFjet writes.",
        "licenses": named("ICC profile license: use, copy and distribute unchanged", "https://www.color.org"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:ucd-3.2.0",
        "name": "Unicode Character Database",
        "version": "3.2.0",
        "authors": authors("Unicode, Inc."),
        "description": "The SASLprep tables of the passwords of encryption, with RFC 3454.",
        "licenses": spdx("Unicode-3.0"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:ucd-15.0.0",
        "name": "Unicode Character Database",
        "version": "15.0.0",
        "authors": authors("Unicode, Inc."),
        "description": "The general categories of the Java port (UnicodeCategories).",
        "licenses": spdx("Unicode-3.0"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:ucd-18.0.0",
        "name": "Unicode Character Database",
        "version": "18.0.0",
        "authors": authors("Unicode, Inc."),
        "description": "The characters of line break class SA (LineBreak.txt).",
        "licenses": spdx("Unicode-3.0"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:ucd-bidi-mirroring",
        "name": "Unicode Character Database, BidiMirroring.txt",
        "authors": authors("Unicode, Inc."),
        "description": "The mirrored characters of right-to-left text (Bidi).",
        "licenses": spdx("Unicode-3.0"),
    },
]

# The ICU dictionaries beside the fonts of the world
# (resources/fonts/world/ICUDictionaries/license.txt, which has each notice).
ICU_DICTIONARIES = {
    "type": "data",
    "name": "ICU word break dictionaries of Thai, Lao, Khmer and Burmese",
    "authors": authors("Unicode, Inc. and others", "Brian Eugene Wilson, Robert Martin Campbell (Lao)",
                       "LeRoy Benjamin Sharon (Burmese)"),
    "description": "The word lists by which lines of these scripts break between words, unchanged from ICU.",
    "licenses": [{"expression": "Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause"}],
}

# The hyphenation patterns of PDFjet Pro, unchanged from the hyph-utf8 project
# (pdfjet-pro's NOTICE and src/hyphenation/patterns/LICENSES.txt). The
# American English notice is the FSF all-permissive one without its
# disclaimer.
HYPHENATION = [
    ("en-us", "American English", "Gerard D.C. Kuiken", "FSFAP-no-warranty-disclaimer"),
    ("en-gb", "British English", "Dominik Wujastyk, Graham Toal", "MIT"),
    ("fr", "French", "Daniel Flipo, Bernard Gaulle, Arthur Reutenauer", "MIT"),
    ("es", "Spanish", "Javier Bezos, CervanTeX", "MIT"),
    ("de-1996", "German, reformed spelling", "Stephan Hennig and others", "MIT"),
]


def sha256(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            h.update(block)
    return h.hexdigest()


def hashes(path):
    return [{"alg": "SHA-256", "content": sha256(path)}]


def font_names(path):
    """The family, version and copyright in the name table of an OpenType
    font, in the Windows names if it has them, else in the Mac ones."""
    with open(path, "rb") as f:
        data = f.read()
    if len(data) < 12:
        raise ValueError(f"{path} is not a font")
    num_tables = struct.unpack(">H", data[4:6])[0]
    name_offset = None
    for i in range(num_tables):
        record = 12 + 16 * i
        tag, _, offset, _ = struct.unpack(">4sIII", data[record:record + 16])
        if tag == b"name":
            name_offset = offset
            break
    if name_offset is None:
        raise ValueError(f"{path} has no name table")
    _, count, string_offset = struct.unpack(">HHH", data[name_offset:name_offset + 6])
    strings = name_offset + string_offset
    windows, mac = {}, {}
    for i in range(count):
        record = name_offset + 6 + 12 * i
        platform, encoding, language, name_id, length, offset = struct.unpack(
            ">HHHHHH", data[record:record + 12])
        raw = data[strings + offset:strings + offset + length]
        if platform == 3 and encoding in (0, 1) and language == 0x409:
            windows[name_id] = raw.decode("utf-16-be")
        elif platform == 1 and encoding == 0 and language == 0:
            mac[name_id] = raw.decode("mac_roman")
    names = {**mac, **windows}
    family = names.get(16) or names.get(1)
    match = re.search(r"(\d+\.\d+)", names.get(5, ""))
    return family, match.group(1) if match else None, names.get(0)


def font_families(directory):
    """One component for each folder of fonts in directory, with the
    version and copyright of its Regular face, or of its first one; and one
    for the ICU dictionaries, which are beside the fonts of the world. Any
    other folder stops the SBOM, as it would be a part left out."""
    components = []
    for entry in sorted(os.listdir(directory)):
        folder = os.path.join(directory, entry)
        if not os.path.isdir(folder) or entry == "world":
            continue
        names = os.listdir(folder)
        files = sorted(f for f in names if f.lower().endswith((".otf", ".ttf")))
        if not files:
            if any(f.endswith("dict.txt") for f in names):
                component = dict(ICU_DICTIONARIES)
                component["bom-ref"] = f"data:{entry}"
                components.append(component)
                continue
            raise ValueError(f"{folder} has neither fonts nor dictionaries: what is it?")
        regular = [f for f in files if re.search(r"-Regular\.(otf|ttf)$", f, re.IGNORECASE)]
        family, version, copyright = font_names(os.path.join(folder, (regular or files)[0]))
        component = {
            "type": "file",
            "bom-ref": f"font:{entry}",
            "name": family or entry,
            "description": f"Font family, {len(files)} file{'s' if len(files) > 1 else ''}, unmodified.",
            "licenses": spdx("OFL-1.1"),
        }
        if version:
            component["version"] = version
        if copyright:
            component["copyright"] = copyright
        components.append(component)
    if not components:
        raise ValueError(f"{directory} has no fonts")
    return components


def nuget_graph(assets, folder=None, scope=None):
    """The NuGet packages of a build, from its project.assets.json: those its
    project asks for (not the build-only ones, such as reference
    assemblies) and those they need in turn, each with the version NuGet
    restored and its own dependencies. A package whose DLL is in folder
    gets the DLL's hash; scope is for packages the zip does not have.
    Returns the components, the dependency entries, and the refs of the
    packages the project asks for."""
    with open(assets, encoding="utf-8") as f:
        data = json.load(f)
    if len(data["targets"]) != 1:
        raise ValueError(f"{assets} has more than one target")
    target = next(iter(data["targets"].values()))
    framework = next(iter(data["project"]["frameworks"].values()))
    asked = framework.get("dependencies") or {}
    restored = {}
    for key, package in target.items():
        name, version = key.split("/")
        if package.get("type") == "package":
            restored[name] = (version, package.get("dependencies") or {})
    direct = [name for name, d in asked.items()
              if not d.get("autoReferenced") and d.get("suppressParent") != "All"]

    def ref(name):
        return f"pkg:nuget/{name}@{restored[name][0]}"

    components, dependencies, seen = [], [], set()
    todo = list(direct)
    while todo:
        name = todo.pop(0)
        if name in seen:
            continue
        seen.add(name)
        if name not in restored:
            raise ValueError(f"{name} is not restored in {assets}")
        version, needs = restored[name]
        component = {
            "type": "library",
            "bom-ref": ref(name),
            "supplier": MICROSOFT,
            "name": name,
            "version": version,
            "purl": ref(name),
            "licenses": spdx("MIT"),
        }
        dll = os.path.join(folder, name + ".dll") if folder else None
        if dll and os.path.isfile(dll):
            component["hashes"] = hashes(dll)
        elif scope:
            component["scope"] = scope
        components.append(component)
        dependencies.append({"ref": ref(name), "dependsOn": [ref(n) for n in sorted(needs)]})
        todo += sorted(needs)
    # Each package restored is one of these, or is reached only from a
    # build-only one (reference assemblies, or .NET Standard's own
    # NETStandard.Library), which no program gets.
    build_only = set()
    todo = [name for name in asked if name not in direct]
    while todo:
        name = todo.pop(0)
        if name in build_only or name not in restored:
            continue
        build_only.add(name)
        todo += sorted(restored[name][1])
    for name in restored:
        if name not in seen and name not in build_only:
            raise ValueError(f"{name} of {assets} is not reached from the project's packages")
    if folder:
        for f in sorted(os.listdir(folder)):
            if f.endswith(".dll") and f != "PDFjet.dll" and f[:-4] not in seen:
                raise ValueError(f"{folder}/{f} is not a package of {assets}")
    return components, dependencies, [ref(n) for n in direct]


def main():
    parser = argparse.ArgumentParser(description="Writes the CycloneDX SBOM of a PDFjet package.")
    parser.add_argument("--platform", choices=["java", "dotnet"], required=True)
    parser.add_argument("--edition", choices=["core", "pro"], required=True)
    parser.add_argument("--version", required=True, help="such as 9.2.9, without the v")
    parser.add_argument("--timestamp", required=True,
                        help="the time of the release commit, such as 2026-12-20T17:00:00Z")
    parser.add_argument("--main", required=True, help="PDFjet.jar or PDFjet.dll")
    parser.add_argument("--purl", help="the purl of the main file, only when it is that file: "
                                       "the Maven jar, not the jar of the zip")
    parser.add_argument("--fonts", action="append", default=[],
                        help="a folder of font families the library reads; given again for another")
    parser.add_argument("--net48", help="the folder of net48/PDFjet.dll and the DLLs beside it")
    parser.add_argument("--net48-assets", help="the project.assets.json of the net48 build")
    parser.add_argument("--harfbuzz", help="PDFjet.HarfBuzz.dll, the add-on of .NET")
    parser.add_argument("--harfbuzz-assets", help="the project.assets.json of the add-on's build")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?", args.version):
        sys.exit(f"--version {args.version} is not a version such as 9.2.9")
    if not re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\dZ", args.timestamp):
        sys.exit(f"--timestamp {args.timestamp} is not a time such as 2026-12-20T17:00:00Z")
    if bool(args.net48) != bool(args.net48_assets) or bool(args.harfbuzz) != bool(args.harfbuzz_assets):
        sys.exit("--net48 and --net48-assets go together, as do --harfbuzz and --harfbuzz-assets")

    version = args.version
    year = args.timestamp[:4]
    java = args.platform == "java"
    language = "Java" if java else ".NET"
    binary = "PDFjet.jar" if java else "PDFjet.dll"
    core_ref = f"pdfjet-{args.platform}@{version}"
    core = {
        "type": "library",
        "bom-ref": core_ref,
        "supplier": SUPPLIER,
        "name": "PDFjet",
        "version": version,
        "description": f"PDFjet, the library, for {language}.",
        "licenses": spdx("MIT"),
        "copyright": f"Copyright (c) 2000-2025 Innovatics Inc. Copyright (c) 2025-{year} PDFjet Software.",
        "externalReferences": [
            {"type": "website", "url": WEBSITE},
            {"type": "vcs", "url": REPOSITORY},
        ],
    }

    components = []
    dependencies = []
    if args.edition == "core":
        root = core
        if args.purl:
            root["purl"] = args.purl
    else:
        if args.purl:
            sys.exit("--purl is for the Core: PDFjet Pro is not published")
        root = {
            "type": "library",
            "bom-ref": f"pdfjet-pro-{args.platform}@{version}",
            "supplier": SUPPLIER,
            "name": f"PDFjet Pro for {language}",
            "version": version,
            "description": f"PDFjet with PDFjet Pro, compiled into one {binary}.",
            "licenses": named("PDFjet Pro commercial license (LICENSE of the package)"),
            "copyright": "Copyright (c) 2026 PDFjet Software" if year == "2026"
                         else f"Copyright (c) 2026-{year} PDFjet Software",
            "externalReferences": [{"type": "website", "url": WEBSITE}],
        }
        core = dict(core)
        core["description"] = f"The PDFjet library, compiled into {binary} with PDFjet Pro."
        components.append(core)
        for code, name, by, license_id in HYPHENATION:
            components.append({
                "type": "data",
                "bom-ref": f"hyph-utf8:{code}",
                "name": f"hyph-utf8 hyphenation patterns, {name}",
                "authors": authors(by),
                "description": "Unchanged, from the hyph-utf8 project; built into PDFjet Pro.",
                "licenses": spdx(license_id),
                "externalReferences": [{"type": "website", "url": "https://github.com/hyphenation/tex-hyphen"}],
            })
    root["hashes"] = hashes(args.main)
    # The library loads no package: what it is built from is in it.
    dependencies.append({"ref": root["bom-ref"], "dependsOn": []})
    if args.edition == "pro":
        dependencies.append({"ref": core_ref, "dependsOn": []})

    components += [dict(c) for c in BUILT_IN]
    for folder in args.fonts:
        components += font_families(folder)

    if args.net48:
        net48_ref = f"pdfjet-dotnet-net48@{version}"
        packages, edges, direct = nuget_graph(args.net48_assets, folder=args.net48)
        components.append({
            "type": "library",
            "bom-ref": net48_ref,
            "supplier": SUPPLIER,
            "name": "PDFjet for .NET Framework 4.8",
            "version": version,
            "description": "net48/PDFjet.dll: the PDFjet library (not PDFjet Pro), built for .NET Framework 4.8.",
            "licenses": spdx("MIT"),
            "hashes": hashes(os.path.join(args.net48, "PDFjet.dll")),
        })
        components += packages
        dependencies.append({"ref": net48_ref, "dependsOn": direct})
        dependencies += edges
    if args.harfbuzz:
        harfbuzz_ref = f"pdfjet-harfbuzz@{version}"
        # The packages NuGet fetches for the add-on are not in the zip.
        packages, edges, direct = nuget_graph(args.harfbuzz_assets, scope="optional")
        components.append({
            "type": "library",
            "bom-ref": harfbuzz_ref,
            "supplier": SUPPLIER,
            "name": "PDFjet.HarfBuzz",
            "version": version,
            "description": "PDFjet.HarfBuzz.dll, the add-on by which TextBlock and TextLine shape with "
                           "HarfBuzz; PDFjet.dll loads it by name, when a program has it.",
            "licenses": spdx("MIT"),
            "hashes": hashes(args.harfbuzz),
        })
        # A package of net48's too, System.Memory, keeps the dependencies
        # of net48's build, as it is that one the zip has; what then is
        # reached from neither is left out.
        dependencies.append({"ref": harfbuzz_ref, "dependsOn": direct})
        known = {d["ref"] for d in dependencies}
        dependencies += [e for e in edges if e["ref"] not in known]
        graph = {d["ref"]: d["dependsOn"] for d in dependencies}
        reached, todo = set(), [harfbuzz_ref]
        while todo:
            ref = todo.pop()
            if ref not in reached:
                reached.add(ref)
                todo += graph.get(ref, [])
        have = {c["bom-ref"] for c in components}
        for package in packages:
            if package["bom-ref"] in have or package["bom-ref"] not in reached:
                continue
            package["description"] = ("Not in the package: NuGet fetches it for a program that uses "
                                      "PDFjet.HarfBuzz.")
            components.append(package)
        have = {c["bom-ref"] for c in components} | {root["bom-ref"]}
        dependencies = [d for d in dependencies if d["ref"] in have]

    refs = [root["bom-ref"]] + [c["bom-ref"] for c in components]
    if len(refs) != len(set(refs)):
        sys.exit("Two parts of the SBOM have the same bom-ref")
    for d in dependencies:
        for ref in [d["ref"]] + d["dependsOn"]:
            if ref not in refs:
                sys.exit(f"The dependency {ref} is not a part of the SBOM")

    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {
            "timestamp": args.timestamp,
            "tools": {"components": [{"type": "application", "name": "make-sbom.py",
                                      "supplier": {"name": "PDFjet Software"}}]},
            "supplier": SUPPLIER,
            "manufacturer": SUPPLIER,
            "component": root,
            "properties": [{"name": "pdfjet:sbom-scope", "value": SCOPE}],
        },
        "components": components,
        "dependencies": dependencies,
    }
    # The serial number is made from all of the SBOM but itself, not drawn at
    # random: the same SBOM has the same one, and one that differs in any
    # part has another.
    content = json.dumps(bom, sort_keys=True, ensure_ascii=False).encode("utf-8")
    serial = uuid.uuid5(uuid.NAMESPACE_URL, f"{WEBSITE}/sbom/{hashlib.sha256(content).hexdigest()}")
    bom = {"bomFormat": bom.pop("bomFormat"), "specVersion": bom.pop("specVersion"),
           "serialNumber": f"urn:uuid:{serial}", **bom}
    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(bom, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main()
