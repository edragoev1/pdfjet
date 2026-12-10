/*
 * Example_86.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.IO;
using System.Diagnostics;
using PDFjet.NET;

/**
 * Example_86.cs
 * This example draws one line at 25 weights and three widths of one variable
 * font, IBM Plex Sans as a single .ttf with a weight axis from 100 to 700
 * and a width axis from 75 to 100, in examples/fonts. A PDF holds static
 * fonts only: a VariableFont reads the variable font once and makes each
 * weight the page asks for, a static font, the first time, and keeps it for
 * the next document. Each weight is a font of its own in the PDF, embedded
 * as a subset of the glyphs it draws.
 */
public class Example_86 {
    // The named weights of IBM Plex Sans, by their values
    private static readonly Dictionary<int, String> NAMED = new Dictionary<int, String> {
        [100] = "Thin", [200] = "ExtraLight", [300] = "Light", [400] = "Regular",
        [500] = "Medium", [600] = "SemiBold", [700] = "Bold",
    };

    public Example_86() {
        PDF pdf = new PDF(new BufferedStream(
                new FileStream("Example_86.pdf", FileMode.Create)));
        pdf.SetCompliance(Compliance.PDF_A_3A_UA_1);
        pdf.SetTitle("One Variable Font, Any Weight");

        Font f1 = new Font(pdf, IBMPlexSans.Regular);
        Font f2 = new Font(pdf, IBMPlexSans.SemiBold);

        VariableFont plex = new VariableFont(
                File.ReadAllBytes("examples/fonts/IBMPlexSans/IBMPlexSans-Variable.ttf"));

        Page page = new Page(pdf, Letter.PORTRAIT);

        TextLine text = new TextLine(f2, "One Variable Font, Any Weight");
        text.SetStructureType(StructElem.H1);
        text.SetFontSize(22f);
        text.SetLocation(50f, 80f);
        text.DrawOn(page);

        TextBlock textBlock = new TextBlock(f1,
                "IBM Plex Sans as one variable font: a single .ttf file of 537 KB, with a weight "
                + "axis from 100 to 700 and a width axis from 75 to 100. A PDF holds static fonts "
                + "only, so a VariableFont makes each weight the page asks for, the first time, and "
                + "keeps it for the next document. Below, the same line at 25 weights, in steps of "
                + "25, and at three widths: the named weights of the font and every weight between "
                + "them. Each is a font of its own in this PDF, embedded as a subset.");
        textBlock.SetFontSize(11f);
        textBlock.SetLineSpacing(1.5f);
        textBlock.SetLocation(50f, 95f);
        textBlock.SetWidth(512f);
        float[] xy = textBlock.DrawOn(page);

        String sample = "Hamburg, Αθήνα, София: the quick brown fox";
        float y = xy[1] + 30f;
        for (int weight = 100; weight <= 700; weight += 25) {
            String name;
            bool isNamed = NAMED.TryGetValue(weight, out name);
            text = new TextLine(f1, isNamed ? weight + " " + name : weight.ToString());
            text.SetFontSize(9f);
            text.SetTextColor(isNamed ? Color.black : Color.dimgray);
            text.SetLocation(50f, y);
            text.DrawOn(page);

            text = new TextLine(plex.NewFont(pdf, new Dictionary<string, float> { ["wght"] = weight }), sample);
            text.SetFontSize(14f);
            text.SetLocation(160f, y);
            text.DrawOn(page);
            y += 18f;
        }

        y += 14f;
        text = new TextLine(f2, "Widths, at the weight 400");
        text.SetStructureType(StructElem.H2);
        text.SetFontSize(14f);
        text.SetLocation(50f, y);
        text.DrawOn(page);
        y += 24f;

        float[] widths = {75f, 87.5f, 100f};
        String[] names = {"75 Condensed", "87.5 SemiCondensed", "100 Normal"};
        for (int i = 0; i < widths.Length; i++) {
            text = new TextLine(f1, names[i]);
            text.SetFontSize(9f);
            text.SetLocation(50f, y);
            text.DrawOn(page);

            Dictionary<string, float> axes = new Dictionary<string, float> {
                ["wght"] = 400f, ["wdth"] = widths[i],
            };
            text = new TextLine(plex.NewFont(pdf, axes), sample);
            text.SetFontSize(14f);
            text.SetLocation(160f, y);
            text.DrawOn(page);
            y += 18f;
        }

        pdf.Complete();
    }

    public static void Main(String[] args) {
        Stopwatch sw = Stopwatch.StartNew();
        long time0 = sw.ElapsedMilliseconds;
        new Example_86();
        long time1 = sw.ElapsedMilliseconds;
        sw.Stop();
        Console.WriteLine($"Example_86 => {time1 - time0,4} ms");
    }
}   // End of Example_86.cs
