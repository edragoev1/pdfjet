/*
 * Path.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;

namespace PDFjet.NET {
/// <summary>
/// Used to create path objects.
/// The path objects may consist of lines, splines or both.
///
/// Please see Example_34 and Example_40.
/// </summary>
public class Path : IDrawable {
    private float[] color = new float[] {0f, 0f, 0f};
    private float width = 0.5f;
    private String pattern = "[] 0";
    private bool fillShape = false;
    private bool closed = false;
    private List<Point> points = null;
    private float xBox;
    private float yBox;
    private CapStyle lineCapStyle = CapStyle.BUTT;
    private JoinStyle lineJoinStyle = JoinStyle.MITER;

    /// <summary>
    /// The default constructor.
    /// </summary>
    public Path() {
        points = new List<Point>();
    }

    /// <summary>
    /// Adds a point to this path.
    /// </summary>
    /// <param name="point">the point to add.</param>
    /// <returns>this Path object.</returns>
    public Path Add(Point point) {
        points.Add(point);
        return this;
    }

    /// <summary>
    /// Sets the line dash pattern for this path.
    ///
    /// The line dash pattern controls the pattern of dashes and gaps used to stroke paths.
    /// It is specified by a dash array and a dash phase.
    /// The elements of the dash array are positive numbers that specify the lengths of
    /// alternating dashes and gaps.
    /// The dash phase specifies the distance into the dash pattern at which to start the dash.
    /// The elements of both the dash array and the dash phase are expressed in user space units.
    /// <code>
    /// Examples of line dash patterns:
    ///
    ///     "[Array] Phase"     Appearance          Description
    ///     _______________     _________________   ____________________________________
    ///
    ///     "[] 0"              -----------------   Solid line
    ///     "[3] 0"             ---   ---   ---     3 units on, 3 units off, ...
    ///     "[2] 1"             -  --  --  --  --   1 on, 2 off, 2 on, 2 off, ...
    ///     "[2 1] 0"           -- -- -- -- -- --   2 on, 1 off, 2 on, 1 off, ...
    ///     "[3 5] 6"             ---     ---       2 off, 3 on, 5 off, 3 on, 5 off, ...
    ///     "[2 3] 11"          -   --   --   --    1 on, 3 off, 2 on, 3 off, 2 on, ...
    /// </code>
    /// </summary>
    /// <param name="pattern">the line dash pattern.</param>
    /// <returns>this Path object.</returns>
    public Path SetStrokeDashPattern(String pattern) {
        this.pattern = pattern;
        return this;
    }

    /// <summary>
    /// Sets the stroke width that will be used to draw the lines and splines that are part of this path,
    /// 0.5 points unless set, as every line PDFjet draws by default (9.1.9); 0 is the thinnest
    /// line of the device, a pixel on a screen, faint or gone in print.
    /// </summary>
    /// <param name="width">the stroke width.</param>
    /// <returns>this Path object.</returns>
    public Path SetStrokeWidth(float width) {
        this.width = width;
        return this;
    }

    /// <summary>
    /// Sets the stroke color that will be used to draw this path.
    /// Color.transparent leaves it unchanged.
    /// </summary>
    /// <param name="color">the color specified as an integer.</param>
    /// <returns>this Path object.</returns>
    public Path SetStrokeColor(int color) {
        if (color == Color.transparent) {
            return this;
        }
        this.color = Util.ToRGB(color);
        return this;
    }

    /// <summary>Sets the stroke color that will be used to draw this path.</summary>
    /// <param name="rgbColor">the color as red, green and blue components from 0.0 to 1.0.</param>
    /// <returns>this Path object.</returns>
    public Path SetStrokeColor(float[] rgbColor) {
        this.color = Util.CopyOf(rgbColor);
        return this;
    }

    /// <summary>
    /// Sets whether a line is drawn from the last point of this path back to the first.
    /// </summary>
    /// <param name="closed">true to close the path.</param>
    /// <returns>this Path object.</returns>
    public Path SetClosed(bool closed) {
        this.closed = closed;
        return this;
    }

    /// <summary>
    /// Sets whether the shape of this path is filled with the stroke color instead of stroked.
    /// </summary>
    /// <param name="fillShape">true to fill the shape.</param>
    /// <returns>this Path object.</returns>
    public Path SetFillShape(bool fillShape) {
        this.fillShape = fillShape;
        return this;
    }

    /// <summary>
    /// Sets the line cap style.
    /// </summary>
    /// <param name="style">the cap style of this path.
    /// Supported values: CapStyle.BUTT, CapStyle.ROUND and CapStyle.PROJECTING_SQUARE</param>
    /// <returns>this Path object.</returns>
    public Path SetLineCapStyle(CapStyle style) {
        this.lineCapStyle = style;
        return this;
    }

    /// <summary>
    /// Returns the line cap style for this path.
    /// </summary>
    /// <returns>the line cap style for this path.</returns>
    public CapStyle GetLineCapStyle() {
        return this.lineCapStyle;
    }

    /// <summary>
    /// Sets the line join style.
    /// </summary>
    /// <param name="style">the line join style code. Supported values: JoinStyle.MITER, JoinStyle.ROUND and
    /// JoinStyle.BEVEL</param>
    /// <returns>this Path object.</returns>
    public Path SetLineJoinStyle(JoinStyle style) {
        this.lineJoinStyle = style;
        return this;
    }

    /// <summary>
    /// Returns the line join style.
    /// </summary>
    /// <returns>the line join style.</returns>
    public JoinStyle GetLineJoinStyle() {
        return this.lineJoinStyle;
    }

    IDrawable IDrawable.SetLocation(float x, float y) {
        return SetLocation(x, y);
    }

    /// <summary>
    /// Sets the location of this path: its points are drawn offset by x and y.
    /// </summary>
    /// <param name="x">the x offset.</param>
    /// <param name="y">the y offset.</param>
    /// <returns>this Path object.</returns>
    public Path SetLocation(float x, float y) {
        xBox = x;
        yBox = y;
        return this;
    }

    /// <summary>
    /// Scales the points of this path by the specified factor.
    /// </summary>
    /// <param name="factor">the factor used to scale the path.</param>
    /// <returns>this Path object.</returns>
    public Path ScaleBy(float factor) {
        // A point the path lists more than once is scaled once: (10, 10)
        // listed twice became (40, 40) (review of 12 October 2026, F9). Point
        // keeps the Equals of object, so the set holds the points by reference.
        HashSet<Point> scaled = new HashSet<Point>();
        foreach (Point point in points) {
            if (scaled.Add(point)) {
                point.x *= factor;
                point.y *= factor;
            }
        }
        return this;
    }

    /// <summary>
    /// Draws this path on the specified page. If fillShape is set the shape is
    /// filled with the stroke color; otherwise the path is stroked with its
    /// width, dash pattern, cap style and join style.
    /// </summary>
    /// <param name="page">the page to draw this path on.</param>
    /// <returns>x and y coordinates of the bottom right corner of this component.</returns>
    public float[] DrawOn(Page page) {
        if (page == null) {     // Measured, not drawn
            float xMost = 0f;
            float yMost = 0f;
            foreach (Point point in points) {
                xMost = Math.Max(xMost, point.x + xBox);
                yMost = Math.Max(yMost, point.y + yBox);
            }
            return new float[] {xMost, yMost};
        }
        // The points are drawn offset by the location, as copies: the path
        // keeps its own points, which can be in it more than once.
        List<Point> offset = new List<Point>(points.Count);
        float xMax = 0f;
        float yMax = 0f;
        foreach (Point point in points) {
            Point copy = new Point(point.x + xBox, point.y + yBox, point.controlPoint);
            offset.Add(copy);
            xMax = Math.Max(xMax, copy.x);
            yMax = Math.Max(yMax, copy.y);
        }

        // A path carries no text, so it is decorative content. Its pen is its
        // own, and the page is left with the one it had.
        page.AddArtifactBMC();
        page.SaveGraphicsState();
        if (fillShape) {
            page.SetBrushColor(color);
            page.DrawPath(offset, PathOperator.FILL);
        } else {
            page.SetPenWidth(width);
            page.SetPenColor(color);
            page.SetStrokeDashPattern(pattern);
            page.SetLineCapStyle(lineCapStyle);
            page.SetLineJoinStyle(lineJoinStyle);
            if (closed) {
                page.DrawPath(offset, PathOperator.CLOSE_AND_STROKE);
            } else {
                page.DrawPath(offset, PathOperator.STROKE);
            }
        }
        page.RestoreGraphicsState();
        page.AddEMC();

        return new float[] {xMax, yMax};
    }
}   // End of Path.cs
}   // End of namespace PDFjet.NET
