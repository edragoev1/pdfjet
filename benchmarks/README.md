# Benchmarks

PDFjet for Java measured on its own, run after run, to track its progress, with
the programs, the method and the results that `pdfjet-benchmarks.html` quotes.

| File | What it is |
|---|---|
| `TextBench.java` | A multilingual document: pages of 60 lines of Latin, Greek and Cyrillic text |
| `BigTableBench.java` | Example_24: a 2,546-page table from a 124,716-row CSV file |
| `run.sh` | Builds PDFjet from this checkout and the benchmarks, runs them and writes `build/results-<date>-<time>.log` |
| `results/` | The logs of the runs; the figures below are from `2026-09-18-e662e6bc.log` |
| `ports/` | The four ports of PDFjet on the text document; see `ports/README.md` |
| `table/` | `Table` in the four ports; see `table/README.md` |

## Running

```
benchmarks/run.sh              # both benchmarks, a few minutes
benchmarks/run.sh text         # the text document only
benchmarks/run.sh table        # Example_24 only
benchmarks/run.sh all --quick  # a short run that checks that everything works
TABLE_CONFIGS="jet jet-table" benchmarks/run.sh table   # some of the table configurations
```

It needs a JDK (21 was used) and GNU time, and mutool for the checks of the
sample files. The table benchmark needs the full data file of Example_24,
`Electric_Vehicle_Population_Data.csv`, 124,716 rows and 30 MB, which is not in
the repository: `run.sh` reads it from `../pdfjet-test/`, the folder
`pdfjet-test` next to this checkout, or from the path in `EV_CSV`, as in
`EV_CSV=/path/to/Electric_Vehicle_Population_Data.csv benchmarks/run.sh table`.
The quick run draws `resources/data/Electric_Vehicle_Population_10_Pages.csv`
instead. The programs are compiled against the PDFjet classes of this
checkout and nothing else. Nothing else should run on the machine meanwhile.
Each run writes its own `build/results-<date>-<time>.log`, and `build/` is not
tracked.

The text document has two configurations: `jet-plex`, with IBM Plex Sans
(`IBMPlexSans-Regular.otf`), and `jet-serif`, with IBM Plex Serif
(`IBMPlexSerif-Regular.otf`), both embedded as subsets from 9.0.5, from
their `.ttf` files up to 9.1.7; the runs before 9.0.5 used the `.otf.stream`
and `.ttf.stream` files. Up to 9.1.5 the second
was `jet-noto`, with Noto Sans (`NotoSans-Regular.ttf`), which PDFjet does not
come with from 9.1.7: the results below with Noto Sans were measured
with it. During the work on 9.1.7, `jet-serif` drew Source Serif 4, which
PDFjet does not carry from 9.1.7 either; the text benchmark now uses IBM Plex
Serif, and the figures published below are left as they were measured. The
table has four:

| Configuration | What it draws with |
|---|---|
| `jet` | Example_24 as it is, with `BigTable` |
| `jet-table` | `Table`, the same 9 columns built as `Cell` objects |
| `jet-page` | `Page`, through a driver that follows `BigTable` step by step, every page kept until the footers are drawn |
| `jet-page-stream` | `Page`, through the same driver, each page written when the next one starts |

## Before a release

Example_24, the 2,546-page table, is run in the four ports before each
release and compared with the figures below, so that a release is not
slower than the one before it without anyone knowing: the per-character
tests of 9.0.3 to 9.0.5 made it 37% slower in Go, unseen until 15 October
2026. A port more than 5% slower is looked into before the release.

Example_24 draws the 10-page sample unless it is given the full data file as
its first argument:

```
EV=../pdfjet-test/Electric_Vehicle_Population_Data.csv
TABLE_CONFIGS=jet benchmarks/run.sh table     # Java: the median of 7 runs
dotnet build PDFjet.csproj -c release && dotnet build examples/Example_24/Example_24.csproj -c release
dotnet examples/Example_24/bin/release/net8.0/Example_24.dll $EV   # C#: 7 times, the median
swift build -c release --product Example_24
$(swift build -c release --show-bin-path)/Example_24 $EV           # Swift: 7 times, the median
go run ./src/examples/example24 $EV                                # Go: 7 times, the median
```

Each prints the time of the document in milliseconds; the PDF is checked
too: 2,546 pages, the last footer "Page 2546 of 2546". The figures of
31 December 2026, for the tag v9.3.1 and main at 06b28d44c, before 9.3.3
(SVG, WebP, the standard fonts embedded), on the same machine with nothing
else running, the two alternated run by run, 7 runs of each, the median,
each port's own time:

| Port | v9.3.1 | 9.3.3 | |
|---|---|---|---|
| Go | 919 ms | 913 ms | -0.7% |
| Java | 1,544 ms | 1,535 ms | -0.6% |
| C# | 2,222 ms | 2,233 ms | +0.5% |
| Swift | 2,279 ms | 2,254 ms | -1.1% |

Every port within the 5%, both PDFs 2,546 pages. The first PDF of a fresh
process, below, the median of 5 processes, v9.3.1 and then 9.3.3: Java 45.4
and 45.6 ms, C# 47.1 and 46.9, Swift 3.2 and 3.1, Go 1.2 and 1.3.

The figures of
23 December 2026, for the tags v9.2.9 and v9.3.1 (object streams for the
structure elements, Markdown's lists and quotes over pages), on the same
machine with nothing else running, the two alternated run by run, 7 runs
of each, the median, each port's own time:

| Port | v9.2.9 | 9.3.1 | |
|---|---|---|---|
| Go | 920 ms | 921 ms | +0.1% |
| Java | 1,532 ms | 1,534 ms | +0.1% |
| C# | 2,226 ms | 2,220 ms | -0.3% |
| Swift | 2,289 ms | 2,295 ms | +0.3% |

Every port within the 5%, every PDF 2,546 pages, the last footer "Page
2546 of 2546". Example_24 is untagged, so the object streams, which are
for the structure elements of a tagged PDF, do not change its file.

The figures of
15 December 2026, before 9.2.9, for main at bf8790810 (rvrn in the
instances of variable fonts, the SBOM, a page added twice added once) and
v9.2.7 from its tag, on the same machine with nothing else running, the two
alternated run by run, 7 runs of each, the median; Java is Example_24's own
time:

| Port | v9.2.7 | 9.2.9 | |
|---|---|---|---|
| Go | 910 ms | 917 ms | +0.8% |
| Java | 1,556 ms | 1,554 ms | -0.1% |
| C# | 2,229 ms | 2,269 ms | +1.8% |
| Swift | 2,309 ms | 2,319 ms | +0.4% |

Every port within the 5%, both PDFs 2,546 pages, the last footer "Page
2546 of 2546". C#'s v9.2.7 runs spread from 2,151 to 2,281 ms, main's
from 2,253 to 2,288.

The figures of
12 December 2026, before 9.2.7, for main at 32bb455b5 (ImageData; BigTable
draws a column's text through textX, which centers a CENTER column) and
v9.2.6 from its tag, on the same machine with nothing else running, the two
alternated run by run, 7 runs of each, the median; Java is Example_24's own
time, as below:

| Port | v9.2.6 | 9.2.7 | |
|---|---|---|---|
| Go | 919 ms | 925 ms | +0.7% |
| Java | 1,550 ms | 1,551 ms | +0.1% |
| C# | 2,235 ms | 2,263 ms | +1.3% |
| Swift | 2,281 ms | 2,328 ms | +2.1% |

Every port within the 5%, main's PDF 2,546 pages, the last footer "Page
2546 of 2546".

The figures of
12 December 2026, the day of 9.2.5, for main at 41663cfb1 (the TextFrame
grid redesigned) and v9.2.3 from its tag, on the same machine with nothing
else running, the two alternated run by run, 7 runs of each, the median.
Java here is Example_24 itself, its own time, not BigTableBench as on 11
December, so its figures are not those of the table below:

| Port | v9.2.3 | 9.2.5 | |
|---|---|---|---|
| Go | 891 ms | 922 ms | +3.5% |
| Java | 1,534 ms | 1,534 ms | 0.0% |
| C# | 2,142 ms | 2,226 ms | +3.9% |
| Swift | 2,233 ms | 2,293 ms | +2.7% |

Every port within the 5%, both PDFs 2,546 pages. Go's figure was looked
into: 15 runs of each, alternated, gave v9.2.3 899 ms, 1a5871318 910 ms and
main 923 ms, +2.7%, steady (main's fastest 913, v9.2.3's slowest 913). Its
PDF is the same size to the byte, and main takes less memory (14.4 MB peak
against 15.6 MB, 155 collections against 163). In the CPU profiles no
function is slower in its own code; the time is in splitDelimitedRecord,
which reads the CSV fields and is the same as in v9.2.3, and which takes
the same time in both on its own (a benchmark of it alone, 25.4 to 26.5 ms
in each). A layout effect of a binary 47 KB larger (the ligatures, the
variable fonts, CFF2, the SVG gradients), not a change of the code, and not
looked into further. Example_17, the 712 pages of TextFrame text, against
f0a52ea79, just before the grid was redesigned, the median of 5: Go 424
to 427 ms (+0.7%), Java 998 to 1,016 ms (+1.8%), wall time.

The figures of
11 December 2026, before 9.2.5, for main at 1a5871318 and v9.2.3 from its
tag, run the same hour on the same machine with nothing else running, the
two alternated run by run, 7 runs of each, the median (Java: the median of
3 rounds, each the median of 7 runs):

| Port | v9.2.3 | 9.2.5 | |
|---|---|---|---|
| Go | 883 ms | 891 ms | +0.9% |
| Java | 1,227 ms | 1,220 ms | −0.6% |
| C# | 2,140 ms | 2,175 ms | +1.6% |
| Swift | 2,217 ms | 2,277 ms | +2.7% |

Every port within the 5%, every PDF 2,546 pages and the same size as
9.2.3's to the byte (Go 11,656,054, Java 12,098,282, C# 11,373,637, Swift
13,475,838). Swift's 2.7% is steady (v9.2.3's slowest run 2,247 ms, main's
fastest 2,274), within the rule and not looked into further. Example_24
draws with no ligatures, which are off by default.

The figures of
7 December 2026, before 9.2.3, for main at 9f0a0dba7 and v9.2.1 from its
tag, run the same hour on the same machine with nothing else running, the
two alternated run by run, 7 runs of each, the median:

| Port | v9.2.1 | 9.2.3 | |
|---|---|---|---|
| Go | 955 ms | 981 ms | +2.7% |
| Java | 1,666 ms | 1,662 ms | −0.2% |
| C# | 2,343 ms | 2,351 ms | +0.3% |
| Swift | 2,400 ms | 2,393 ms | −0.3% |

Every port within the 5%, every PDF 2,546 pages, 4 bytes smaller than
9.2.1's (the Producer without its v). Go's 2.7% is steady (v9.2.1's
slowest run 977 ms, main's fastest 971), within the rule and not looked
into further. Example_24 draws the full file untagged, so the smaller
tagged tables of 9.2.3, after these runs, do not change its time.

The figures of
23 November 2026, for 9.2.1 at 8f38d79bd and v9.1.9 from its tag, run the
same hour on the machine of the results below with nothing else running,
the two alternated run by run (Java: the median of 7 runs of each in turn):

| Port | v9.1.9 | 9.2.1 | |
|---|---|---|---|
| Go | 891 ms | 905 ms | +1.6% |
| Java | 1,229 ms | 1,220 ms | −0.7% |
| C# | 2,135 ms | 2,170 ms | +1.6% |
| Swift | 2,236 ms | 2,292 ms | +2.5% |

Every port within the 5%. Swift's 2.5% is steady (9.1.9's slowest run
2,241 ms, 9.2.1's fastest 2,268), within the rule and not looked into
further; the PDF is the same, 12,098,286 bytes in Java. The figures of
28 October 2026, for 9.1.5 at 53565d6f0 and v9.1.1 from its tag: Go 918 and
896 ms, Java 1,270 and 1,691, C# 2,244 and 2,273, Swift 2,309 and 2,624
(Java faster by its compression at level 5, 26 October 2026, for a PDF
6.5% larger; Swift by the ToUnicode map of f511f9768).

The figures of another machine are not compared with these: the release
before is run on it as well, from its tag in a worktree.

Example_24 runs warm, so it cannot see what the first PDF of a process costs,
which a command-line tool, a serverless function or a server just started pays
each time. That is the second check before a release: the first PDF of a fresh
process, in the four ports, with the programs of `benchmarks/common`
(CommonBench cold invoice in Java; FirstPdf in C#, Go and Swift), the median of
5 processes. The figures of 15 October 2026, after the change of 9.1.1 (new
PDF() 55 ms in Java before it):

| Port | First PDF |
|---|---|
| Java, a one-page invoice | 44 ms |
| C# | 39 ms |
| Swift | 3 ms |
| Go | 1.5 ms |

The figures of 28 October 2026, for 9.1.5 at 53565d6f0: Java 47.7 ms, C#
39.6, Swift 3.3, Go 1.7. Java's v9.1.1, built from its tag and run in turn
with 9.1.5 the same hour, took 47.4 and 47.6 ms to 9.1.5's 47.7 and 47.9:
the same, a JVM that starts more slowly on that day than on 15 October,
not a change of PDFjet.

## Method

- Each configuration runs in its own JVM: 2 warm-up runs and 7 measured runs,
  or 3 measured runs and no warm-up when a run takes more than 5 seconds. The
  median is reported.
- Allocations are the bytes the thread allocated per document
  (`ThreadMXBean.getCurrentThreadAllocatedBytes`).
- The text document is written to memory with `-Xmx4g`, one `drawString` call
  per line; the table is written through an 8 MB buffer, as Example_24 writes
  it, to a stream that only counts the bytes, with `-Xmx8g`.
- First run: a new JVM, timed from the start of `main`.
- Peak memory: the largest resident size, from `/usr/bin/time`, of a new JVM
  at its defaults writing one document, the median of 3 runs. It includes the
  JVM itself.
- Smallest heap (the table only): the smallest of `-Xmx` 32 MB to 8,192 MB, in
  steps of a factor of two, with which the document is finished.
- `jet-table` builds the same 9 columns as `Cell` objects with the widths the
  driver measures, the header row repeated on every page, alternate rows shaded
  and a rule above each row. It draws no vertical rules, which `BigTable` draws,
  and it holds every cell of the file. It produces the same 2,546 pages as
  `BigTable`.
- `jet-page` draws on `Page` through a driver that follows `BigTable` step by
  step: two passes over the file, column widths measured from every field with
  the header font, the same row pitch (from PDFjet's metrics of IBM Plex Sans),
  shading, lines, headers and footers. Like `BigTable`, it keeps every page
  until the footers are drawn at the end.
- `jet-page-stream` takes the number of pages from the first pass and draws
  each footer with its page, so that each page is added to the PDF as it is
  created and written when the next one starts.
- The sample files are checked for their page count, their text (with mutool)
  and the last footer.

## Results, 18 September 2026

AMD Ryzen 5 5600G, 12 threads, Linux, OpenJDK 21.0.12.1. Both benchmarks ran
at e662e6bc, the v9.0.1 release, in one run with nothing else running:
`results/2026-09-18-e662e6bc.log`. The logs of earlier runs also hold lines of
configurations that the benchmarks no longer run.

e662e6bc keeps the whole font in every `.otf.stream` and the GPOS marks of
every stream font, read the first time a mark is drawn, and looks at a string
once, rather than four times, to tell if it needs shaping. Against 68669ad1
(`results/2026-09-17-68669ad1.log`, a freshly rebooted machine): the text
document 54 against 54 ms and 94 against 92 ms for a first document, `BigTable`
1,635 against 1,619 ms and `Table` 3,422 against 3,435, with the same files and
the same allocations. All of it is within the noise of the runs; the fonts
cost nothing at run time.

### The text document, 500 pages

| Configuration | Time | File | Allocated | Peak memory |
|---|---:|---:|---:|---:|
| IBM Plex Sans | 54 ms | 533,287 bytes | 25 MB | 80 MB |
| Noto Sans | 59 ms | 804,928 bytes | 29 MB | 81 MB |

| Time by length | 50 pages | 100 pages | 200 pages | 500 pages |
|---|---:|---:|---:|---:|
| IBM Plex Sans | 8 ms | 13 ms | 25 ms | 54 ms |
| Noto Sans | 12 ms | 17 ms | 27 ms | 59 ms |

First document in a new JVM, 20 pages: 94 ms with IBM Plex Sans and 98 ms with
Noto Sans. The PDFjet jar is 402,651 bytes and needs nothing else.

The files are 6% smaller and the time 5 ms shorter than at 4ee4e7cb (59 ms and
567,688 bytes with IBM Plex Sans), as d2f5d4cb writes a color or a font only
when it changes.

### Example_24, 2,546 pages

| Configuration | Time | First run | Allocated | Peak memory | Smallest heap | File | Code |
|---|---:|---:|---:|---:|---:|---:|---:|
| `BigTable` | 1,635 ms | 1,969 ms | 670 MB | 386 MB | 32 MB | 11.7 MB | 17 |
| `Table` | 3,422 ms | 4,198 ms | 1,491 MB | 1,097 MB | 512 MB | 21.2 MB | 153 |
| `Page` | 1,597 ms | 1,943 ms | 628 MB | 465 MB | 128 MB | 11.5 MB | |
| `Page`, page by page | 1,567 ms | 1,907 ms | 628 MB | 371 MB | 32 MB | 11.5 MB | |

Code is the lines of program that draw the table, without the blank lines and
the comments. All four files have 2,546 pages and end with "Page 2546 of 2546".
Pages 1, 1273 and 2546 drawn on `Page`, kept or page by page, render the same
as `BigTable`'s at 72 dpi, pixel for pixel.

- The files are smaller than before: d2f5d4cb writes a color, a pen width or a
  font only when it changes and fills a rectangle with one `re` operator, which
  took `Page` from 12.6 to 11.5 MB, and 7dbfee5d fills the shaded rows of
  `BigTable` with one `re` too, which took it from 12.3 MB at 3ebd321b to 12.1
  at d2f5d4cb and 11.7 now.
- `BigTable` is within 2.4% of the same drawing on `Page`, 1,635 against 1,597
  ms. At d2f5d4cb `Page` was 5% faster, 1,584 against 1,671 ms, and wrote 11.5
  MB against 12.1: the driver filled each shaded row with `fillRect`, one `re`,
  where `BigTable` filled it with a path of four operators. `BigTable` still
  allocates more than `Page`, 670 against 632 MB, as it reads the quoted fields
  of its file as RFC 4180 does, which the driver does not.
- `Table` is 2.1 times slower than `BigTable` on the same data, allocates 2.2
  times as much, needs 16 times the heap and writes 81% more. It is the API to
  reach for when the rows are already in memory and the table is not enormous;
  `BigTable` is the one for a file this size. Until d2f5d4cb it wrote 25.2 MB:
  `Cell` set the brush and the pen for every cell, wrote the font and the pen
  width again for every cell, and filled each shaded cell with a path of four
  operators. A page now writes a color, a width or a font only when it changes
  and fills a rectangle with one `re`, which also took `Table` from 5,099 to
  3,672 ms and from a 1,024 MB heap to 512. 8db803f0 keeps the three colors of
  a `Cell` as packed 0xRRGGBB ints rather than arrays of three floats, which
  took `Table` from 1,821 to 1,718 MB allocated, from a 1,330 to a 1,252 MB
  peak and from 3,607 to 3,536 ms, with the same file. 68669ad1 measures the
  text of a cell without copying it and packs the six flags of a `Cell` into
  one int, which took it from 1,718 to 1,491 MB allocated, from a 1,252 to a
  1,098 MB peak and from 3,536 to 3,435 ms; and 660ab679 strokes the visible
  sides of a cell as one path, and writes nothing for a cell with no border,
  which took the file from 21,179,889 to 21,163,276 bytes.
- Memory depends on keeping the pages. A page that has not been added to the
  PDF holds its content uncompressed, 31,338 bytes a page, or 79.8 MB for the
  2,546 pages against 10.7 MB compressed, so keeping them all costs a 128 MB
  heap on `Page`; it was 38,307 bytes a page and a 256 MB heap before d2f5d4cb.
  `BigTable` counts its pages in the pass that measures the columns, draws each
  footer when its page is finished and writes the page out, so it needs 32 MB
  and peaks at 388 MB. Drawn page by page, `Page` also finishes in 32 MB.

## Earlier runs

Of the same programs: 8db803f0, which keeps the colors of a `Cell` as packed
RGB values, where the text document took 53 ms, `BigTable` 1,603 ms and 671 MB
and `Table` 3,536 ms, 1,718 MB and a 1,252 MB peak
(`results/2026-09-17-8db803f0.log`); 7dbfee5d, which fills the shaded rows of
a `BigTable` with one `re`, where `BigTable` took 1,599 ms and 674 MB and
`Table` 3,607 ms and 1,821 MB (`results/2026-09-16-7dbfee5d-text.log` and
`results/2026-09-16-7dbfee5d-table.log`); d2f5d4cb, where `BigTable` took 1,671
ms and 778 MB and wrote 12.1 MB, and `Table` 3,672 ms
(`results/2026-09-16-d2f5d4cb.log`, whose text figures are not quoted, as the
machine had not been rebooted); 3ebd321b, where `BigTable` took 1,703 ms and
761 MB, `Page` 1,800 ms and 815 MB in a 256 MB heap, and `Table` 5,099 ms and
2,255 MB in a 1,024 MB heap and wrote 25.2 MB
(`results/2026-09-16-3ebd321b-table.log`); 542b3dbf, the first run of `Table`,
at 5,038 ms (`results/2026-09-16-542b3dbf-table.log`); 4ee4e7cb, where the text
document took 59 ms and `BigTable` read its file with the first RFC 4180
parser, at 1,761 ms and 809 MB (`results/2026-09-15-4ee4e7cb.log`); f72b9f08,
which counts the pages of a `BigTable` and writes each one as it is finished,
so that `BigTable` needs a 32 MB heap rather than 256
(`results/2026-09-15-f72b9f08.log`); 312697d5, which places a string with `Td`
(`results/2026-09-15-312697d5.log`); 7c4988ad, which writes page content
without an array for each string and number, and measured the text document at
59 ms (`results/2026-09-15-7c4988ad.log`); and d963a7c8 before all three, at 71
ms (`results/2026-09-15-d963a7c8.log`).

## Caveats

- One machine and one JDK; absolute times will differ elsewhere.
- The four ports of PDFjet are compared with each other in section 5 of
  `pdfjet-benchmarks.html`, with programs of their own in `ports/`, built with
  each port's own toolchain. `ports/run.sh` runs them.
