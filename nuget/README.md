# PDFjet

Fast, dependency-free PDF generation for .NET, and the same API in Java, Go
and Swift.

- **Accessible and archival PDFs in one setting:** PDF/UA-1 and PDF/A-1a,
  1b, 2a, 2b, 3a and 3b.
- **Text in Latin, Greek, Cyrillic, Chinese, Japanese, Korean, Arabic,
  Persian, Hebrew and Thai.** (The fonts of the scripts but the European
  ones: `PDFjet.Fonts.World`.) TrueType and OpenType fonts (.ttf and .otf),
  embedded as subsets of the glyphs a document draws.
- **Layout:** tables that break across pages and repeat their headers,
  BigTable for tables of any length, text blocks, charts, Markdown to PDF.
- **Barcodes:** EAN-13, UPC-A, Code 39, Code 128, QR, Data Matrix and
  PDF417.
- **Images:** PNG, JPEG, BMP and WebP, and SVG drawn as vector graphics.
- **Existing PDFs:** read, merged and split; AES-256 encryption with
  passwords and permissions.
- **Fast:** a 500-page document with an embedded font in under 100 ms.
- **Hardened:** everything that reads untrusted input, PDFs, images and
  fonts, is fuzzed.

For .NET 8 and later, and .NET Framework 4.8.

> **PDFjet includes every European language (Latin, Greek, Cyrillic). For
> other scripts, add one package,
> [PDFjet.Fonts.World](https://www.nuget.org/packages/PDFjet.Fonts.World):**
> `dotnet add package PDFjet.Fonts.World`, the same version as PDFjet, for
> Chinese, Japanese, Korean, Arabic, Hebrew and Thai. Without it,
> `IBMPlexSansJP`, `IBMPlexSansArabic` and the other constants of those
> fonts throw an error that names that package.
>
> **No system fonts are needed,** so the output is the same on a laptop, a
> server and in a Docker container, even a slim image with no fonts
> installed.

## Hello, World

```csharp
using System.IO;
using PDFjet.NET;

var pdf = new PDF(new BufferedStream(new FileStream("hello.pdf", FileMode.Create)));
var font = new Font(pdf, CoreFont.HELVETICA).SetSize(18f);
var page = new Page(pdf, Letter.PORTRAIT);
new TextLine(font, "Hello, World!").SetLocation(50f, 100f).DrawOn(page);
pdf.Complete();
```

The standard fonts Helvetica, Times and Courier are drawn in Arimo, Tinos and
Cousine, and Symbol and ZapfDingbats in PDFjetSymbols, embedded in the
document. The `PDFjet.dll` of this package carries the four, and IBM Plex Sans and Serif and Cascadia Mono, for Latin, Greek and Cyrillic, under the SIL Open Font
License, with their licenses in the package: their constants, such as
`IBMPlexSans.Regular`, work out of the box, with nothing else to download.
The fonts of the other scripts, IBM Plex Sans JP, KR, SC and TC and IBM
Plex Sans Arabic, Hebrew and Thai, about 41 MB, are in the package
`PDFjet.Fonts.World`, which PDFjet finds on its own when your project has
it. Only the glyphs a document draws
are embedded in it. Any other .ttf or .otf font is read by its path.

The fonts make its `PDFjet.dll` larger, about 11 MB, and the package about
14 MB, as it has one for .NET 8 and one for .NET Framework 4.8. Want a much
smaller DLL? The `PDFjet.dll` of the
[releases on GitHub](https://github.com/edragoev1/pdfjet/releases) is
about 4 MB, with Arimo, Tinos, Cousine and PDFjetSymbols: it reads the other fonts from the folder `resources/fonts`, which its
package has as files; keep that folder next to your program, or only the
fonts you use.

## More

- [The repository](https://github.com/edragoev1/pdfjet), with 50 examples
- [The documentation](https://edragoev1.github.io/pdfjet/)
- [The changelog](https://github.com/edragoev1/pdfjet/blob/main/CHANGELOG.md)
