/*
 * OpenTypeFont.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Globalization;
using System.IO;
using System.Collections.Generic;

namespace PDFjet.NET {
class OpenTypeFont {
    internal static void Register(PDF pdf, Font font, Stream inputStream) {
        OTF otf = new OTF(inputStream);
        CheckEmbedding(otf);
        SetData(font, otf);

        // The font is written at Complete(), a subset of the glyphs drawn; its
        // pages refer to the number reserved for it.
        if (otf.cff) {
            byte[] cff = new byte[otf.cffLen];
            Array.Copy(otf.buf, otf.cffOff, cff, 0, otf.cffLen);
            Subset.Share(pdf, font, cff, true, (otf.fsType & 0x0100) != 0, otf.numGlyphs);
        } else {
            Subset.Share(pdf, font, otf.buf, false, false, otf.numGlyphs);
        }
        // A font of a face the PDF has already is that font's object: one
        // Type0 font for both, the pages naming it once; each keeps its own
        // size, kerning and ligatures for drawing.
        font.objNumber = 0;
        foreach (Font f in pdf.fonts) {
            if (f.program == font.program) {
                font.objNumber = f.objNumber;
                break;
            }
        }
        if (font.objNumber == 0) {
            font.objNumber = pdf.ReserveObjNumber();
        }
        pdf.fonts.Add(font);
    }

    // Adds the font to the objects of an existing PDF; its program is written
    // when the objects are added to the PDF, a subset of the glyphs drawn.
    internal static void Register(List<PDFobj> objects, Font font, Stream inputStream) {
        OTF otf = new OTF(inputStream);
        CheckEmbedding(otf);
        SetData(font, otf);
        font.program = new Subset.Program(otf.numGlyphs);
        if (otf.cff) {
            byte[] cff = new byte[otf.cffLen];
            Array.Copy(otf.buf, otf.cffOff, cff, 0, otf.cffLen);
            font.program.font = cff;
            font.program.cff = true;
            font.program.forbidden = (otf.fsType & 0x0100) != 0;
        } else {
            font.program.font = otf.buf;
        }
        FontObjects.Register(objects, font);
    }

    // Refuses a font whose license forbids embedding it: the fsType of its
    // OS/2 table "Restricted License embedding", 2, and none of the bits that
    // allow it, Preview and Print or Editable, as the least restrictive of the
    // bits set is the one that applies. It was embedded (review of 9 October
    // 2026, "a font whose fsType forbids embedding").
    // Bit 1 is tested alone, as bit 0 is reserved, and a font whose fsType allows
    // its bitmaps alone, bit 9, is refused too, as PDFjet embeds outlines
    // (review of 12 October 2026, R13).
    private static void CheckEmbedding(OTF otf) {
        if ((otf.fsType & 0x0200) != 0) {
            throw new InvalidOperationException("The font " + otf.fontName
                    + " may not be embedded: its license allows its bitmaps alone " +
                    "to be embedded, and PDFjet embeds outlines. See \"Choosing a font you may embed\" in PDFjet's README.");
        }
        if ((otf.fsType & 0x0002) != 0 && (otf.fsType & 0x000C) == 0) {
            throw new InvalidOperationException("The font " + otf.fontName
                    + " may not be embedded: its license asks for its maker's " +
                    "permission first. See \"Choosing a font you may embed\" in PDFjet's README.");
        }
    }

    // Gives the font the name, the metrics and the character map of the
    // OpenType or TrueType font.
    private static void SetData(Font font, OTF otf) {
        font.name = otf.fontName;
        font.firstChar = otf.firstChar;
        font.lastChar = otf.lastChar;

        font.unitsPerEm = otf.unitsPerEm;
        font.verticalUnits = otf.unitsPerEm;
        font.bBoxLLx = otf.bBoxLLx;
        font.bBoxLLy = otf.bBoxLLy;
        font.bBoxURx = otf.bBoxURx;
        font.bBoxURy = otf.bBoxURy;
        font.advanceWidth = otf.advanceWidth;
        font.unicodeToGID = otf.unicodeToGID;
        font.unicodeOf = GlyphMap.UnicodeOfGlyphs(otf.unicodeToGID);
        font.SetASCIIGlyphs();
        if (otf.gpos != null) {
            // A CFF font keeps its CFF table alone, so a copy of the GPOS table.
            font.gpos = GPOS.Of(otf.buf, otf.gpos.offset, otf.gpos.length, otf.numGlyphs, otf.cff);
        }
        font.kernTables = Kerning.Of(font.gpos);
        font.ligatureTables = Ligatures.Of(otf.buf, otf.gsub, otf.numGlyphs, otf.cff);
        font.fontAscent = otf.ascent;
        font.fontDescent = otf.descent;
        font.fontLineGap = otf.lineGap;
        font.italicAngle = (int) otf.italicAngle;
        font.fontUnderlinePosition = otf.underlinePosition;
        font.fontUnderlineThickness = otf.underlineThickness;
        font.info = otf.fontInfo;
        font.capHeight = otf.capHeight;
        font.cff = otf.cff;
        font.checksum = Font.ChecksumOf(font);
        font.SetSize(font.size);
    }

    /// <summary>
    /// Converts a value in font units to the glyph space units of the font
    /// descriptor, 1/1000 em, rounded to the nearest integer with halves away
    /// from zero. The integer arithmetic gives the same value in every port.
    /// </summary>
    internal static int ToGlyphSpace(int value, int unitsPerEm) {
        int rounded = (2000 * Math.Abs(value) + unitsPerEm) / (2 * unitsPerEm);
        return (value < 0) ? -rounded : rounded;
    }

    /// <summary>
    /// Returns the flags of the font descriptor: Nonsymbolic, 32, and Italic,
    /// 64, for a font whose post table gives it an italic angle.
    /// </summary>
    internal static int FlagsOf(int italicAngle) {
        return (italicAngle != 0) ? 32 | 64 : 32;
    }

    /// <summary>
    /// Returns the italic angle of the font descriptor: the 16.16 fixed number
    /// of the post table in degrees, to two decimals with halves away from
    /// zero and no trailing zeros. The integer arithmetic gives the same text
    /// in every port.
    /// </summary>
    internal static String ItalicAngleOf(int angle) {
        long rounded = (200L * Math.Abs((long) angle) + 65536L) / (2L * 65536L);
        String text = (rounded / 100).ToString(CultureInfo.InvariantCulture);
        if (rounded % 100 != 0) {
            // The two decimals, as 100 to 199 without the 1, and no trailing zero.
            String decimals = (100 + rounded % 100).ToString(CultureInfo.InvariantCulture).Substring(1);
            text += "." + (decimals.EndsWith("0", StringComparison.Ordinal) ? decimals.Substring(0, 1) : decimals);
        }
        return (angle < 0 && rounded != 0) ? "-" + text : text;
    }
}   // End of OpenTypeFont.cs
}   // End of namespace PDFjet.NET
