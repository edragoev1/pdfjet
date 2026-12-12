/*
 * TextFlowTest.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using Xunit;

namespace PDFjet.NET {
// The flows of these tests are on Letter pages with margins of 50 points: the
// text is 512 points wide, from x 50, and the pages hold 692 points of it,
// from y 50 to 742.
public class TextFlowTest {
    private const float MARGIN = 50f;
    private const float BOTTOM = 742f;
    private const float WIDTH = 512f;
    private const float HEIGHT = 692f;

    private static TextFlow Flow(PDF pdf) {
        return new TextFlow(pdf, Letter.PORTRAIT).SetMargins(MARGIN);
    }

    private static Paragraph NewParagraph(Font font, string text) {
        return new Paragraph(new TextLine(font, text));
    }

    // An image of the repository, 100 points wide and as tall as the height,
    // narrower than the text.
    private static Image NewImage(PDF pdf, float height) {
        Image image = new Image(pdf, TestSupport.Open("resources/images/up-arrow.png"));
        return image.ScaleBy(100f / image.GetWidth(), height / image.GetHeight());
    }

    [Fact]
    public void ParagraphsFlowAcrossPagesBetweenTheMargins() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<Paragraph> paragraphs = new List<Paragraph>();
        for (int i = 1; i <= 120; i++) {
            paragraphs.Add(NewParagraph(font, "Paragraph " + i + ", long enough to be wrapped onto a second line "
                    + "of the text, which is as wide as the page less its margins of fifty points."));
        }
        List<Page> pages = new List<Page>();
        float[] xy = Flow(pdf).Add(paragraphs).DrawOn(pages);
        Assert.True(pages.Count >= 2, "120 paragraphs on " + pages.Count + " page");
        for (int i = 0; i < paragraphs.Count; i++) {
            Paragraph p = paragraphs[i];
            Assert.True(p.GetY1() >= MARGIN - TestSupport.DELTA && p.GetY2() <= BOTTOM + TestSupport.DELTA,
                    "paragraph " + (i + 1) + " from " + p.GetY1() + " to " + p.GetY2() + ", outside the margins");
        }
        TestSupport.AssertNear(MARGIN + WIDTH, xy[0], TestSupport.DELTA);      // the right margin
        TestSupport.AssertNear(paragraphs[119].GetY2(), xy[1], TestSupport.DELTA);
    }

    [Fact]
    public void AnImageThatDoesNotFitGoesWholeToTheNextPage() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Image small = NewImage(pdf, 40f);
        Image large = NewImage(pdf, 200f);
        Paragraph paragraph = NewParagraph(font, "Above the images");
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(paragraph).AddSpace(600f).Add(small).Add(large).DrawOn(pages);
        TestSupport.AssertNear(paragraph.GetY2() + 600f, small.y, TestSupport.DELTA);    // under the space
        Assert.Equal(2, pages.Count);
        TestSupport.AssertNear(MARGIN, large.y, TestSupport.DELTA);     // at the top of the next page
        TestSupport.AssertNear(200f, large.GetHeight(), TestSupport.DELTA);
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void AnImageKeepsWithItsCaption(bool captioned) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph caption = NewParagraph(font, "Figure 1: the image above");
        if (captioned) {
            caption.SetStructureType(StructElem.CAPTION);
        }
        // Room for the image below the text, but not for its caption too
        Paragraph text = NewParagraph(font, "Above the image");
        Image image = NewImage(pdf, HEIGHT - (font.GetAscent(font.GetSize()) + font.GetDescent(font.GetSize())) - 4f);
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(text).Add(image).AddSpace(2f).Add(caption).DrawOn(pages);
        Assert.Equal(2, pages.Count);
        if (captioned) {
            TestSupport.AssertNear(MARGIN, image.y, TestSupport.DELTA);    // on the next page with its caption
            TestSupport.AssertNear(image.y + image.GetHeight() + 2f, caption.GetY1(), TestSupport.DELTA);
        } else {
            TestSupport.AssertNear(text.GetY2(), image.y, TestSupport.DELTA);
            TestSupport.AssertNear(MARGIN, caption.GetY1(), TestSupport.DELTA);    // not a caption: on the next page
        }
    }

    [Fact]
    public void AnImageTooLargeIsMadeAsLargeAsTheTextAndThePage() {
        PDF pdf = TestSupport.NewPDF();
        Image wide = NewImage(pdf, 100f);
        wide.ScaleBy(20f, 1f);      // 2,000 points wide
        Image tall = NewImage(pdf, 2000f);
        float shape = tall.GetWidth() / tall.GetHeight();
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(wide).Add(tall).DrawOn(pages);
        TestSupport.AssertNear(WIDTH, wide.GetWidth(), TestSupport.DELTA);
        TestSupport.AssertNear(25.6f, wide.GetHeight(), TestSupport.DELTA);   // 100 * 512 / 2,000
        TestSupport.AssertNear(HEIGHT, tall.GetHeight(), TestSupport.DELTA);
        TestSupport.AssertNear(shape, tall.GetWidth() / tall.GetHeight(), 1e-4f);
        TestSupport.AssertNear(MARGIN, tall.y, TestSupport.DELTA);      // at the top of the second page
        Assert.Equal(2, pages.Count);
    }

    [Fact]
    public void AnImageIsAlignedLeftCenterOrRight() {
        PDF pdf = TestSupport.NewPDF();
        Image left = NewImage(pdf, 50f);
        Image center = NewImage(pdf, 50f);
        Image right = NewImage(pdf, 50f);
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(left).Add(center, Alignment.CENTER).Add(right, Alignment.RIGHT).DrawOn(pages);
        float w = left.GetWidth();
        TestSupport.AssertNear(MARGIN, left.x, TestSupport.DELTA);
        TestSupport.AssertNear(MARGIN + (WIDTH - w) / 2f, center.x, TestSupport.DELTA);
        TestSupport.AssertNear(MARGIN + WIDTH - w, right.x, TestSupport.DELTA);
        TestSupport.AssertNear(left.y + 50f, center.y, TestSupport.DELTA);     // one below the other
    }

    [Theory]
    [InlineData(true)]
    [InlineData(false)]
    public void AHeadingKeepsWithTheFirstLineAfterIt(bool followed) {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph heading = new Paragraph(new TextLine(font, "A heading").SetFontSize(16f))
                .SetStructureType(StructElem.H1);
        float headingHeight = font.GetAscent(16f) + font.GetDescent(16f);
        // Room for the heading below the image, 2 points more, but not for a
        // line after it too
        Image filler = NewImage(pdf, HEIGHT - headingHeight - 2f);
        TextFlow flow = Flow(pdf).Add(filler).Add(heading);
        Paragraph text = NewParagraph(font, "The text under the heading");
        if (followed) {
            flow.Add(text);
        }
        List<Page> pages = new List<Page>();
        flow.DrawOn(pages);
        if (followed) {
            TestSupport.AssertNear(MARGIN, heading.GetY1(), TestSupport.DELTA);    // on the next page with its text
            TestSupport.AssertNear(heading.GetY2(), text.GetY1(), TestSupport.DELTA);
            Assert.Equal(2, pages.Count);
        } else {
            TestSupport.AssertNear(filler.y + filler.GetHeight(), heading.GetY1(), TestSupport.DELTA);
            Assert.Single(pages);
        }
    }

    // A heading keeps a heading after it whole, with what that one keeps, and
    // an image with its caption: it kept the first line of the heading, or
    // the image alone, and was left at the bottom of the page when they went
    // to the next (the review of 28 October 2026).
    [Fact]
    public void AHeadingKeepsTheHeadingOrTheCaptionedImageAfterIt() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph h1 = new Paragraph(new TextLine(font, "Chapter").SetFontSize(22f)).SetStructureType(StructElem.H1);
        Paragraph h2 = new Paragraph(new TextLine(font, "Section").SetFontSize(16f)).SetStructureType(StructElem.H2);
        Paragraph text = NewParagraph(font, "The text under the headings");
        float h1Height = font.GetAscent(22f) + font.GetDescent(22f);
        float h2Height = font.GetAscent(16f) + font.GetDescent(16f);
        // Room below the image for the two headings, 2 points more, but not
        // for a line after them too
        Image filler = NewImage(pdf, HEIGHT - h1Height - 6f - h2Height - 6f - 2f);
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(filler).Add(h1).AddSpace(6f).Add(h2).AddSpace(6f).Add(text).DrawOn(pages);
        TestSupport.AssertNear(MARGIN, h1.GetY1(), TestSupport.DELTA);     // on the next page
        TestSupport.AssertNear(h1.GetY2() + 6f, h2.GetY1(), TestSupport.DELTA);
        TestSupport.AssertNear(h2.GetY2() + 6f, text.GetY1(), TestSupport.DELTA);

        pdf = TestSupport.NewPDF();
        font = TestSupport.Helvetica(pdf);
        h1 = new Paragraph(new TextLine(font, "Figures").SetFontSize(22f)).SetStructureType(StructElem.H1);
        Paragraph caption = NewParagraph(font, "Figure 1: the image above").SetStructureType(StructElem.CAPTION);
        Image image = NewImage(pdf, 300f);
        // Room below the filler for the heading and the image, 2 points more,
        // but not for the caption too
        filler = NewImage(pdf, HEIGHT - h1Height - 300f - 2f);
        pages = new List<Page>();
        Flow(pdf).Add(filler).Add(h1).Add(image).AddSpace(4f).Add(caption).DrawOn(pages);
        TestSupport.AssertNear(MARGIN, h1.GetY1(), TestSupport.DELTA);     // on the next page
        TestSupport.AssertNear(h1.GetY2(), image.y, TestSupport.DELTA);
        TestSupport.AssertNear(image.y + 300f + 4f, caption.GetY1(), TestSupport.DELTA);
        Assert.Equal(2, pages.Count);
    }

    [Fact]
    public void ASpaceAtTheTopOfAPageIsLeftOut() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph first = NewParagraph(font, "At the top of the first page");
        Image filler = NewImage(pdf, HEIGHT);
        Paragraph second = NewParagraph(font, "At the top of the second page");
        List<Page> pages = new List<Page>();
        Flow(pdf).AddSpace(30f).Add(first).Add(filler).AddSpace(30f).Add(second).DrawOn(pages);
        TestSupport.AssertNear(MARGIN, first.GetY1(), TestSupport.DELTA);      // a space before everything
        TestSupport.AssertNear(MARGIN, second.GetY1(), TestSupport.DELTA);     // a space after a full page
        Assert.Equal(3, pages.Count);       // The text, the image, the text
    }

    [Fact]
    public void StartsOnAPageBelowTheFirstPageTop() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Page first = new Page(pdf, Letter.PORTRAIT, Page.DETACHED);
        Paragraph paragraph = NewParagraph(font, "Under the letterhead");
        List<Page> pages = new List<Page>();
        Flow(pdf).SetFirstPageTop(200f).Add(paragraph).DrawOn(first, pages);
        TestSupport.AssertNear(200f, paragraph.GetY1(), TestSupport.DELTA);
        Assert.Empty(pages);        // the first page is not added
    }

    [Fact]
    public void NothingToDrawMakesNoPage() {
        PDF pdf = TestSupport.NewPDF();
        List<Page> pages = new List<Page>();
        Flow(pdf).AddSpace(20f).Add(new Paragraph()).DrawOn(pages);
        Assert.Empty(pages);
    }

    [Fact]
    public void MarginsThatLeaveNoRoomAreRefused() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        List<Page> pages = new List<Page>();
        TextFlow flow = Flow(pdf).SetMargins(400f).Add(NewParagraph(font, "text"));
        Assert.Throws<ArgumentException>(() => flow.DrawOn(pages));
        Assert.Empty(pages);
    }

    // A heading and its text in one item go to the next page when the heading's
    // row does not fit: the row is lowered to a line of the grid of the text,
    // lower than the heading's ascent and descent alone (the review of 11
    // December 2026: it was drawn into the margin).
    [Fact]
    public void AHeadingLoweredToTheGridGoesToTheNextPage() {
        PDF pdf = TestSupport.NewPDF();
        Font font = TestSupport.Helvetica(pdf);
        Paragraph heading = new Paragraph(new TextLine(font, "A heading").SetFontSize(18f))
                .SetStructureType(StructElem.H1);
        string text = "";
        for (int i = 0; i < 8; i++) {
            text += "The text under the heading. ";
        }
        List<Paragraph> item = new List<Paragraph> {heading, NewParagraph(font, text)};
        float row = TextFrame.FirstRowHeight(item, WIDTH);
        float alone = font.GetAscent(18f) + font.GetDescent(18f);
        Assert.True(row > alone + 2f, "the heading's row " + row + ", its text alone " + alone);
        // Room below the image for the heading's text, but not for its row
        Image filler = NewImage(pdf, HEIGHT - alone - 1f);
        List<Page> pages = new List<Page>();
        Flow(pdf).Add(filler).Add(item).DrawOn(pages);
        Assert.Equal(2, pages.Count);
        // At the top of the next page, its row on the line of the grid that
        // has room for it, as it is placed at the top of any frame
        TestSupport.AssertNear(MARGIN + row, heading.GetY2(), TestSupport.DELTA);
    }

    // Add with a gap puts that space between the paragraphs, as TextFrame's
    // SetParagraphGap does; without one, an empty line of the grid.
    [Fact]
    public void AddTakesAGap() {
        foreach (float gap in new float[] {-1f, 6f}) {
            PDF pdf = TestSupport.NewPDF();
            Font font = TestSupport.Helvetica(pdf);
            Paragraph first = NewParagraph(font, "one");
            Paragraph second = NewParagraph(font, "two");
            List<Paragraph> both = new List<Paragraph> {first, second};
            TextFlow flow = Flow(pdf);
            if (gap < 0f) {
                flow.Add(both);
            } else {
                flow.Add(both, gap);
            }
            flow.DrawOn(new List<Page>());
            float want = gap;
            if (gap < 0f) {
                float step = font.GetBodyHeight(font.GetSize()) + font.GetLineGap(font.GetSize());
                want = step - font.GetBodyHeight(font.GetSize()) + step;  // An empty line, and the line gap
            }
            TestSupport.AssertNear(want, second.GetY1() - first.GetY2(), TestSupport.DELTA);
        }
    }
}
}
