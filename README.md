<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="https://raw.githubusercontent.com/edragoev1/pdfjet/main/resources/images/readme/pdfjet-logo-dark.svg">
    <img src="resources/images/readme/pdfjet-logo.svg" alt="PDFjet" width="320">
  </picture>
</p>

<h3 align="center">Standards-compliant PDFs, at jet speed.</h3>

<p align="center">In the language you already use: Java, C#, Go or Swift.<br>
<b>PDF/UA and PDF/A in the same document</b>: readable by screen readers, and made to last.</p>

<p align="center">
  <a href="https://github.com/edragoev1/pdfjet/actions/workflows/build.yml"><img src="https://github.com/edragoev1/pdfjet/actions/workflows/build.yml/badge.svg" alt="Build"></a>
  <a href="https://github.com/edragoev1/pdfjet/actions/workflows/docs.yml"><img src="https://github.com/edragoev1/pdfjet/actions/workflows/docs.yml/badge.svg" alt="Documentation"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue.svg" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/Java-8%2B-b07219.svg" alt="Java 8+">
  <img src="https://img.shields.io/badge/.NET-8-512bd4.svg" alt=".NET 8">
  <img src="https://img.shields.io/badge/Go-1.26%2B-00add8.svg" alt="Go 1.26+">
  <img src="https://img.shields.io/badge/Swift-6.1%2B-f05138.svg" alt="Swift 6.1+">
</p>

<p align="center">
  <a href="https://edragoev1.github.io/pdfjet/">Documentation</a> ·
  <a href="examples">Examples</a> ·
  <a href="CHANGELOG.md">Changelog</a>
</p>

PDFjet creates PDF documents: text in most scripts, tables, charts, barcodes and
images, accessible and archival when you need it to be. The same API and the
same output come in four languages, and none of them needs a third-party library.

> [!IMPORTANT]
> **PDFjet includes every European language (Latin, Greek, Cyrillic). For
> other scripts, add one package:** the fonts for Chinese, Japanese, Korean,
> Arabic, Hebrew and Thai: on Maven, version 9.2.7, which changes only when
> its fonts do; on NuGet, the same version as PDFjet.
>
> | | Add |
> |---|---|
> | Maven | `<dependency><groupId>com.pdfjet</groupId><artifactId>pdfjet-fonts-world</artifactId><version>9.2.7</version></dependency>` |
> | Gradle | `implementation("com.pdfjet:pdfjet-fonts-world:9.2.7")` |
> | NuGet | `dotnet add package PDFjet.Fonts.World` |
> | Go | `import _ "github.com/edragoev1/pdfjet/v9/resources/fonts/world"` |
> | Swift | `.product(name: "PDFjetFontsWorld", package: "pdfjet-swift")` |
>
> From 9.1.7 the jar of Maven Central, the package of NuGet, a Go program
> and the Swift product carry IBM Plex Sans and Serif, Cascadia Mono, and
> Arimo, Tinos, Cousine and PDFjetSymbols for the 14 standard fonts,
> embedded in the documents that use them: the jar is about 7.5 MB. The add-on
> carries IBM Plex Sans JP, KR, SC and TC and IBM Plex Sans Arabic, Hebrew
> and Thai, about 41 MB. Without it, a constant such as
> `IBMPlexSansJP.Regular` or `IBMPlexSansArabic.Regular` throws an error
> that names the line to add.
>
> **No system fonts are needed,** so the output is the same on a laptop, a
> server and in a Docker container, even a slim image with no fonts
> installed.
>
> **Want a much smaller jar? Take PDFjet.jar from the
> [releases on GitHub](https://github.com/edragoev1/pdfjet/releases): it is
> 3.4 MB, with the fonts of the 14 standard fonts inside.** Its package has all the fonts as files, in `resources/fonts`,
> those of the add-on in `resources/fonts/world`, which PDFjet reads from
> there with the same code; keep that folder next to your program, or only
> the fonts you use.
>
> This repository has all that the examples and the tests read: the fonts in
> `resources/fonts` and the examples' data in `resources/data`. Nothing is
> fetched.

## Why PDFjet

- **Accessible and archival PDFs in one setting.** PDF/UA-1 and PDF/A-1a, 1b,
  2a, 2b, 3a and 3b are built in, and the examples are checked with
  [veraPDF](https://verapdf.org/) on every push.
- **One API, four languages, the same PDF.** Java, C#, Go and Swift share the
  API, and CI compares the PDFs of every port with Java's, page by page.
- **Fast and light.** Every port writes a 500-page document with an embedded
  font in under 100 ms once it is warm (the first run, with the runtime
  starting, takes up to about 260 ms), and each page is written out and freed
  as soon as the next one starts.
- **No third-party dependencies.** The Java library is a single 0.6 MB jar, and the .NET
  library a single 0.9 MB DLL.
- **Layout built in.** Tables that break across pages and repeat their header
  rows, text blocks, columns and charts.
- **Charts that read at a glance.** SimpleBarChart compares a few values in
  horizontal bars, a name at the left of each and its value at the end, one
  bar highlighted, with no axis or legend to set up: the chart to put above
  a table of the same numbers ([Example_20](examples/Example_20.java)). It
  describes itself to screen readers from its data. SimpleLineChart and
  SimpleScatterChart in the same look, and bar and donut charts too.
- **Barcodes built in.** EAN-13, UPC-A, Code 39, Code 128, QR, Data Matrix and
  PDF417.
- **Fonts ready to use.** 97 TrueType and OpenType fonts, IBM Plex Sans and
  Serif, Cascadia Mono, and IBM Plex Sans JP, KR, SC, TC, Arabic, Hebrew and
  Thai, with Unicode text in Latin, Greek, Cyrillic, CJK and right to left
  scripts, and Noto Sans for Hindi, Bengali, Tamil, Khmer and the other
  scripts drawn as outlines (see "Hindi, Khmer and other complex
  scripts"), embedded as subsets of the glyphs a document draws. IBM
  Plex Sans alone covers all 24 official languages of the European Union,
  from Czech ř and Romanian ș to Greek and Bulgarian, with the euro sign and
  each language's quotation marks: a one-page PDF in it is about 28 KB. A
  page of Chinese in IBM Plex Sans SC is about 180 KB, where the whole font
  is 7 MB.
- **Hindi, Khmer and other complex scripts.** PDFjet does not shape these
  scripts itself; the platform's text engine does, and `TextBlock` and
  `TextLine` draw what it found, as they draw any text: the text, the
  fonts, the language and the width, then `drawOn`. A block can mix
  paragraphs of English, Hindi and Arabic, each drawn as it needs. The
  glyphs of these scripts are drawn as outlines,
  read from the font file: the same on every screen, sharp in print, and
  read by screen readers in a tagged PDF, where each line carries its real
  text and language (PDF/UA). The text cannot be selected or searched;
  `PDF.attachText` attaches the exact text to the document for anyone who
  needs it. The engine is built in for Java on servers and desktops
  (java.awt.font, HarfBuzz since Java 9), Android 12 and later (Android's
  own), and Swift on Apple platforms (Core Text); on a server with no fonts
  and no fontconfig, as AWS Lambda, PDFjet starts java.awt.font with a font
  configuration of its own, nothing to install. Java 8's java.awt.font has
  no HarfBuzz: it shapes with the older ICU layout engine, retired since, so
  on Java 8 give the `TextBlock` an `HBShape`. .NET and Go have no text
  engine of their own: add PDFjet's HarfBuzz, nothing to install, on
  Windows, Linux and macOS, x64 and arm64 (AWS Graviton too): in .NET the
  NuGet package `PDFjet.HarfBuzz` (HarfBuzz through HarfBuzzSharp), in Go
  the one line `import _ "github.com/edragoev1/pdfjet/harfbuzz/v9"`
  (go-text/typesetting, HarfBuzz in pure Go); without it, the document
  fails saying what to add. `HBShape` shapes with HarfBuzz's own program,
  `hb-shape`, installed with one line (`apt install libharfbuzz-bin`, `brew
  install harfbuzz`, or HarfBuzz's Windows zip), and only when given with
  `setShaper`, so that a program shapes the same wherever it runs: for
  Swift on Linux and Java 8, in the four languages. Each gives the same
  glyphs at the same places, and the same lines. The
  fonts come with the world fonts: Noto
  Sans, Regular and Bold, for Devanagari (Hindi, Marathi, Nepali), Bengali,
  Gurmukhi, Gujarati, Odia, Tamil, Telugu, Kannada, Malayalam, Sinhala,
  Khmer, Lao and Myanmar, the fonts HarfBuzz, the engine of Chrome and
  Android, is tested with. `Page.drawGlyphs` draws glyphs shaped by any
  engine, for a layout of your own. Example_52 draws a page of Hindi and a
  page of Khmer. Khmer, Lao and Burmese, written without spaces
  between words, break between their words by ICU's dictionaries, which
  come with the world fonts: with every engine.
- **Images.** PNG, JPEG, BMP and WebP, and SVG drawn as vector graphics. For
  logos, icons and drawings, use SVG: it stays sharp at any size and in
  print, and it is far smaller and faster than a PNG with transparency,
  which is decoded and compressed again for every document. A letter with
  a 2 KB SVG logo takes a seventh of the time and a third of the size of the
  same letter with a PNG logo. Keep photos in JPEG.
- **Security.** AES-256 encryption with passwords and permissions, reading
  existing and encrypted PDFs, and limits that keep untrusted input from
  exhausting memory.

<table>
  <tr>
    <td align="center"><a href="examples/Example_01.java"><img src="resources/images/readme/example-text.png" alt="Text blocks in English, Greek and Bulgarian" width="200"></a><br>Text in many scripts</td>
    <td align="center"><a href="examples/Example_23.java"><img src="resources/images/readme/example-table.png" alt="A table of country data" width="200"></a><br>Tables</td>
    <td align="center"><a href="examples/Example_20.java"><img src="resources/images/readme/example-chart.png" alt="Two simple bar charts of electric vehicles, by make and by model year, over a table of the same numbers" width="200"></a><br>Charts</td>
    <td align="center"><a href="examples/Example_37.java"><img src="resources/images/readme/example-barcodes.png" alt="QR, Data Matrix and PDF417 symbols" width="200"></a><br>Barcodes</td>
  </tr>
</table>

## Quick start

Each snippet writes `hello.pdf` with a line in English, Greek and Bulgarian.
The fonts PDFjet carries, such as `IBMPlexSans.Regular`, are paths like
`fonts/IBMPlexSans/IBMPlexSans-Regular.otf`: PDFjet reads the file of that
path if there is one, else the font from the folder `resources/fonts`, else
from the library itself, as the jar of Maven Central carries it. The same
code runs with all three.

Each writes a document of PDF/A-3a and PDF/UA-1, archival and accessible,
with two lines after the PDF is made: its compliance and its title. Write
every document people read, keep or send that way, e-invoices included;
leave the compliance out only for a document that must be encrypted, which
PDF/A forbids.

<details open>
<summary><b>Java</b></summary>

PDFjet is on Maven Central, as `com.pdfjet:pdfjet`. With Maven:

```xml
<dependency>
  <groupId>com.pdfjet</groupId>
  <artifactId>pdfjet</artifactId>
  <version>9.2.7</version>
</dependency>
```

With Gradle:

```groovy
implementation("com.pdfjet:pdfjet:9.2.7")
```

PDFjet 9.3.3 is not on Maven Central, which has 9.2.7. WebP images, links
from addresses, and Arimo, Tinos, Cousine and PDFjetSymbols are in 9.3.3: take
`PDFjet.jar` from the [releases on GitHub](https://github.com/edragoev1/pdfjet/releases).

PDFjet includes every European language (Latin, Greek, Cyrillic). **For
other scripts, add one package, `com.pdfjet:pdfjet-fonts-world`, version
9.2.7:** the fonts for Chinese, Japanese, Korean, Arabic, Hebrew and Thai. It
gets a new version only when its fonts change, not with every release of
PDFjet.

```xml
<dependency>
  <groupId>com.pdfjet</groupId>
  <artifactId>pdfjet-fonts-world</artifactId>
  <version>9.2.7</version>
</dependency>
```

```groovy
implementation("com.pdfjet:pdfjet-fonts-world:9.2.7")
```

From 9.1.7 the jar of Maven Central carries IBM Plex Sans and Serif, Cascadia
Mono, Arimo, Tinos, Cousine and PDFjetSymbols, so their constants in `com.pdfjet.fonts`, such as
`IBMPlexSans.Regular`, work with nothing else to download; that jar is
about 7.5 MB. `pdfjet-fonts-world`, about 41 MB, has IBM Plex Sans JP, KR, SC
and TC and IBM Plex Sans Arabic, Devanagari, Hebrew and Thai, which PDFjet finds on the
classpath; without it, `IBMPlexSansJP`, `IBMPlexSansArabic` and the others
throw an error that names it. The `PDFjet.jar` of the
[releases on GitHub](https://github.com/edragoev1/pdfjet/releases), and the
one `./build-java.sh` builds from this repository, is 3.4 MB: it has Arimo,
Tinos, Cousine and PDFjetSymbols, for the 14 standard fonts, and reads the other
fonts from the folder `resources/fonts`, which its package has.

```java
import com.pdfjet.*;
import com.pdfjet.fonts.*;
import java.io.*;

public class Hello {
    public static void main(String[] args) throws Exception {
        PDF pdf = new PDF(new BufferedOutputStream(new FileOutputStream("hello.pdf")));
        pdf.setCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.setTitle("Hello");
        Font font = new Font(pdf, IBMPlexSans.Regular).setSize(18f);
        Page page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Hello, World! Γειά σου, κόσμε! Здравей, свят!").setLocation(50f, 100f).drawOn(page);
        pdf.complete();
    }
}
```

</details>

<details>
<summary><b>C#</b></summary>

PDFjet is on NuGet, as `PDFjet`, for .NET 8 or later and .NET Framework 4.8,
strong-named. With the .NET CLI:

```bash
dotnet add package PDFjet --version 9.3.1
```

Or in the project file:

```xml
<PackageReference Include="PDFjet" Version="9.3.1" />
```

PDFjet 9.3.3 is not on NuGet, which has 9.3.1. WebP images, links from
addresses, and Arimo, Tinos, Cousine and PDFjetSymbols are in 9.3.3: take
`PDFjet.dll` from the [releases on GitHub](https://github.com/edragoev1/pdfjet/releases).

PDFjet includes every European language (Latin, Greek, Cyrillic). **For
other scripts, add one package, `PDFjet.Fonts.World`, the same version:**
the fonts for Chinese, Japanese, Korean, Arabic, Hebrew and Thai.

```bash
dotnet add package PDFjet.Fonts.World
```

From 9.1.7 the package of NuGet carries IBM Plex Sans and Serif, Cascadia
Mono, Arimo, Tinos, Cousine and PDFjetSymbols, so their constants, such as `IBMPlexSans.Regular`, work with
nothing else to download; it is about 14 MB. `PDFjet.Fonts.World`, about 41
MB, has IBM Plex Sans JP, KR, SC and TC and IBM Plex Sans Arabic, Hebrew
and Thai, which PDFjet finds on its own; without it, `IBMPlexSansJP`,
`IBMPlexSansArabic` and the others throw an error that names it. The
`PDFjet.dll` of the [releases on GitHub](https://github.com/edragoev1/pdfjet/releases)
is small: it has Arimo, Tinos, Cousine and PDFjetSymbols, for the 14 standard fonts,
and reads the other fonts from the folder `resources/fonts`, which
its package has.

```csharp
using System.IO;
using PDFjet.NET;

public class Hello {
    public static void Main() {
        var pdf = new PDF(new BufferedStream(new FileStream("hello.pdf", FileMode.Create)));
        pdf.SetCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.SetTitle("Hello");
        var font = new Font(pdf, IBMPlexSans.Regular).SetSize(18f);
        var page = new Page(pdf, Letter.PORTRAIT);
        new TextLine(font, "Hello, World! Γειά σου, κόσμε! Здравей, свят!").SetLocation(50f, 100f).DrawOn(page);
        pdf.Complete();
    }
}
```

</details>

<details>
<summary><b>Go</b></summary>

```bash
go get github.com/edragoev1/pdfjet/v9@latest
```

If `go get` reports `404 Not Found` from `proxy.golang.org`, the Go module
proxy has not made the module available yet. Fetch it straight from GitHub
instead:

```bash
GOPROXY=direct GONOSUMDB=github.com/edragoev1/pdfjet go get github.com/edragoev1/pdfjet/v9@latest
```

```go
package main

import (
	"log"

	pdfjet "github.com/edragoev1/pdfjet/v9/src"
	"github.com/edragoev1/pdfjet/v9/src/IBMPlexSans"
	"github.com/edragoev1/pdfjet/v9/src/compliance"
	"github.com/edragoev1/pdfjet/v9/src/letter"
)

func main() {
	pdf, err := pdfjet.NewPDFFile("hello.pdf")
	if err != nil {
		log.Fatal(err)
	}
	pdf.SetCompliance(compliance.PDF_A_3A_UA_1)
	pdf.SetTitle("Hello")
	font := pdfjet.NewFontFromFile(pdf, IBMPlexSans.Regular).SetSize(18)
	page := pdfjet.NewPage(pdf, letter.Portrait())
	pdfjet.NewTextLine(font, "Hello, World! Γειά σου, κόσμε! Здравей, свят!").SetLocation(50, 100).DrawOn(page)
	if err := pdf.Complete(); err != nil {
		log.Fatal(err)
	}
}
```

The module path carries the major version, as Go requires from v2 on. The Go
module has the source of the library and the examples, and the fonts PDFjet
carries, in `resources/fonts`. The data files of the examples, in
`resources/data`, and the images, in `resources/images`, are not in it: each
folder has a `go.mod` of its own, which keeps it out. The module of 9.1.5 has
no fonts: use the font files of its package from the release on GitHub.

PDFjet includes every European language (Latin, Greek, Cyrillic). **For
other scripts, add one line to your program:** the fonts for Chinese,
Japanese, Korean, Arabic, Hebrew and Thai.

```go
import _ "github.com/edragoev1/pdfjet/v9/resources/fonts/world"
```

Go builds the fonts a program embeds into the program itself, uncompressed.
So only IBM Plex Sans and Serif, Cascadia Mono, Arimo, Tinos, Cousine and PDFjetSymbols are
built in, 10 MB: a program like the one above is about 15 MB. The fonts of the other scripts,
IBM Plex Sans JP, KR, SC and TC and IBM Plex Sans Arabic, Devanagari, Hebrew and Thai,
are 52 MB more, built in only when the program has the line above, which
makes it about 69 MB. Without it, `IBMPlexSansJP.Regular`,
`IBMPlexSansArabic.Regular` and the others are read from the folder
`resources/fonts/world` of the working directory when it has them, and are
an error that names this line when it does not.

A program that draws only with font files of its own, such as one built to
WebAssembly for a browser, can leave the 10 MB out with the build tag
`pdfjet_nofonts`:

```sh
go build -tags pdfjet_nofonts
```

The constants of the fonts PDFjet carries are then read from the folder
`resources/fonts` of the working directory, or are an error that names the
tag, as `corefont.Helvetica()` is, and an SVG image with text needs `SetFont`.
</details>

<details>
<summary><b>Swift</b></summary>

PDFjet for Swift runs on Linux as well as on macOS, so it serves a Swift server
too. It uses only the parts of Foundation that Linux has, such as `Data` and
the streams, and none of Apple's frameworks (no CoreGraphics, PDFKit or
CryptoKit): its compression, encryption, fonts, images and layout are its
own. The Build workflow tests it on Linux and on macOS on every push.

Add PDFjet to the `Package.swift` of your package, from
[pdfjet-swift](https://github.com/edragoev1/pdfjet-swift): the same library,
copied there from each release with the same version, as a download of about
50 MB, where SwiftPM would clone this whole repository, about 800 MB of history
of the four ports, their examples and their test data:

```swift
dependencies: [
    .package(url: "https://github.com/edragoev1/pdfjet-swift", from: "9.3.3"),
],
targets: [
    .executableTarget(name: "App", dependencies: [
        .product(name: "PDFjet", package: "pdfjet-swift"),
        .product(name: "PDFjetFontsWorld", package: "pdfjet-swift"),   // Only for scripts not European
    ]),
]
```

PDFjet includes every European language (Latin, Greek, Cyrillic). **For
other scripts, add the `PDFjetFontsWorld` line above;** leave it out
otherwise: the fonts for Chinese, Japanese, Korean, Arabic, Hebrew and
Thai. The product `PDFjet` carries IBM Plex Sans and Serif, Cascadia Mono,
Arimo, Tinos, Cousine and PDFjetSymbols, about 10 MB, so their constants, such as `IBMPlexSans.Regular`, work
anywhere. A Swift program is often an iPhone or Mac app, which should not
carry the 52 MB of the fonts of the other scripts, IBM Plex Sans JP, KR, SC
and TC and IBM Plex Sans Arabic, Devanagari, Hebrew and Thai, unless it draws in them:
with the `PDFjetFontsWorld` line, they are built into your app, and no code
is needed, as PDFjet finds their bundle on its own. Without it, PDFjet reads
them from the folder `resources/fonts/world` of the working directory, as
in this repository and the release packages, and a constant of one of them
that is in neither place throws an error that names the line to add. An app
that named the product `PDFjetFonts` before 9.1.7 still builds; that
product is now part of `PDFjet`.

```swift
import Foundation
import PDFjet

let pdf = PDF(OutputStream(toFileAtPath: "hello.pdf", append: false)!)
pdf.setCompliance(Compliance.PDF_A_3A_UA_1)
pdf.setTitle("Hello")
let font = try Font(pdf, IBMPlexSans.Regular).setSize(18.0)
let page = Page(pdf, Letter.PORTRAIT)
TextLine(font, "Hello, World! Γειά σου, κόσμε! Здравей, свят!").setLocation(50.0, 100.0).drawOn(page)
try pdf.complete()
```

</details>

## Performance

Each port writing a document with 60 lines of Latin, Greek and Cyrillic text per
page in IBM Plex Sans, the median of 7 runs on an AMD Ryzen 5 5600G, at 9.1.7
(5 November 2026, benchmarks/ports/results/2026-11-05-c652db89.log). Peak memory
is that of the whole process writing the 500-page document, runtime included.

| Port | 100 pages | 500 pages | Peak memory |
|---|---|---|---|
| Java | 15 ms | 61 ms | 86 MB |
| C# | 43 ms | 60 ms | 50 MB |
| Go | 12 ms | 59 ms | 11 MB |
| Swift | 20 ms | 97 ms | 25 MB |

## Examples

The [examples](examples) folder has 87 examples, the same in every port.
Examples 1 to 52 show the features of the library, one or a few at a time,
Example 86 one variable font at 25 weights and three widths, and Example 87
an SVG image of gradients.
Examples 53 to 85 are whole business documents and printable forms: an
invoice, a quote, a receipt, a statement, a delivery note, a purchase order,
a credit note, a payment reminder and a pro forma invoice; letters, reports, a
price list, a catalog, an agenda and minutes; forms to fill in by hand, such as
an application form, a timesheet and a checklist; and shipping labels. Each is
a complete program to start from, every one of them PDF/UA, and the money
documents PDF/A-3a as well. They
draw in the fonts PDFjet carries, which the library reads from
`resources/fonts` or from itself, and
read the data files of `resources/data`, so they need nothing fetched. Build
a port and run all of its examples, or run one example by its number:

| Port | All examples | One example |
|---|---|---|
| Java | `./build-java.sh` | `./run-java.sh 01` |
| C# | `./build-dotnet.sh` | `./run-dotnet.sh 01` |
| Go | `./build-go.sh` | `./run-go.sh 01` |
| Swift | `./build-swift.sh` | `./run-swift.sh 01` |

The examples read the data files by paths relative to the repository root,
such as `resources/data/the-idiot.txt`, and the scripts run them there.
`resources/data/README.md` says where each file comes from and under which
license.

On Linux, install these first:

```bash
sudo apt install libc6-dev gcc
```

On Windows, use the `.cmd` scripts of the same names.

`booklet/build.sh` writes the PDFjet booklet with PDFjet: an introduction to
the library and a guide to its API, each feature with the smallest code that
shows it, as a PDF/UA document with bookmarks and a linked table of contents.
It writes one booklet for each port and one with the code of the four ports,
`booklet/PDFjet-Booklet-*.pdf`, from `booklet/content.txt` and the snippet
programs in `booklet/snippets`. `booklet/check-snippets.sh` builds and runs the
snippets in the four ports and checks that they write the same PDFs.

## PDFjet for Rust and JavaScript

[rust/](rust/README.md) is PDFjet in Rust: the crate `pdfjet`, and the npm
package [`@pdfjet/core`](https://www.npmjs.com/package/@pdfjet/core), the same
engine compiled to WebAssembly, for Node, Bun, Deno, Cloudflare Workers and
browsers. Its version is PDFjet's. Its API is its own: a document is JSON, or
is built a step at a time, or drawn with classes such as `TextLine` and
`Table`. It does not have every feature of the four ports yet; [TODO.md](TODO.md)
has the table. A Rust program takes it from
[pdfjet-rust](https://github.com/edragoev1/pdfjet-rust), a copy of each
release, small to clone:

```toml
pdfjet = { git = "https://github.com/edragoev1/pdfjet-rust", tag = "v9.3.3" }
```

`./test-rust.sh` checks it, and `rust/npm/build.sh` builds the WebAssembly.

## Builds

The `Build` GitHub Actions workflow runs `build-java.sh`, `build-dotnet.sh`,
`build-go.sh` and `build-swift.sh` on every push to `main` and on pull
requests, one job per port. A job fails if the library or an example does not
compile or compiles with a warning, `go vet` reports a problem in the Go port,
an example exits with an error, an example does not create its PDF file, or a
unit test fails. The job `rust` does the same for the Rust port, with
`test-rust.sh` and `rust/npm/build.sh`. Another job then checks the PDFs with `.github/scripts/check-example-pdfs.py`:
each example must render the same, with its text in the same fonts, sizes,
colors and positions and the same drawing instructions on every page, in the
C#, Go and Swift ports as in Java, and
each example that declares PDF/A or PDF/UA compliance must pass
[veraPDF](https://verapdf.org/) in all four ports.

To run the same checks locally before pushing, run `./check-examples.sh`. It
builds the four ports and runs their unit tests one after another in the
repository folder, builds and tests the Java port again with JDK 8, and then
checks their PDFs, so it needs the four toolchains, a JDK 8 (in `JAVA8_HOME`,
`/opt/jdk8*` or `/usr/lib/jvm`), Python 3, veraPDF, Node 22.13 or later with
npm, for PDF.js, and Poppler's `pdftoppm` and `pdftotext` (`poppler-utils` on
Ubuntu). It stops, and says what to install, before it builds anything when
one of them is missing or Node is too old.

### The viewers the PDFs are checked in

The examples are checked in the engines of five viewers, with MuPDF
(SumatraPDF) as the reference the others are compared against:

| Viewer | Engine | Covers | How it is checked |
|---|---|---|---|
| Chrome | PDFium | Chrome, Brave, Opera, Vivaldi, Android | automatically, in CI and `check-examples.sh` |
| Firefox | PDF.js | Firefox | automatically (PDF.js in Node, in CI and `check-examples.sh`), and in Firefox by hand now and then |
| Safari | PDFKit | Preview, Safari, iPhone and iPad | automatically, in CI on macOS |
| Acrobat Reader | Adobe PDF Library | Acrobat, Edge, Adobe Document Cloud | by hand, on Windows |
| Evince / Okular | Poppler | Linux desktop viewers, CUPS printing, command-line tools | automatically, in CI and `check-examples.sh` |

Checked automatically means that `.github/scripts/check-viewers.py` opens every
example, and the encrypted ones with their passwords, in the engine: each page
must render, not be blank, and look like MuPDF's render of it within set
limits, and the engine must extract every character of its text that MuPDF
does. The renders are kept, a contact sheet of each PDF beside MuPDF's, to
look at.

The `Windows` workflow runs the Windows scripts, `build-java.cmd`,
`build-dotnet.cmd`, `build-go.cmd` and `build-swift.cmd`, on a Windows runner
and checks that every example creates its PDF file. It only runs when started
from the Actions tab.

## Unit tests

Each port has unit tests with the same cases and the same expected values, so
a difference between the ports fails a test. They cover the numbers written in
content streams, the stream filters, page sizes, fonts, text lines, text
blocks, text boxes, cells and tables, right to left text, the page graphics
state, shapes, charts, SVG, PNG, BMP and WebP images, bookmarks, layers, writing and
reading back PDFs, encryption with passwords and permissions, and the
barcodes. A test for a known bug is skipped, with the TODO.md item as its
reason.

| Port | Tests | Framework | Run |
|---|---|---|---|
| Java | `tests/java` | JUnit 5 | `./test-java.sh` |
| C# | `tests/dotnet` | xUnit | `./test-dotnet.sh` |
| Go | `src/**/*_test.go` | `testing` | `./test-go.sh` |
| Swift | `tests/swift` | Swift Testing | `./test-swift.sh` |

The tests are not part of the libraries and add no dependency to them.
`test-java.sh` downloads the JUnit console launcher once into `build/junit`
and checks its SHA-256, and builds and runs the tests on Java 8 as on later
releases. The C# tests compile the library sources into the test project, so
they can test internal classes, and restore xUnit from NuGet. The tests of
every port read the PngSuite images of `tests/data/PngSuite`, the fonts of
`resources/fonts` and the data files of `resources/data` from the repository.
The PDFs the tests make stay in memory, and the files they need to write go to
the system's temporary directory. `./check-examples.sh` runs the unit tests of each port after its
examples.

## Documentation

The API references and the example pages are published at
<https://edragoev1.github.io/pdfjet/>. The `Documentation` GitHub Actions
workflow rebuilds and publishes the site on every push to `main`, so the
generated HTML is not kept in git. The workflow also runs the Java examples and
publishes the PDF files they create, which the example pages link to. This
needs the repository's Pages source
(Settings > Pages) set to GitHub Actions.

To build them locally, `./generate-documentation.sh` runs Javadoc for the Java
port into `docs/java`, and [DocFX](https://dotnet.github.io/docfx/) for the C#
port into `docs/dotnet`. DocFX reads the XML doc comments (`/// <summary>`) in
`net/pdfjet`; its configuration is in `docfx/`. Install DocFX once with
`dotnet tool install -g docfx`. The Go reference is built with
[doc2go](https://abhinav.github.io/doc2go/) from the doc comments in `src` into
`docs/go`, leaving out the example programs in `src/examples`. The script runs
doc2go v0.12.2 with `go run`, so it needs no install. The Swift reference is built
with [DocC](https://www.swift.org/documentation/docc/), which comes with the
Swift toolchain, from the doc comments in `Sources/PDFjet` into `docs/swift`.
Its pages expect to be served from `/pdfjet/swift/`, so they do not work when
opened straight from disk.

## Java compatibility

The Java library and examples compile and run on Java 8 and later. With JDK 9
or newer, the Java build scripts pass `javac --release 8`, so `PDFjet.jar` and
the examples run on Java 8 whichever JDK builds them, and any API newer than
Java 8 is rejected. Java 8's `javac` has no `--release` option, so the scripts
leave it out there; that `javac` builds Java 8 class files anyway.

## Which class to use

PDFjet has several classes that draw text and two that group content. Each
has one job:

| Class | Use it for |
|---|---|
| `TextLine` | One line of text in one font: a title, a label, a value. It does not wrap. |
| `TextBlock` | One run of text in one font that wraps at its width: a note, a table cell, a paragraph in a box. It breaks words that do not fit, wraps right to left and Thai text, draws Hindi, Khmer and the other complex scripts as outlines, highlights keywords, and can be cut to a height with the lines aligned to the top, center or bottom. |
| `TextColumn` | Paragraphs of `TextLine` objects that differ in font, size or color, drawn in one place: an article page with bold or colored words, justified paragraphs, CJK paragraphs, or a rotated column. |
| `TextFrame` | Paragraphs that continue from one frame to the next: the columns of an article or the pages of a long text. `hasMoreText` says whether a next frame is needed. |
| `Container` | A group of drawable elements, shapes, text, images, annotations and other containers, that are moved, rotated and scaled together and drawn into a page. |
| `Stamp` | Content that repeats on many pages, like a header, a footer or a watermark. It is written once as a form XObject and each placement is a single operator, so the file stays small. |

`Table` and `BigTable` draw tables, with a `TextBlock` in a cell when the
cell text needs wrapping. Example_01, 10, 11, 12, 15 and 31 show these classes.
Their data files are comma, pipe or tab separated values read as RFC 4180
reads them, so a quoted field can hold a delimiter or, as a spreadsheet exports
a cell of several lines, line breaks, which a table draws as spaces.
A cell holds text or one drawable, set with `Cell.setDrawable` (or
`setImage`, `setBarcode`, `setTextBlock`, `setTextColumn`): an image, a QR
code, a chart or another table, placed at the padding and aligned as the text
is.
`BigTable` is for tables of any length: it reads its rows from a delimited
file, or with `setTableData(header, rows)` from an `Iterable` in Java, an
`IEnumerable` in C#, a sequence in Swift or an `iter.Seq` in Go
(`SetTableRows`). It goes through the rows twice, once to measure the columns
and once to draw them, keeps none of them and writes each page when it is full,
so its memory stays flat; Example_24, given the full data file of its sample,
draws 2,546 pages that way. A tagged document, PDF/UA or PDF/A of level A,
keeps a little of each row until `complete()`, for the structure tree it
writes at the end.

**Table or BigTable?** Use `BigTable` for a table of plain one-line rows,
however long: statements, transaction lists, reports and exports. Every row
has one height and one style, a field too wide for its column is cut short,
and it is the faster of the two: a 600-row statement takes 5.6 ms in Java
to `Table`'s 7.7. Use `Table` when cells need more: text that wraps onto
several lines, an image, a barcode or a chart in a cell, cells that span
columns or rows, page totals and totals carried forward, or a style for each
cell.
`setColumns(3, 0, 11)` draws the fourth, first and twelfth fields of every row
and of the header, in that order, where `setNumberOfColumns(n)` draws the first
n. `setShadingColor` and `setBorderColor` change the colors of every other row
and of the lines, or leave them out with `Color.transparent`, `setPadding` sets
the space on each side of the text, and `setFooter("Seite {page} von {pages}",
font)` replaces the "Page {page} of {pages}" footer, or leaves it out with a
null text.

## Fonts, and what a PDF embeds

PDFjet works with any TrueType (`.ttf`) or OpenType (`.otf`) font file:
pass its path to the `Font` constructor. The fonts PDFjet carries are all
`.otf` files, fonts of CFF outlines: their constants, such as
`IBMPlexSans.Regular`, are paths such as
`fonts/IBMPlexSans/IBMPlexSans-Regular.otf`. Example_07 draws in a `.ttf`
file on purpose. Every font is embedded as a
subset when the document is completed, the outlines of the glyphs it does not
draw left out. What a PDF embeds:

- A TrueType font, `/FontFile2`, keeps its glyphs drawn and the tables a
  reader needs: `head`, `hhea`, `hmtx`, `maxp`, `loca`,
  `glyf`, `cvt `, `fpgm`, `prep`, `gasp`, `cmap`, `OS/2`, `name` and `post`
  (without the names of the glyphs).
- A font of CFF outlines, `/FontFile3` with `/Subtype /CIDFontType0C`, the way
  PDF carries such a font since PDF 1.3, embeds a CFF table of the glyphs
  drawn alone, .notdef first, as a CIDFont: its charset gives each glyph its
  number in the whole font as its CID, by which the page draws it (ISO
  32000-2, 9.7.4.2). A name-keyed font, as IBM Plex Sans is, is written as a
  CIDFont of Adobe-Identity-0, its Font DICT with the identity matrix and its
  Top DICT with the font's FontMatrix, written: its own, as Cascadia Mono's
  .otf of 2,048 units to the em has, or the default. Each glyph is written
  with the subroutines it calls in place, and the subset has none; the
  strings and Font DICTs not used are left out.
  A line of Korean in IBM Plex Sans KR embeds about 3 KB of its 1 MB.
- Every glyph keeps its number, or its CID, so the pages, the widths and the text a reader copies are those of
  the whole font; the font's name has the six capitals and a plus of a
  subset, its widths and its ToUnicode map list the glyphs kept, and a
  PDF/A-1 document has the CIDSet PDF/A-1 asks of a subset. The four ports
  embed the same subset, byte for byte.
- `setSubset(false)` keeps a font whole, and so does a font whose license
  forbids subsetting, by the fsType of its `OS/2` table. Fonts read
  from one file are one font program in a PDF, and the glyphs any of them
  draws are in it.
- A font added to the objects of an existing PDF, `new Font(objects,
  stream)`, is a subset too, from 9.0.5: its objects are numbered when it
  is added and filled in when the objects are added to the PDF, after the
  pages are drawn. `setSubset(false)` is called before then.

The SIL Open Font License of the fonts PDFjet carries allows a document to embed
them, whole or subset: a document is not a distribution of the font.

### Choosing a font you may embed

A font is software with a license, and a PDF that embeds a font carries a
copy of it, a subset at least. That a font is on a computer does not mean
that any program may embed it in documents. This is why PDFjet carries a set
of fonts, chosen for their scripts and their licenses: so that a program has
the fonts it needs, for most of the world's languages, that any document may
embed. In this order:

1. **The fonts PDFjet carries** first, in `resources/fonts` and read from the
   library itself: IBM Plex Sans and Serif, Cascadia Mono, Arimo, Tinos and
   Cousine, whose letters are as wide as those of Arial or Helvetica, Times New
   Roman and Courier New, and PDFjetSymbols, signs of mathematics, Greek letters,
   check marks, stars and arrows, made of glyphs of Noto fonts; and, in the
   add-on of the other scripts, IBM Plex Sans Arabic, Devanagari, Hebrew and Thai and IBM
   Plex Sans JP, KR, SC and TC. All are under the SIL Open Font License, which
   lets any document embed them, for any use.
2. **Google Fonts**, [fonts.google.com](https://fonts.google.com), next:
   every family there is under the SIL Open Font License, the Apache License
   2.0 or the Ubuntu Font Licence, each of which lets a document embed the
   font. Use the files of the `static` folder of the download, one for each
   weight, or the variable font, such as `Roboto[wdth,wght].ttf`, through a
   `VariableFont`, at any weight: see the question below. A variable font
   loaded as any other font draws its default weight only, Regular even
   for Bold.
3. **Any other font only once its license says so.** The SIL Open Font
   License is the one to look for. The fonts that come with Windows or
   macOS, such as Georgia, Tahoma, Arial, Calibri or Helvetica Neue, are
   licensed for use on that computer: copying the file to a server to make
   PDFs there, or shipping it with an application, is usually not allowed,
   whatever embedding the font's own fsType permits. A font bought from a
   foundry has its own terms, often a license for embedding in documents or
   apps apart from the one for the desktop.

The fsType of a font's `OS/2` table is its maker's signal of what embedding
allows, and PDFjet keeps a font that forbids subsetting whole; but the
license is what the maker granted, and it is the one to read. This is not
legal advice: when in doubt, ask the font's maker.

Up to 9.1.7 IBM Plex Sans and Serif, Cascadia Mono and IBM Plex Sans
Arabic, Hebrew and Thai came as `.ttf` files; from 9.1.9 they are the `.otf`
files of the same releases, whose subsets are smaller, with the same widths,
kerning and line metrics. A path loads the file it names: a path to the
`.ttf` of one of them, such as `fonts/IBMPlexSans/IBMPlexSans-Regular.ttf`,
that is not a file fails with an error that names the `.otf` path and the
constant to write, here `IBMPlexSans.Regular`.

### I have a variable font: how do I use it with PDFjet?

A PDF embeds one weight of a font at a time, never the variable font
itself. A `VariableFont` makes that weight from the variable font, a `.ttf`
or a variable `.otf` of CFF2 outlines, such as Adobe's Source Serif 4 and
Source Sans 3, at any value of its axes, not only at its named weights: wght 350, between Light
and Regular, or 550 with wdth 87.5 for narrower letters.

```
Java:   VariableFont plex = new VariableFont(Files.readAllBytes(Paths.get("IBMPlexSans[wdth,wght].ttf")));
        Font light = plex.newFont(pdf, Collections.singletonMap("wght", 350f));
C#:     VariableFont plex = new VariableFont(File.ReadAllBytes("IBMPlexSans[wdth,wght].ttf"));
        Font light = plex.NewFont(pdf, new Dictionary<string, float> { ["wght"] = 350 });
Go:     file, _ := os.ReadFile("IBMPlexSans[wdth,wght].ttf")
        plex, err := pdfjet.NewVariableFont(file)
        light, err := plex.NewFont(pdf, map[string]float32{"wght": 350})
Swift:  let plex = try VariableFont(Array(try Data(contentsOf: URL(fileURLWithPath: "IBMPlexSans[wdth,wght].ttf"))))
        let light = try plex.newFont(pdf, axes: ["wght": 350])
```

The font is read once; each weight is made the first time it is asked for,
in a millisecond or two, and kept for the next document, up to 4 MB of
weights (a dozen of IBM Plex Sans), so keep the `VariableFont` and use it
for every document. `setCacheSize` (`SetCacheSize` in Go and C#) sets
another size, in bytes: more for a font whose weights are large, such as
64 MB for Noto Sans CJK, whose weights are 18 MB each, or 0 to keep none.
Each weight has the widths, the kerning and the metrics
of that weight, and a name of its own in the PDF, such as
IBMPlexSansRoman_350wght. An axis not given keeps its default, and a value
outside an axis's range is taken as its nearest end, as in CSS.
`getAxes` (`Axes` in Go, `GetAxes` in C#, `axes()` in Swift) lists the
font's axes and their ranges, and `instanceFont` (`InstanceFont` in Go and
C#) makes one weight as the bytes of a static font, a `.ttf`, or a `.otf`
from a variable `.otf`, to load as any other font or to save as a file.

A font with an `avar` table of version 2 is refused, with the reason. For
one, make the weights you need with the free fontTools (`pip install
fonttools`), once, and load each file as any other font:

```
fonttools varLib.instancer Font[wght].otf wght=400 -o Font-Regular.otf
fonttools varLib.instancer Font[wght].otf wght=700 -o Font-Bold.otf
```

A few families change some glyphs at some weights, such as a simpler `$`
at the heaviest, through the feature variations of their `GSUB` table;
PDFjet keeps those glyphs in their default form.

### Wide tables: a condensed font

For a report of many columns, a condensed font, drawn narrower by its
designer, fits more text in each column than a narrower column of the
regular font, with fewer fields cut or wrapped. IBM Plex Sans Condensed
matches the IBM Plex Sans PDFjet carries, with Greek and Cyrillic, under the
same SIL Open Font License; its letters are about 10% narrower, so a column
holds about 11% more text. It is not carried by PDFjet: download it from
[fonts.google.com](https://fonts.google.com/specimen/IBM+Plex+Sans+Condensed)
or [IBM's repository](https://github.com/IBM/plex), and load its files as any
other font, for a `Table`'s cells or a `BigTable`.

## Right to left text

`Bidi.reorderVisually` prepares a line of Hebrew, Arabic, Persian or Urdu text
for drawing. It puts the line in visual order, with left to right text such as
Latin words and numbers nested in it one level deep, and replaces the Arabic,
Persian and Urdu letters with their joined forms, including the lam-alef
ligature. `TextBlock.setRightToLeft(true)` wraps right to left text at the
width of the text block and prepares each line that way. Example_04 shows both.

The letters are shaped by replacing them with the presentation forms that fonts
map to Unicode. PDFjet does not use a font's OpenType substitution table (GSUB),
and uses only the mark positioning of its positioning table (GPOS), so:

- Urdu is drawn in the Naskh style of the Arabic fonts, not in Nastaliq, the
  style Urdu is usually printed in. Nastaliq fonts, such as Noto Nastaliq
  Urdu, depend on the OpenType tables, so they are not expected to work.
- Diacritics are positioned on their letters by the GPOS table of the font,
  as described in [Marks](#marks).
- The marks on a lam-alef ligature are put on its lam.
- A font's localized forms, such as the Urdu shapes of some digits, and its
  optional ligatures and kerning are not used.
- Only the letters of Arabic, Persian and Urdu are shaped. Letters used only by
  other languages written in Arabic script, such as Pashto, Sindhi or Kurdish,
  are drawn unjoined.
- Each string is laid out as a right to left line. The explicit embedding,
  override and isolate controls are left out, and text that is already shaped
  into presentation forms is not supported.

Right to left text is drawn in visual order, and PDF viewers put it back in
logical order when the text is copied or extracted. The joined letters map back
to the letters they stand for, so the words come out as typed, but:

- A bracket in right to left text is drawn with the glyph of its mirror image,
  and the viewers reverse the line without mirroring the brackets back. So
  `Bidi.reorderVisually` puts a right-to-left mark (U+200F) before each bracket
  it mirrors, and PDFjet draws the bracket in a marked content span that has
  the bracket that was typed as its ActualText, and does not draw the mark.
  Brackets around left to right text, as in `مرحبا (hello) عالم`, stay with
  that text when it is copied, so `Bidi.reorderVisually` puts a left-to-right
  mark (U+200E) on each side of the run instead, and PDFjet draws the run,
  brackets included, in one span whose ActualText is its text between the two
  marks. Poppler and MuPDF then copy the brackets on the right sides of the
  text, and the two marks, which are invisible, with it. MuPDF can move a
  bracket at either end of a line to the other end, and Poppler puts a space
  before a closing bracket after a word whose last letter has a mark, as in
  `(كَتَبَ )`.
- The zero width non-joiner and joiner, as in `می‌خواهم`, are not drawn, but
  each is put in the ActualText of the glyph before it, with a space glyph that
  takes no room standing in for it, so Poppler and MuPDF copy them. A font that
  has glyphs for them draws those instead. A joiner inside a lam-alef ligature
  is left out.
- Poppler separates an Arabic comma or a period from the word before it, as in
  `مادر ،`, and MuPDF moves numbers, such as `۱۴۰۳`, next to a word beside
  them.

Marking the lines with their text in logical order as ActualText does not help:
Poppler and MuPDF reverse that text as well.

## Text without spaces between words

`TextBlock` wraps text at its spaces. Thai text has no spaces between its
words: `TextBlock` finds them with ICU's dictionary of Thai, which comes with
the world fonts, and breaks there, as Chrome does (the Thai UDHR, 300 points
wide, breaks into Chrome's very lines). Text that already has zero width
spaces (U+200B) between its words is broken at them alone, as before; a
zero width space is not drawn. A word too wide for a line by itself is broken
between its characters, so it still fits in the text block. A right to left word is
shaped as a whole before it is broken, so its letters keep their joined forms on
both sides of the break. The Thai text of Example_04,
`resources/data/languages/thai.txt`, has a zero width space between its words.
ICU's dictionaries of Thai, Lao, Khmer and Burmese are under the Unicode
License, in `resources/fonts/world/ICUDictionaries`.

## Marks

A mark, like a Hebrew or Arabic vowel mark or a Thai tone mark, is moved to
where the GPOS table of the font puts it: on its letter or ligature, or on the
mark it attaches to, like a Thai tone mark above an upper vowel or an Arabic
fatha above a shadda. The marks of a letter are stacked in the order HarfBuzz
puts them in, so the stacking does not depend on the order they were typed in.
A font without the table draws its marks where the font puts them by default,
and a mark on another mark on top of it.

Text extraction tools take a mark that is moved up or down for text off the
line, and break the word at it. Each word with a moved mark is drawn in a
marked content span that has the text of the word as its ActualText, so Poppler
extracts the word whole. MuPDF 1.27 extracts the letters and marks in order,
but puts spaces inside some of these words, after a moved mark, going by the
positions of the glyphs rather than by the ActualText.

Scripts whose letters change shape or order by the letters around them, such
as Devanagari (Hindi), Bengali, Tamil and the other Indic scripts, Khmer,
Myanmar, Sinhala and the Nastaliq style of Urdu, are not supported: they need
the substitution table (GSUB) and the reordering of a shaping engine, which
PDFjet does not have. Their letters are drawn one after another, so a vowel
written before its consonant comes after it, and conjuncts are not joined.
Lao is not supported either.

## Encryption

`Encryption` encrypts a PDF with 256-bit AES, revision 6 of the standard
security handler of ISO 32000-2, with a user password, an owner password and
the permissions granted to the user. Example_47 shows it in all four ports. The
Java, C# and Go ports use the ciphers and hash functions of their platforms.
Swift has no cryptography in its standard library on Linux, and this library has
no dependencies on external packages, so the Swift port has its own AES, SHA-2,
MD5 and RC4 in `Sources/PDFjet/Cryptography.swift`, which its `Decryptor` uses
as well. The four ports write the same encryption dictionary, with random salts
in the password hashes.

A password is used as typed, in UTF-8, and at most 127 bytes of it are used,
which is where PDF readers cut it too. (The Poppler command line tools, such as
`pdftotext -upw`, take passwords of at most 32 characters; MuPDF and qpdf take
the full length.) ISO 32000-2 also asks for the SASLprep
normalization of the password, which none of the ports applies: Go has no
Unicode normalization without an external package, and the ports are kept the
same. Type passwords in precomposed (NFC) form, as keyboards produce them. A
password that is not set is empty, so a PDF whose user password is not set opens
without a prompt, with the permissions applied.

`PDF.read` also reads encrypted PDFs, made by PDFjet or by other producers:
RC4 and AES-128 (revisions 2 to 4 of the standard security handler) and AES-256
(revisions 5 and 6). A PDF that opens without a password is decrypted by the
plain `read`. For one that needs a password, pass its user or owner password to
`read(inputStream, password)` in Java and C#, `ReadWithPassword(buf, password)`
in Go, or `read(from:password:)` in Swift. A wrong password raises an error
that says so, and so does a missing one; in Go, `Read` and `ReadWithPassword`
return it.

A PDF/UA file may be encrypted; a PDF/A file may not. ISO 14289-1 requires an
encrypted PDF/UA file to grant the permission to extract content for
accessibility, so `Encryption` grants it when the compliance is PDF/UA, whatever
the `Permissions` say. Set the compliance before the encryption for this to
apply. Such a file passes veraPDF's ua1 check with `--password` in all four
ports. veraPDF 1.30.2 computes a wrong file key for about one in forty AES-256
files, whichever producer made them, because the loop of its password hash
(ISO 32000-2 Algorithm 2.B) runs one round too many when the last byte of the
round's output is exactly the round number minus 31; it then reports *Can't
decrypt string* and a metadata parsing failure. Poppler and MuPDF open
those files, and so does `PDF.read`. The Swift AES in `Cryptography.swift`
encrypts about 40 MB per second in a release build and 1 MB per second in a
debug build.

## Drawing on existing documents

`read` returns the objects of an existing PDF, and `new Page(pdf, pageObj)`
makes one of its pages a page to draw on: what is drawn goes on top of its
content, and the rest of the document stays as it was. Example_50 stamps
every page APPROVED, numbers the pages, writes REVIEW COPY up the left margin
with `setTextRotation(-90)`, and puts a note in the right margin of the
first page:

```java
List<PDFobj> objects = pdf.read(new FileInputStream("report.pdf"));
Page page = new Page(pdf, pdf.getPageObjects(objects).get(0));
TextAnnotation note = new TextAnnotation();
note.setLocation(page.getWidth() - 48f, 160f);
note.setSize(24f, 24f);
note.setTitle("Reviewer");
note.setContents("Please check the dates in the milestones table.");
note.drawOn(page);
page.complete(objects);
pdf.addObjects(objects);
pdf.complete();
```

Notes, shapes and links join the annotations the page already has, from
9.2.5; before, they were left out without a word. Text needs its font added
to the page first, with `addResource`.

## Merging documents

`merge` adds all the pages of a document that was read after the pages of a PDF,
in their order. A PDF can merge several documents and draw pages of its own
before, between and after them; Example_49 puts a cover page in front of three
documents:

```java
PDF pdf = new PDF(new BufferedOutputStream(new FileOutputStream("merged.pdf")));
Page cover = new Page(pdf, Letter.PORTRAIT);
// ... draw the cover page
pdf.merge(pdf.read(new FileInputStream("report.pdf")));
pdf.merge(pdf.read(new FileInputStream("terms.pdf")));
pdf.complete();
```

The merged pages keep their content, fonts, images, annotations and links, and
the pages that inherit their size, rotation or resources from the page tree of
their document get them written on the page. What belongs to the whole
document is left out: its bookmarks, form fields, tagging, named destinations
and optional content settings, so a link to a named destination no longer
leads anywhere. An encrypted document is merged once `read` has decrypted it
with its password, and an encrypted PDF encrypts the pages it merges. A PDF/UA
or PDF/A document cannot merge pages, which were not made for its compliance,
and `merge` cannot be combined with `addObjects`, which rewrites one document.
The objects that the pages use are written when `merge` is called, so the list
that `read` returned is not needed afterwards. The method is `Merge` in C# and
Go, where it returns an `error`, and `merge` in Swift, where it throws.

`read` decodes the cross-reference and object streams of a PDF as it reads, and
leaves every other stream, such as an image or the content of a page, to be
decoded the first time `getData` asks for it, so that reading a PDF of large
images takes the memory of none of them. `getData` keeps what it decoded in the
object, so its first call changes the object: call it from one thread at a time
for the same object. All the streams of one PDF may decode to 256 MiB together,
a budget the objects that one `read` returns share. A cross-reference or an
object stream past it is an error of `read`, as the PDF cannot be read without
its objects; any other stream past it, or one that cannot be decoded, has no
data: `getData` returns null, nil in Go, and an empty array in Swift.

## Splitting documents

`merge` with page numbers adds the listed pages of a document that was read,
counted from 1, in the order they are listed. A document is split by merging
each part of it into a PDF of its own, as the objects that `read` returned can
be merged into any number of PDFs. Example_49 writes each page of a document to
a PDF of its own, and all of its pages in reverse order to one more:

```java
List<PDFobj> objects = new PDF().read(new FileInputStream("report.pdf"));

PDF summary = new PDF(new BufferedOutputStream(new FileOutputStream("summary.pdf")));
summary.merge(objects, 1, 2);
summary.complete();

PDF appendix = new PDF(new BufferedOutputStream(new FileOutputStream("appendix.pdf")));
appendix.merge(objects, 3, 4, 5);
appendix.complete();
```

The listed pages are merged as `merge` merges a whole document, and a link to a
page that is not in the same PDF leads nowhere. A page number that the document
does not have, or one that is listed twice, is refused. The method is
`Merge(objects, params int[] pageNumbers)` in C#, `MergePages(objects,
pageNumbers...)` in Go and `merge(objects, pageNumbers)` with an array in Swift.

## Untrusted input

The libraries read PDFs, images and fonts that can come from anywhere, so the
sizes in them are checked before they are used, in the four ports. A stream of
a PDF, a font stream, or the samples of a PNG, BMP or WebP image may decode to
at most 256 MiB, and a larger one fails with an error instead of taking the
memory: a few kilobytes of Flate, LZW or RunLength data can decode to
gigabytes. The size, bit depth, color type and palette of a PNG or BMP image,
and the size of a WebP image, are checked before any buffer is allocated for the image, a PNG chunk is read
as far as the file has it, so a length that the file does not have fails at
its end, and the rows of a PNG image are decoded up to the size of the image.
A PDF that the libraries write can be up to 9,999,999,999 bytes long, the
largest offset that an entry of a cross-reference table holds; a larger one
fails with an error.

## Mistakes that are refused

PDFjet does not write a broken PDF when a program uses the API the wrong way.
The call that finds the mistake fails with a message that names it, and
`complete()` then refuses to finish the document, even when the program caught
the exception and carried on. These mistakes are refused:

- a coordinate, size or width that is NaN, infinite, or 2^31 or more;
- a dash pattern that is not an array of non-negative numbers, not all zero,
  followed by a phase, such as `"[3 3] 0"`, and a negative pen width;
- a `restoreGraphicsState` without its `saveGraphicsState`, an `addEMC` without
  its `addBDC` or `addArtifactBMC`, and a page that ends with one still open;
- drawing on a page after the next page was created or the PDF was completed,
  adding a page twice, after `complete()` or to another PDF, calling
  `complete()` twice, and completing a PDF that has no pages;
- a font, image, stamp, optional content group, embedded file or bookmark page
  that belongs to another PDF, a stamp drawn before its own `complete()`, and
  stamp text without a font or a text, or in a core or CJK font;
- `setEncryption` or `setCompliance` after a font, an image or a page was added;
- a page smaller than 3 or larger than 14,400 points, the limits of the PDF
  specification.

Characters that XML does not allow are left out of the XMP metadata, and an
image, stamp or container scaled to nothing draws nothing.

Java throws an `IllegalArgumentException` for a bad value and an
`IllegalStateException` for a call at the wrong time; C# throws an
`ArgumentException` and an `InvalidOperationException`. Go and Swift record the
first mistake and carry on, leaving out what they can, and `Complete` returns
the mistake as an error, or `complete()` throws it; a Go function that already
returns an error, or a Swift function that already throws, reports it at once
as well.

## Port differences

Public setters return the object they were called on, so calls can be chained.
The `Drawable` interface declares `drawOn` and `setLocation` in all four ports.
Java, C# and Swift let each class return its own type from `setLocation`. Go
does not: a Go type only satisfies an interface with an exact signature match,
so in Go the `SetLocation` of a `Drawable` type returns `Drawable`, and in a
chain of setter calls it goes last, right before `DrawOn`:

```go
image.ScaleBy(0.5).SetLocation(50.0, 50.0).DrawOn(page)
```

`DrawOn` returns the x and y coordinates of the bottom right corner of the
component, as a `float[]` in Java and C#, a `[Float]` in Swift and a
`[2]float32` in Go. `DonutChart.setLocation` sets the top left corner of the
chart, its title above the circle when it has one, and `drawOn` returns the
bottom right corner of all it draws: the title, the circle, and the leader
lines and labels or the legend.

`Bidi.reorderVisually(str, from, to)` counts `from` and `to` in the units that
each language indexes its strings with: UTF-16 code units in Java and C#, as
`length` and `substring` do, bytes in Go (`ReorderVisuallyPart`), as `len` and
slicing do, and Unicode scalars in Swift, where a `String` has no integer
indexes, as its `unicodeScalars` view does.

Where Java and C# throw an `Exception` with a message, Swift throws a
`PDFjetError`, whose `message` and `description` are that message, and Go
returns an `error`, or panics where the function returns none. `drawOn` throws
in Java and C# and panics in Go, but not in Swift, so the Swift `Barcode`
initializer checks what the other ports check in `drawOn`, Code 39 text and
the barcode type, and throws the same messages from `init`. A mistake that
would break the PDF is reported through `Complete` in Go and `complete()` in
Swift; see "Mistakes that are refused".

`Permissions` takes typed `UserAccess` values in the four ports. C# has a
`[Flags]` enum, Go a `UserAccess` bit set and Swift an `OptionSet`, and the
values are combined with `|`. A Java enum is not a set of flags, so Java
`grant` and `revoke` take a list of values and `getAccess` and `setAccess` a
`Set<UserAccess>`, as Example_47 shows. In all four ports the values are the
permission bits of the standard (`getValue()` in Java and Swift), `getAccess`
holds the `/P` entry of the encryption dictionary without its reserved bits,
the constructor from an int (Go `NewPermissionsFromInt`) keeps the permission
bits of a `/P` value, and `UserAccess.isSetIn(access)` (Go `IsSetIn`, C#
`HasFlag`) asks whether one permission is in it.

### Names, overloads and constructors

The Java name is the reference. C# and Go use its PascalCase form
(`setLocation`, `SetLocation`), Swift the same camelCase name with unlabelled
arguments. Coordinates and sizes are `float` in Java and C#, `Float` in Swift
and `float32` in Go, with no `double` overloads: a Java or C# caller writes
`50f` or casts a `double`. Swift has one form with default arguments where Java
has a shorter overload,
and Go, which cannot overload, gives the other form a suffix:
`SetTextColorRGB` for `setTextColor(float[])`, `DrawStringUsingFontSize` and
`DrawStringUsingSpacing` for the `drawString` overloads, `StringWidthUsingFallbackFont` for `stringWidth` with a fallback font,
`MergePages`
for `merge` with page numbers, `SetTableRows` for the `BigTable.setTableData`
that takes a header and rows, and
`AddCoreFontResource`, `AddFontResource` and `AddImageResource` for the
`addResource` overloads of `Page` and `PDFobj`. Every color setter takes an
`int` like `Color.blue` or the red, green and blue components from 0 to 1 as a
`float[]` (`[Float]` in Swift, `[3]float32` in Go, with the `RGB` suffix).

Constructors are `New<Type>` functions in Go, again with a suffix for an
overload: `NewBookmarkAt`, `NewEmbeddedFileAtPath`, `NewImageForObjects`, `NewPageDetached` for
`Page.DETACHED`, `NewTableFromFile`, and `NewFont`,
`NewFontFromFile`, `NewCoreFont`, `NewCJKFont` and `NewFontForObjects`
for the overloads of the `Font` constructor, and
`NewEmptyCell(font)` and `NewEmptyTextLine(font)` for `Cell(font)` and
`TextLine(font)`. Where the other ports have an overload with fewer
arguments, Go has the full form only:
`NewLine`, `NewRect` and `NewPoint` with their
coordinates, `NewParagraph()`,
`Table.SetTableData(data, headerRows)`, `Page.AddBDC` with the language, and
`Font.GetAscent`, `GetDescent`, `GetBodyHeight`, `GetUnderlinePosition` and
`GetUnderlineThickness` with the font size.
The `PDF` constructors are `NewPDF(writer)`, `NewPDFFile(path)`, which opens
the file and returns an error when it cannot, and `NewPDFReader()` for the
`PDF()` of the other ports that only reads documents; `Complete` returns the
first error writing the document, where the other ports throw it.
`content.GetFromReader` is `Content.getFromStream`, and Go's `PDF.Read` and
`ReadWithPassword` take the whole PDF as a `[]byte` where the other ports read
it from a stream. Java's `Encryption` is in `com.pdfjet`, next to `PDF`, so the
two share their package-private members; `Passwords`, `Permissions` and
`UserAccess` are in `com.pdfjet.encryption`.

### Floating point on ARM

The four ports compute the same results on x86-64 and on ARM, AWS Graviton
and Apple Silicon among them, as they all use the same 32- and 64-bit IEEE
754 arithmetic. One thing stood in the way, in Go alone: the Go
specification lets the compiler fuse `x*y + z` into one fused multiply-add,
which rounds once instead of twice, and Go's arm64 compiler does. A result
could then differ from x86-64's and the other ports' in its last bit, and,
at a boundary, a line of text break at another word. Java never fuses of
itself, and C# and Swift do not by default.

So in the Go port every float multiplication, and every division by a
constant, which the compiler makes a multiplication, is wrapped in a
conversion to its own type, which the specification says rounds it and
stops the fusing:

```go
width := float32(fontSize*scale) + padding // not fontSize*scale + padding
```

The conversion looks redundant, and an IDE may offer to remove it; it must
stay. Each file that has them says so at its top. `check-no-fma.sh`, run by
the Build workflow, has the compiler print the arm64 code of the Go port and
fails, naming the file and the line, if a fused multiply-add appears in it;
it needs no ARM computer. Go's own `math` package is still fused on arm64;
PDFjet uses it for arcs, ellipses and SVG alone, where a last bit changes no
line or page. The rule since 5 October 2026: in the Go port, write a float
multiplication as `float32(a*b)`, or `float64(a*b)`.

### Constants and fields in Go

Java, C# and Swift keep constants in classes; Go keeps them in packages:
`color.Blue` for `Color.blue`, `shape.Circle` for `Shape.CIRCLE`,
`structelem.P` for `StructElem.P`, `border.Top`, `compliance.PDF_UA_1`,
`direction`, `scriptposition`, `capstyle`, `joinstyle`, `pagelayout`, `pagemode`,
`pathoperator`, `mark`, `errorcorrectionlevel` and the font families
(`IBMPlexSans.Regular`). The constants of a package have its type, as
`alignment.Alignment` and `pathoperator.PathOperator`, so a plain `int` or
`string` variable does not compile where one is expected. The standard fonts are
functions, `corefont.Courier()`, where the other ports have
`CoreFont.COURIER`. The page sizes are functions too, `letter.Portrait()` for
`Letter.PORTRAIT`, because a caller can assign to a Go package variable. In all
four ports a page size is a `PageSize` that cannot be changed, with `getWidth`
and `getHeight`; Go's is `pagesize.PageSize`, made with `pagesize.NewPageSize`
for a size that has no package. Fields are private in every port;
`Paragraph` and `Title` have the getters an example needs (`getX1`,
`getPrefix`). `Permissions` prints through `String()` in Go and `description`
in Swift where Java and C# have `toString`.

Two conventions hold in every port. A rotation is `setRotation(degrees)` and a
positive angle turns clockwise, as on a screen, because y grows downward on a
PDFjet page; a negative angle turns counterclockwise. That holds for shapes,
images, pages, text (`setTextRotation`) and arcs (`Arc.setStartAngle` and
`setSweep`) alike.
A spacing setter that takes points is a gap, added to the space the text
already takes, and one that takes a multiple of the line is a spacing
(`setLineSpacing`, `TextColumn.setParagraphSpacing`). A TextFrame has no gap:
its lines are on a grid of its main text, one empty line between paragraphs,
so that frames side by side line up.
