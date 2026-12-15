#!/usr/bin/env python3
"""Writes the SBOM of a PDFjet package: a CycloneDX 1.6 JSON file that names
what the package ships, with the license and version of each part.

PDFjet has no dependencies, so the SBOM is short: the library itself, with
the SHA-256 of its binary; the code and data of others built into it, as
THIRD-PARTIES.TXT names them; the fonts the package carries, each family's
version read from its files; and, for .NET, the System.Memory DLLs beside
net48/PDFjet.dll and the PDFjet.HarfBuzz add-on with the HarfBuzzSharp
package it asks NuGet for. PDFjet Pro adds itself, the PDFjet library it is
built with, and the hyphenation patterns.

Keep the parts below in step with THIRD-PARTIES.TXT and with pdfjet-pro's
NOTICE: a part added there is added here.

The output is the same for the same input (no clock, no random number), so
that two builds of a release give the same SBOM, as they give the same zip.

Usage, as the package scripts call it:
  util/make-sbom.py --platform java --edition core --version 9.2.9 \\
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
WEBSITE = "https://pdfjet.com"
REPOSITORY = "https://github.com/edragoev1/pdfjet"


def spdx(license_id):
    return [{"license": {"id": license_id}}]


def named(name, url=None):
    license = {"name": name}
    if url:
        license["url"] = url
    return [{"license": license}]


# The code and data of others built into the library, in the four ports
# (THIRD-PARTIES.TXT). None is a package the library loads: each is part of
# PDFjet's own source.
BUILT_IN = [
    {
        "type": "library",
        "bom-ref": "built-in:qrcode",
        "name": "QRCode for Java",
        "author": "Kazuhiko Arase",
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
        "type": "data",
        "bom-ref": "built-in:afm",
        "name": "Adobe Core 14 AFM font metrics",
        "author": "Adobe Systems",
        "description": "Font metrics machine-extracted from the 14 PostScript AFM files.",
        "licenses": spdx("APAFML"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:icc-srgb",
        "name": "sRGB IEC61966-2-1 black scaled",
        "author": "International Color Consortium",
        "description": "The ICC color profile embedded, unchanged, in every PDF/A document PDFjet writes.",
        "licenses": named("ICC profile license: use, copy and distribute unchanged", "https://www.color.org"),
    },
    {
        "type": "data",
        "bom-ref": "built-in:unicode-3.2",
        "name": "Unicode Character Database",
        "version": "3.2.0",
        "author": "Unicode, Inc.",
        "description": "The SASLprep tables of the passwords of encryption are made from it and RFC 3454.",
        "licenses": spdx("Unicode-3.0"),
    },
]

# The hyphenation patterns of PDFjet Pro, unchanged from the hyph-utf8 project
# (pdfjet-pro's NOTICE and src/hyphenation/patterns/LICENSES.txt).
HYPHENATION = [
    ("en-us", "American English", "Gerard D.C. Kuiken", "FSFAP"),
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
    for the ICU dictionaries, which are beside the fonts of the world."""
    components = []
    for entry in sorted(os.listdir(directory)):
        folder = os.path.join(directory, entry)
        if not os.path.isdir(folder):
            continue
        files = sorted(f for f in os.listdir(folder) if f.endswith((".otf", ".ttf")))
        if not files:
            if any(f.endswith("dict.txt") for f in os.listdir(folder)):
                components.append({
                    "type": "data",
                    "bom-ref": f"data:{entry}",
                    "name": "ICU dictionaries of Thai, Lao, Khmer and Burmese",
                    "author": "Unicode, Inc.",
                    "description": "The word lists by which lines of these scripts break between words.",
                    "licenses": spdx("Unicode-3.0"),
                })
            continue
        regular = [f for f in files if re.search(r"-Regular\.(otf|ttf)$", f)]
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


def net48_components(folder, assets):
    """The NuGet packages whose DLLs are beside net48/PDFjet.dll, with the
    versions NuGet restored (project.assets.json of the build)."""
    with open(assets, encoding="utf-8") as f:
        targets = json.load(f)["targets"]
    restored = {}
    for target in targets.values():
        for key in target:
            name, version = key.split("/")
            restored[name] = version
    components = []
    for dll in sorted(os.listdir(folder)):
        if not dll.endswith(".dll") or dll == "PDFjet.dll":
            continue
        name = dll[:-4]
        if name not in restored:
            raise ValueError(f"net48/{dll} is not a package of {assets}")
        version = restored[name]
        components.append({
            "type": "library",
            "bom-ref": f"pkg:nuget/{name}@{version}",
            "supplier": {"name": "Microsoft"},
            "name": name,
            "version": version,
            "purl": f"pkg:nuget/{name}@{version}",
            "description": "Beside net48/PDFjet.dll, the build of PDFjet for .NET Framework 4.8.",
            "licenses": spdx("MIT"),
            "hashes": hashes(os.path.join(folder, dll)),
        })
    return components


def main():
    parser = argparse.ArgumentParser(description="Writes the CycloneDX SBOM of a PDFjet package.")
    parser.add_argument("--platform", choices=["java", "dotnet"], required=True)
    parser.add_argument("--edition", choices=["core", "pro"], required=True)
    parser.add_argument("--version", required=True, help="such as 9.2.9, without the v")
    parser.add_argument("--timestamp", required=True,
                        help="the time of the release commit, such as 2026-12-20T17:00:00Z")
    parser.add_argument("--main", required=True, help="PDFjet.jar or PDFjet.dll")
    parser.add_argument("--fonts", action="append", default=[],
                        help="a folder of font families the package carries; given again for another")
    parser.add_argument("--net48", help="the folder of net48/PDFjet.dll and the DLLs beside it")
    parser.add_argument("--net48-assets", help="the project.assets.json of the net48 build")
    parser.add_argument("--harfbuzz", help="PDFjet.HarfBuzz.dll, the add-on of .NET")
    parser.add_argument("--out", required=True)
    args = parser.parse_args()

    if not re.fullmatch(r"\d+\.\d+\.\d+(-[0-9A-Za-z.-]+)?", args.version):
        sys.exit(f"--version {args.version} is not a version such as 9.2.9")
    if bool(args.net48) != bool(args.net48_assets):
        sys.exit("--net48 and --net48-assets go together")

    version = args.version
    java = args.platform == "java"
    core_purl = f"pkg:maven/com.pdfjet/pdfjet@{version}" if java else f"pkg:nuget/PDFjet@{version}"
    core = {
        "type": "library",
        "bom-ref": core_purl,
        "supplier": SUPPLIER,
        "name": "PDFjet",
        "version": version,
        "purl": core_purl,
        "description": "PDFjet, the library, for " + ("Java" if java else ".NET") + ".",
        "licenses": spdx("MIT"),
        "copyright": "Copyright (c) 2000-2025 Innovatics Inc. Copyright (c) 2025-2026 PDFjet Software.",
        "externalReferences": [
            {"type": "website", "url": WEBSITE},
            {"type": "vcs", "url": REPOSITORY},
        ],
    }

    components = []
    if args.edition == "core":
        root = core
    else:
        pro_ref = f"pkg:maven/com.pdfjet/pdfjet-pro@{version}" if java else f"pdfjet-pro-dotnet@{version}"
        root = {
            "type": "library",
            "bom-ref": pro_ref,
            "supplier": SUPPLIER,
            "name": "PDFjet Pro for " + ("Java" if java else ".NET"),
            "version": version,
            "description": "PDFjet with PDFjet Pro, compiled into one "
                           + ("PDFjet.jar." if java else "PDFjet.dll."),
            "licenses": named("PDFjet Pro commercial license (LICENSE of the package)"),
            "copyright": "Copyright (c) 2026 PDFjet Software",
            "externalReferences": [{"type": "website", "url": WEBSITE}],
        }
        if java:
            root["purl"] = pro_ref
        core = dict(core)
        core["description"] = "The PDFjet library, compiled into " + (
            "PDFjet.jar" if java else "PDFjet.dll") + " with PDFjet Pro."
        components.append(core)
        for code, language, authors, license_id in HYPHENATION:
            components.append({
                "type": "data",
                "bom-ref": f"hyph-utf8:{code}",
                "name": f"hyph-utf8 hyphenation patterns, {language}",
                "author": authors,
                "description": "Unchanged, from the hyph-utf8 project; built into PDFjet Pro.",
                "licenses": spdx(license_id),
                "externalReferences": [{"type": "website", "url": "https://github.com/hyphenation/tex-hyphen"}],
            })
    root["hashes"] = hashes(args.main)

    components += [dict(c) for c in BUILT_IN]
    for folder in args.fonts:
        components += font_families(folder)

    dependencies = []
    if args.net48:
        net48_ref = f"pkg:nuget/PDFjet@{version}?tfm=net48"
        net48 = net48_components(args.net48, args.net48_assets)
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
        components += net48
        dependencies.append({"ref": net48_ref, "dependsOn": [c["bom-ref"] for c in net48]})
        dependencies += [{"ref": c["bom-ref"], "dependsOn": []} for c in net48]
    if args.harfbuzz:
        harfbuzz_ref = f"pkg:nuget/PDFjet.HarfBuzz@{version}"
        # The version of HarfBuzzSharp that the add-on's NuGet package asks for
        csproj = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "nuget", "harfbuzz",
                              "PDFjet.HarfBuzz.csproj")
        with open(csproj, encoding="utf-8") as f:
            found = re.findall(r'<PackageReference Include="HarfBuzzSharp" Version="([^"]+)"', f.read())
        if len(found) != 1:
            sys.exit(f"{csproj} does not name one version of HarfBuzzSharp")
        sharp = found[0]
        components.append({
            "type": "library",
            "bom-ref": harfbuzz_ref,
            "supplier": SUPPLIER,
            "name": "PDFjet.HarfBuzz",
            "version": version,
            "purl": harfbuzz_ref,
            "scope": "optional",
            "description": "PDFjet.HarfBuzz.dll, the add-on by which TextBlock and TextLine shape with HarfBuzz.",
            "licenses": spdx("MIT"),
            "hashes": hashes(args.harfbuzz),
        })
        sharp_refs = []
        for name in ("HarfBuzzSharp", "HarfBuzzSharp.NativeAssets.Linux"):
            ref = f"pkg:nuget/{name}@{sharp}"
            sharp_refs.append(ref)
            components.append({
                "type": "library",
                "bom-ref": ref,
                "supplier": {"name": "Microsoft"},
                "name": name,
                "version": sharp,
                "purl": ref,
                "scope": "optional",
                "description": "Not in the package: NuGet fetches it for a program that uses PDFjet.HarfBuzz.",
                "licenses": spdx("MIT"),
            })
        dependencies.append({"ref": harfbuzz_ref, "dependsOn": [core_purl] + sharp_refs})
        dependencies += [{"ref": ref, "dependsOn": []} for ref in sharp_refs]

    # The library itself loads no other package: its dependsOn is empty.
    head = [{"ref": root["bom-ref"], "dependsOn": []}]
    if args.edition == "pro":
        head.append({"ref": core_purl, "dependsOn": []})
    dependencies = head + dependencies

    refs = [root["bom-ref"]] + [c["bom-ref"] for c in components]
    if len(refs) != len(set(refs)):
        sys.exit("Two parts of the SBOM have the same bom-ref")
    for d in dependencies:
        for ref in [d["ref"]] + d["dependsOn"]:
            if ref not in refs:
                sys.exit(f"The dependency {ref} is not a part of the SBOM")

    # The same name for the same package: a UUID made from the name and
    # the hash of the binary, not a random one.
    serial = uuid.uuid5(uuid.NAMESPACE_URL,
                        f"{WEBSITE}/sbom/{args.platform}/{args.edition}/{version}/{root['hashes'][0]['content']}")
    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "serialNumber": f"urn:uuid:{serial}",
        "version": 1,
        "metadata": {
            "timestamp": args.timestamp,
            "tools": {"components": [{"type": "application", "name": "make-sbom.py",
                                      "supplier": {"name": "PDFjet Software"}}]},
            "supplier": SUPPLIER,
            "manufacturer": SUPPLIER,
            "component": root,
        },
        "components": components,
        "dependencies": dependencies,
    }
    with open(args.out, "w", encoding="utf-8", newline="\n") as f:
        json.dump(bom, f, indent=2, ensure_ascii=False)
        f.write("\n")


if __name__ == "__main__":
    main()
