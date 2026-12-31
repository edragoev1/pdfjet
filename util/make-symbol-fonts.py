#!/usr/bin/env python3
#
# make-symbol-fonts.py
#
# Copyright (c) 2026 PDFjet Software
# Licensed under the MIT License. See LICENSE file in the project root.
#
# Writes the fonts of resources/fonts/PDFjetSymbols, which the standard fonts
# Symbol and ZapfDingbats are drawn in: PDFjetSymbols-Regular.otf and
# PDFjetSymbols-Dingbats.otf. Their glyphs are those of Noto Serif 2.015, Noto
# Sans Math 3.000, Noto Sans Symbols 2.003 and Noto Sans Symbols 2 2.008, under
# the SIL Open Font License 1.1, scaled to the size of the characters of the two
# standard fonts, with their widths, so that the lines of a program that names
# them break where they did. The fonts map the Unicode characters alone: PDFjet
# reads the codes of the standard fonts as them, see CoreFontFiles.
#
# It needs fontTools, and the releases of the four fonts, unpacked in a folder:
#
#     https://github.com/notofonts/latin-greek-cyrillic NotoSerif-v2.015
#     https://github.com/notofonts/math                 NotoSansMath-v3.000
#     https://github.com/notofonts/symbols              NotoSansSymbols-v2.003
#     https://github.com/notofonts/symbols              NotoSansSymbols2-v2.008
#
#     python3 util/make-symbol-fonts.py FOLDER

import glob
import math
import sys

from fontTools.fontBuilder import FontBuilder
from fontTools.pens.boundsPen import BoundsPen
from fontTools.pens.filterPen import FilterPen
from fontTools.pens.t2CharStringPen import T2CharStringPen
from fontTools.pens.transformPen import TransformPen
from fontTools.ttLib import TTFont

OUTPUT = "resources/fonts/PDFjetSymbols/"
VERSION = "1.000"
TIME = 3850000000               # The same bytes each time it is run

# The characters of the standard fonts: the code, the Unicode character, the
# width and the bounding box, from the Adobe Font Metrics files. Symbol has the
# straight phi at 102 and the curly one at 106, and two of each of the signs of
# copyright, registration and trademark, which are one here.
SYMBOL = """
32 0020 250 0 0 0 0
33 0021 333 128 -17 240 672
34 2200 713 31 0 681 705
35 0023 500 20 -16 481 673
36 2203 549 25 0 478 707
37 0025 833 63 -36 771 655
38 0026 778 41 -18 750 661
39 220B 439 48 -17 414 500
40 0028 333 53 -191 300 673
41 0029 333 30 -191 277 673
42 2217 500 65 134 427 551
43 002B 549 10 0 539 533
44 002C 250 56 -152 194 104
45 2212 549 11 233 535 288
46 002E 250 69 -17 181 95
47 002F 278 0 -18 254 646
48 0030 500 24 -14 476 685
49 0031 500 117 0 390 673
50 0032 500 25 0 475 685
51 0033 500 43 -14 435 685
52 0034 500 15 0 469 685
53 0035 500 32 -14 445 690
54 0036 500 34 -14 468 685
55 0037 500 24 -16 448 673
56 0038 500 56 -14 445 685
57 0039 500 30 -18 459 685
58 003A 278 81 -17 193 460
59 003B 278 83 -152 221 460
60 003C 549 26 0 523 522
61 003D 549 11 141 537 390
62 003E 549 26 0 523 522
63 003F 444 70 -17 412 686
64 2245 549 11 0 537 475
65 0391 722 4 0 684 673
66 0392 667 29 0 592 673
67 03A7 722 -9 0 704 673
68 0394 612 6 0 608 688
69 0395 611 32 0 617 673
70 03A6 763 26 0 741 673
71 0393 603 24 0 609 673
72 0397 722 39 0 729 673
73 0399 333 32 0 316 673
74 03D1 631 18 -18 623 689
75 039A 722 35 0 722 673
76 039B 686 6 0 680 688
77 039C 889 28 0 887 673
78 039D 722 29 -8 720 673
79 039F 722 41 -17 715 685
80 03A0 768 25 0 745 673
81 0398 741 41 -17 715 685
82 03A1 556 28 0 563 673
83 03A3 592 5 0 589 673
84 03A4 611 33 0 607 673
85 03A5 690 -8 0 694 673
86 03C2 439 40 -233 436 500
87 03A9 768 34 0 736 688
88 039E 645 40 0 599 673
89 03A8 795 15 0 781 684
90 0396 611 44 0 636 673
91 005B 333 86 -155 299 674
92 2234 863 163 0 701 487
93 005D 333 33 -155 246 674
94 22A5 658 15 0 652 674
95 005F 500 -2 -125 502 -75
96 203E 500 480 881 1090 917
97 03B1 631 41 -18 622 500
98 03B2 549 61 -223 515 741
99 03C7 549 12 -231 522 499
100 03B4 494 40 -19 481 740
101 03B5 439 22 -19 427 502
102 03D5 521 28 -224 492 673
103 03B3 411 5 -225 484 499
104 03B7 603 0 -202 527 514
105 03B9 329 0 -17 301 503
106 03C6 603 36 -224 587 499
107 03BA 549 33 0 558 501
108 03BB 549 24 -17 548 739
109 03BC 576 33 -223 567 500
110 03BD 521 -9 -16 475 507
111 03BF 549 35 -19 501 499
112 03C0 549 10 -19 530 487
113 03B8 521 43 -17 485 690
114 03C1 549 50 -230 490 499
115 03C3 603 30 -21 588 500
116 03C4 439 10 -19 418 500
117 03C5 576 7 -18 535 507
118 03D6 713 12 -18 671 583
119 03C9 686 42 -17 684 500
120 03BE 493 27 -224 469 766
121 03C8 686 12 -228 701 500
122 03B6 494 60 -225 467 756
123 007B 480 58 -183 397 673
124 007C 200 65 -293 135 707
125 007D 480 79 -183 418 673
126 223C 549 17 203 529 307
160 20AC 750 20 -12 714 685
161 03D2 620 -2 0 610 685
162 2032 247 27 459 228 735
163 2264 549 29 0 526 639
164 2044 167 -180 -12 340 677
165 221E 713 26 124 688 404
166 0192 500 2 -193 494 686
167 2663 753 86 -26 660 533
168 2666 753 142 -36 600 550
169 2665 753 117 -33 631 532
170 2660 753 113 -36 629 548
171 2194 1042 24 -15 1024 511
172 2190 987 32 -15 942 511
173 2191 603 45 0 571 910
174 2192 987 49 -15 959 511
175 2193 603 45 -22 571 888
176 00B0 400 50 385 350 685
177 00B1 549 10 0 539 645
178 2033 411 20 459 413 737
179 2265 549 29 0 526 639
180 00D7 549 17 8 533 524
181 221D 713 27 123 639 404
182 2202 494 26 -20 462 746
183 2022 460 50 113 410 473
184 00F7 549 10 71 536 456
185 2260 549 15 -25 540 549
186 2261 549 14 82 538 443
187 2248 549 14 135 527 394
188 2026 1000 111 -17 889 95
189 23D0 603 280 -120 336 1010
190 23AF 1000 -60 220 1050 276
191 21B5 658 15 -16 602 629
192 2135 823 175 -18 661 658
193 2111 686 10 -53 578 740
194 211C 795 26 -15 759 734
195 2118 987 159 -211 870 573
196 2297 768 43 -17 733 673
197 2295 768 43 -15 733 675
198 2205 823 39 -24 781 719
199 2229 768 40 0 732 509
200 222A 768 40 -17 732 492
201 2283 713 20 0 673 470
202 2287 713 20 -125 673 470
203 2284 713 36 -70 690 540
204 2282 713 37 0 690 470
205 2286 713 37 -125 690 470
206 2208 713 45 0 505 468
207 2209 713 45 -58 505 555
208 2220 768 26 0 738 673
209 2207 713 36 -19 681 718
210 00AE 790 50 -17 740 673
211 00A9 790 51 -15 741 675
212 2122 890 18 293 855 673
213 220F 823 25 -101 803 751
214 221A 549 10 -38 515 917
215 22C5 250 69 210 169 310
216 00AC 713 15 0 680 288
217 2227 603 23 0 583 454
218 2228 603 30 0 578 477
219 21D4 1042 27 -20 1023 510
220 21D0 987 30 -15 939 513
221 21D1 603 39 2 567 911
222 21D2 987 45 -20 954 508
223 21D3 603 44 -19 572 890
224 25CA 494 18 0 466 745
225 27E8 329 25 -198 306 746
226 00AE 790 50 -20 740 670
227 00A9 790 49 -15 739 675
228 2122 786 5 293 725 673
229 2211 713 14 -108 695 752
230 239B 384 24 -293 436 926
231 239C 384 24 -85 108 925
232 239D 384 24 -293 436 926
233 23A1 384 0 -80 349 926
234 23A2 384 0 -79 77 925
235 23A3 384 0 -80 349 926
236 23A7 494 209 -85 445 925
237 23A8 494 20 -85 284 935
238 23A9 494 209 -75 445 935
239 23AA 494 209 -85 284 935
241 27E9 329 21 -198 302 746
242 222B 274 2 -107 291 916
243 2320 686 308 -88 675 920
244 23AE 686 308 -88 378 975
245 2321 686 11 -87 378 921
246 239E 384 54 -293 466 926
247 239F 384 382 -85 466 925
248 23A0 384 54 -293 466 926
249 23A4 384 22 -80 371 926
250 23A5 384 294 -79 371 925
251 23A6 384 22 -80 371 926
252 23AB 494 48 -85 284 925
253 23AC 494 209 -85 473 935
254 23AD 494 48 -75 284 935
"""

ZAPFDINGBATS = """
32 0020 278 0 0 0 0
33 2701 974 35 72 939 621
34 2702 961 35 81 927 611
35 2703 974 35 72 939 621
36 2704 980 35 0 945 692
37 260E 719 34 139 685 566
38 2706 789 35 -14 755 705
39 2707 790 35 -14 755 705
40 2708 791 35 -13 761 705
41 2709 690 34 138 655 553
42 261B 960 35 123 925 568
43 261E 939 35 134 904 559
44 270C 549 29 -11 516 705
45 270D 855 34 59 820 632
46 270E 911 35 50 876 642
47 270F 933 35 139 899 550
48 2710 911 35 50 876 642
49 2711 945 35 139 909 553
50 2712 974 35 104 938 587
51 2713 755 34 -13 721 705
52 2714 846 36 -14 811 705
53 2715 762 35 0 727 692
54 2716 761 35 0 727 692
55 2717 571 -1 -68 571 661
56 2718 677 36 -13 642 705
57 2719 763 35 0 728 692
58 271A 760 35 0 726 692
59 271B 759 35 0 725 692
60 271C 754 35 0 720 692
61 271D 494 35 0 460 692
62 271E 552 35 0 517 692
63 271F 537 35 0 503 692
64 2720 577 35 96 542 596
65 2721 692 35 -14 657 705
66 2722 786 35 -14 751 705
67 2723 788 35 -14 752 705
68 2724 788 35 -14 753 705
69 2725 790 35 -14 756 705
70 2726 793 35 -13 759 705
71 2727 794 35 -13 759 705
72 2605 816 35 -14 782 705
73 2729 823 35 -14 787 705
74 272A 789 35 -14 754 705
75 272B 841 35 -14 807 705
76 272C 823 35 -14 789 705
77 272D 833 35 -14 798 705
78 272E 816 35 -13 782 705
79 272F 831 35 -14 796 705
80 2730 923 35 -14 888 705
81 2731 744 35 0 710 692
82 2732 723 35 0 688 692
83 2733 749 35 0 714 692
84 2734 790 34 -14 756 705
85 2735 792 35 -14 758 705
86 2736 695 35 -14 661 706
87 2737 776 35 -6 741 699
88 2738 768 35 -7 734 699
89 2739 792 35 -14 757 705
90 273A 759 35 0 725 692
91 273B 707 35 -13 672 704
92 273C 708 35 -14 672 705
93 273D 682 35 -14 647 705
94 273E 701 35 -14 666 705
95 273F 826 35 -14 791 705
96 2740 815 35 -14 780 705
97 2741 789 35 -14 754 705
98 2742 789 35 -14 754 705
99 2743 707 34 -14 673 705
100 2744 687 36 0 651 692
101 2745 696 35 0 661 691
102 2746 689 35 0 655 692
103 2747 786 34 -14 751 705
104 2748 787 35 -14 752 705
105 2749 713 35 -14 678 705
106 274A 791 35 -14 756 705
107 274B 785 36 -14 751 705
108 25CF 791 35 -14 757 705
109 274D 873 35 -14 838 705
110 25A0 761 35 0 726 692
111 274F 762 35 0 727 692
112 2750 762 35 0 727 692
113 2751 759 35 0 725 692
114 2752 759 35 0 725 692
115 25B2 892 35 0 858 705
116 25BC 892 35 -14 858 692
117 25C6 788 35 -14 754 705
118 2756 784 35 -14 749 705
119 25D7 438 35 -14 403 705
120 2758 138 35 0 104 692
121 2759 277 35 0 242 692
122 275A 415 35 0 380 692
123 275B 392 35 263 357 705
124 275C 392 34 263 357 705
125 275D 668 35 263 633 705
126 275E 668 36 263 634 705
128 2768 390 35 -14 356 705
129 2769 390 35 -14 355 705
130 276A 317 35 0 283 692
131 276B 317 35 0 283 692
132 276C 276 35 0 242 692
133 276D 276 35 0 242 692
134 276E 509 35 0 475 692
135 276F 509 35 0 475 692
136 2770 410 35 0 375 692
137 2771 410 35 0 375 692
138 2772 234 35 -14 199 705
139 2773 234 35 -14 199 705
140 2774 334 35 0 299 692
141 2775 334 35 0 299 692
161 2761 732 35 -143 697 806
162 2762 544 56 -14 488 706
163 2763 544 34 -14 508 705
164 2764 910 35 40 875 651
165 2765 667 35 -14 633 705
166 2766 760 35 -14 726 705
167 2767 760 0 121 758 569
168 2663 776 35 0 741 705
169 2666 595 34 -14 560 705
170 2665 694 35 -14 659 705
171 2660 626 34 0 591 705
172 2460 788 35 -14 754 705
173 2461 788 35 -14 754 705
174 2462 788 35 -14 754 705
175 2463 788 35 -14 754 705
176 2464 788 35 -14 754 705
177 2465 788 35 -14 754 705
178 2466 788 35 -14 754 705
179 2467 788 35 -14 754 705
180 2468 788 35 -14 754 705
181 2469 788 35 -14 754 705
182 2776 788 35 -14 754 705
183 2777 788 35 -14 754 705
184 2778 788 35 -14 754 705
185 2779 788 35 -14 754 705
186 277A 788 35 -14 754 705
187 277B 788 35 -14 754 705
188 277C 788 35 -14 754 705
189 277D 788 35 -14 754 705
190 277E 788 35 -14 754 705
191 277F 788 35 -14 754 705
192 2780 788 35 -14 754 705
193 2781 788 35 -14 754 705
194 2782 788 35 -14 754 705
195 2783 788 35 -14 754 705
196 2784 788 35 -14 754 705
197 2785 788 35 -14 754 705
198 2786 788 35 -14 754 705
199 2787 788 35 -14 754 705
200 2788 788 35 -14 754 705
201 2789 788 35 -14 754 705
202 278A 788 35 -14 754 705
203 278B 788 35 -14 754 705
204 278C 788 35 -14 754 705
205 278D 788 35 -14 754 705
206 278E 788 35 -14 754 705
207 278F 788 35 -14 754 705
208 2790 788 35 -14 754 705
209 2791 788 35 -14 754 705
210 2792 788 35 -14 754 705
211 2793 788 35 -14 754 705
212 2794 894 35 58 860 634
213 2192 838 35 152 803 540
214 2194 1016 34 152 981 540
215 2195 458 35 -127 422 820
216 2798 748 35 94 698 597
217 2799 924 35 140 890 552
218 279A 748 35 94 698 597
219 279B 918 35 166 884 526
220 279C 927 35 32 892 660
221 279D 928 35 129 891 562
222 279E 928 35 128 893 563
223 279F 834 35 155 799 537
224 27A0 873 35 93 838 599
225 27A1 828 35 104 791 588
226 27A2 924 35 98 889 594
227 27A3 924 35 98 889 594
228 27A4 917 35 0 882 692
229 27A5 930 35 84 896 608
230 27A6 931 35 84 896 608
231 27A7 463 35 -99 429 791
232 27A8 883 35 71 848 623
233 27A9 836 35 44 802 648
234 27AA 836 35 44 802 648
235 27AB 867 35 101 832 591
236 27AC 867 35 101 832 591
237 27AD 696 35 44 661 648
238 27AE 696 35 44 661 648
239 27AF 874 35 77 840 619
241 27B1 874 35 73 840 615
242 27B2 760 35 0 725 692
243 27B3 946 35 160 911 533
244 27B4 771 34 37 736 655
245 27B5 865 35 207 830 481
246 27B6 771 34 37 736 655
247 27B7 888 34 -19 853 712
248 27B8 967 35 124 932 568
249 27B9 888 34 -19 853 712
250 27BA 831 35 113 796 579
251 27BB 873 36 118 838 578
252 27BC 927 35 150 891 542
253 27BD 970 35 76 931 616
254 27BE 918 34 99 884 593
"""

SERIF, MATH, SYMBOLS, SYMBOLS2 = "NotoSerif", "NotoSansMath", "NotoSansSymbols", "NotoSansSymbols2"
FONTS = {}
for name in (SERIF, MATH, SYMBOLS, SYMBOLS2):
    FONTS[name] = TTFont(glob.glob(sys.argv[1] + "/**/" + name + "/unhinted/otf/" + name + "-Regular.otf",
                                   recursive=True)[0])

# The capitals of Noto Serif are 714 units high, and those of Symbol 673.
SERIF_SCALE = 673 / 714

# The lines that lengthen an arrow or a root, the bar, the underscore and the
# integral, which fill their boxes.
FILL = {0x5F, 0x7C, 0x203E, 0x23D0, 0x23AF, 0x222B}

# The pieces of tall brackets, braces and integrals, each with the piece that is
# its stem alone: the stems of the pieces are put in one place, so that they meet.
STEMS = {}
for stem, pieces in ((0x239C, (0x239B, 0x239C, 0x239D)), (0x239F, (0x239E, 0x239F, 0x23A0)),
                     (0x23A2, (0x23A1, 0x23A2, 0x23A3)), (0x23A5, (0x23A4, 0x23A5, 0x23A6)),
                     (0x23AA, (0x23A7, 0x23A8, 0x23A9, 0x23AA, 0x23AB, 0x23AC, 0x23AD)),
                     (0x23AE, (0x2320, 0x2321, 0x23AE))):
    for piece in pieces:
        STEMS[piece] = stem

# Signs that another of the fonts has nearer to the sign of Symbol.
SOURCES = {0x2022: SYMBOLS2, 0x2212: MATH, 0x00F7: MATH, 0x00AC: MATH, 0x2B: MATH, 0x3C: MATH, 0x3D: MATH,
           0x3E: MATH, 0x00B1: MATH, 0x00D7: MATH}


def is_letter(c):
    """Greek letters, digits and the punctuation of text, which stand on the baseline as Noto Serif has them."""
    return 0x370 <= c <= 0x3FF or (c < 0x7F and chr(c) not in "+<=>_|")


def bounds(font, name):
    glyphs = font.getGlyphSet()
    pen = BoundsPen(glyphs)
    glyphs[name].draw(pen)
    return pen.bounds


def outline(font, name, matrix, width):
    glyphs = font.getGlyphSet()
    pen = T2CharStringPen(width, glyphs)
    glyphs[name].draw(TransformPen(pen, matrix))
    return pen.getCharString()


class StemPen(FilterPen):
    """Moves the points of a piece to its box: x between the stops it is given, and y in proportion."""

    def __init__(self, pen, stops, sy, dy):
        super().__init__(pen)
        self.stops, self.sy, self.dy = stops, sy, dy

    def point(self, p):
        x, stops = p[0], self.stops
        k = 0
        while k < len(stops) - 2 and x > stops[k + 1][0]:
            k += 1
        (a, to_a), (b, to_b) = stops[k], stops[k + 1]
        return to_a + (x - a) * (to_b - to_a) / (b - a), p[1] * self.sy + self.dy

    def moveTo(self, p):
        self._outPen.moveTo(self.point(p))

    def lineTo(self, p):
        self._outPen.lineTo(self.point(p))

    def curveTo(self, *points):
        self._outPen.curveTo(*map(self.point, points))


def piece(c, width, box, stem_box):
    """A piece of a bracket, whose stem is that of the piece that is its stem alone."""
    font = FONTS[MATH]
    cmap, glyphs = font.getBestCmap(), font.getGlyphSet()
    b, stem = bounds(font, cmap[c]), bounds(font, cmap[STEMS[c]])
    stops = [(stem[0], stem_box[0]), (stem[2], stem_box[2])]
    if b[0] < stem[0] - 1:
        stops.insert(0, (b[0], box[0]))
    if b[2] > stem[2] + 1:
        stops.append((b[2], box[2]))
    sy = (box[3] - box[1]) / (b[3] - b[1])
    pen = T2CharStringPen(width, glyphs)
    glyphs[cmap[c]].draw(StemPen(pen, stops, sy, box[1] - sy * b[1]))
    return pen.getCharString()


def glyph(c, width, box, sources):
    """The outline of the character in the first of the fonts that has it, placed in the box."""
    for source in (SOURCES.get(c, sources[0]), *sources):
        font = FONTS[source]
        name = font.getBestCmap().get(c)
        if name:
            break
    else:
        sys.exit("no glyph for U+%04X" % c)
    b = bounds(font, name)
    if b is None:               # The space
        return outline(font, name, (1, 0, 0, 1, 0, 0), width)
    w, h = b[2] - b[0], b[3] - b[1]
    bw, bh = box[2] - box[0], box[3] - box[1]
    # As large as the sign of the standard font, and no wider than its box
    sx = sy = min(math.sqrt(bw * bh / (w * h)), 1.02 * bw / w)
    dy = (box[1] + box[3]) / 2 - sy * (b[1] + b[3]) / 2
    if c in FILL:
        sx, sy = bw / w, bh / h
        dy = box[1] - sy * b[1]
    elif source == SERIF and is_letter(c):
        sy = SERIF_SCALE
        sx = min(sy, 0.96 * width / w)
        dy = 0
    dx = (box[0] + box[2]) / 2 - sx * (b[0] + b[2]) / 2
    return outline(font, name, (sx, 0, 0, sy, dx, dy), width)


def build(style, table, sources, ascent, descent):
    order, charstrings, metrics, cmap = [".notdef"], {}, {}, {}
    rows = {}
    for line in table.strip().splitlines():
        code, char, width, *box = line.split()
        rows.setdefault(int(char, 16), (int(width), [int(v) for v in box]))
    notdef = FONTS[MATH]
    width = notdef["hmtx"][".notdef"][0]
    charstrings[".notdef"] = outline(notdef, ".notdef", (1, 0, 0, 1, 0, 0), width)
    metrics[".notdef"] = (width, 0)
    for c in sorted(rows):
        name = "space" if c == 0x20 else "uni%04X" % c
        order.append(name)
        if c in STEMS:
            charstrings[name] = piece(c, *rows[c], rows[STEMS[c]][1])
        else:
            charstrings[name] = glyph(c, *rows[c], sources)
        metrics[name] = (rows[c][0], 0)
        cmap[c] = name
    family = "PDFjetSymbols"
    postscript = family + "-" + style
    builder = FontBuilder(1000, isTTF=False)
    builder.setupGlyphOrder(order)
    builder.setupCharacterMap(cmap)
    license = "This Font Software is licensed under the SIL Open Font License, Version 1.1."
    copyright = "Copyright 2022 The Noto Project Authors (https://github.com/notofonts)"
    builder.setupCFF(postscript, {"FullName": family + " " + style, "FamilyName": family, "Weight": "Regular",
                                  "Notice": copyright, "version": VERSION}, charstrings, {})
    for name in order:
        box = charstrings[name].calcBounds(None)
        metrics[name] = (metrics[name][0], round(box[0]) if box else 0)
    builder.setupHorizontalMetrics(metrics)
    builder.setupHorizontalHeader(ascent=ascent, descent=descent)
    builder.setupNameTable({"copyright": copyright, "familyName": family, "styleName": style,
                            "uniqueFontIdentifier": VERSION + ";" + postscript, "fullName": family + " " + style,
                            "version": "Version " + VERSION, "psName": postscript,
                            "description": "Glyphs of Noto Serif, Noto Sans Math, Noto Sans Symbols and Noto Sans "
                                           "Symbols 2, scaled, with the widths of the PDF standard fonts.",
                            "licenseDescription": license, "licenseInfoURL": "https://openfontlicense.org"},
                           mac=False)
    builder.setupOS2(sTypoAscender=ascent, sTypoDescender=descent, sTypoLineGap=0, usWinAscent=ascent,
                     usWinDescent=-descent, fsType=0, achVendID="PDFJ", sCapHeight=673, sxHeight=500)
    builder.setupPost(underlinePosition=-100, underlineThickness=50, keepGlyphNames=False)
    builder.font["head"].created = builder.font["head"].modified = TIME
    builder.font["head"].fontRevision = float(VERSION)
    builder.font.recalcTimestamp = False
    builder.save(OUTPUT + postscript + ".otf")
    print(OUTPUT + postscript + ".otf", len(cmap), "characters")


build("Regular", SYMBOL, (SERIF, MATH, SYMBOLS, SYMBOLS2), 1010, -293)
build("Dingbats", ZAPFDINGBATS, (SYMBOLS2, SYMBOLS, MATH), 820, -143)
