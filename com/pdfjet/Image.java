/*
 * Image.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.*;
import java.util.*;

/**
 * Used to create image objects and draw them on a page.
 * The image type can be one of the following:
 *     ImageType.JPG, ImageType.PNG, ImageType.BMP or ImageType.WEBP
 *
 * Please see Example_32 and Example_14.
 */
final public class Image implements Drawable {
    /** The object number of the image. */
    protected int objNumber;
    // The PDF the image was added to, or null for an image of an existing PDF.
    private PDF pdf;

    /** The x coordinate of the image on the page. */
    protected float x = 0f; // Position of the image on the page
    /** The y coordinate of the image on the page. */
    protected float y = 0f;
    /** The width of the image. */
    protected float w;      // Image width
    /** The height of the image. */
    protected float h;      // Image height
    // The pixels of the image across and down, which the image object is
    // written with: a float holds every whole number only up to 2^24.
    private int pixelWidth;
    private int pixelHeight;

    /** The URI opened when the image is clicked. */
    protected String uri;
    /** The destination key used by the GoTo action. */
    protected String key;

    private int degrees = 0;
    private boolean flipUpsideDown = false;
    // The Exif orientation of a JPEG, 2 to 8, or 0; w and h are its size as seen.
    private int orientation = 0;
    // True for a CMYK JPEG that Adobe software wrote, with its inks inverted.
    private boolean invertedInks = false;
    // Its pixels are mixed when it is drawn larger, which PDF/A does not allow.
    private boolean interpolated = false;
    // The /Mask of the transparent color of a grayscale or truecolor PNG, or
    // null.
    private int[] colorKeyMask;
    // The colors of a pixel of a PNG whose stream is its IDAT data, for the
    // /DecodeParms that undo the PNG filters of its rows, or 0.
    private int decodeColors;
    // The colors of the /Indexed color space of a palette PNG, or null.
    private byte[] palette;
    private byte[] recolor;     // The function of the colors of a JPEG, or null: see ImageData

    private String language = null;
    private String actualText = null;
    private String altDescription = null;

    /**
     * Convenience constructor for the Image class.
     *
     * @param pdf the PDF to which we add this image.
     * @param filePath the file path to the image file.
     * @throws Exception  If an input or output exception occurred
     */
    public Image(PDF pdf, String filePath) throws Exception {
        this(pdf, new FileInputStream(filePath));
    }

    /**
     * The main constructor for the Image class.
     *
     * @param pdf the PDF to which we add this image.
     * @param inputStream the input stream to read the image from.
     * @throws Exception  If an input or output exception occurred
     */
    public Image(PDF pdf, InputStream inputStream) throws Exception {
        this(pdf, Content.getFromStream(inputStream));
    }

    /**
     * Creates an image from the bytes of a PNG, JPEG, BMP or WebP file already in
     * memory, without copying them as a stream would. The image is written
     * to the PDF before the constructor returns, so the bytes can be reused
     * after it.
     *
     * @param pdf the PDF to which we add this image.
     * @param bytes the bytes of the image file.
     * @throws Exception  If the bytes are not a PNG, JPEG, BMP or WebP file
     */
    public Image(PDF pdf, byte[] bytes) throws Exception {
        this.pdf = pdf;
        decode(bytes, pdf, null);
    }

    /**
     * Creates an image of image data read once, for the images of many PDFs:
     * it is written to the PDF as it was read, without reading the file
     * again. The data is not changed, so other PDFs can take it, at the same
     * time too.
     *
     * @param pdf the PDF to which we add this image.
     * @param data the image data.
     * @throws Exception  If the PDF cannot hold the image
     */
    public Image(PDF pdf, ImageData data) throws Exception {
        this.pdf = pdf;
        use(data, pdf, null);
    }

    /**
     * Constructor used to attach images to existing PDF.
     *
     * @param objects the map to which we add this image.
     * @param inputStream the input stream to read the image from.
     * @throws Exception  If an input or output exception occurred
     */
    public Image(List<PDFobj> objects, InputStream inputStream) throws Exception {
        this(objects, Content.getFromStream(inputStream));
    }

    private Image() {
    }

    private Image(List<PDFobj> objects, byte[] bytes) throws Exception {
        decode(bytes, null, objects);
    }

    // Decodes the JPEG, PNG, BMP or WebP file and adds the image: to the objects
    // of an existing PDF when there are objects, or else to the pdf. The
    // bytes are written at once, so they are not copied.
    private void decode(byte[] bytes, PDF pdf, List<PDFobj> objects) throws Exception {
        use(new ImageData(bytes, false), pdf, objects);
    }

    // Adds the image of the data: to the objects of an existing PDF when there
    // are objects, or else to the pdf.
    private void use(ImageData d, PDF pdf, List<PDFobj> objects) throws Exception {
        setPixels(d.pixelWidth, d.pixelHeight);
        colorKeyMask = d.colorKeyMask;
        decodeColors = d.decodeColors;
        palette = d.palette;
        invertedInks = d.invertedInks;
        interpolated = d.interpolated;
        recolor = d.recolor;
        if (d.colorSpace != null) {
            add(pdf, objects, d.data, d.alpha, d.imageType, d.colorSpace, d.bitsPerComponent);
        }
        setPhysicalSize(d.physicalWidth, d.physicalHeight);
        setOrientation(d.orientation);
    }

    // Adds the image of the data to the objects of a PDF that was read, and
    // returns the number of its object.
    static int addToObjects(List<PDFobj> objects, ImageData data) {
        Image image = new Image();
        try {
            image.use(data, null, objects);
        } catch (RuntimeException e) {
            throw e;
        } catch (Exception e) {
            throw new IllegalStateException(e);
        }
        return image.objNumber;
    }

    // Returns the lines that turn an image of the Exif orientation of the data,
    // or "" for one that is upright.
    static String orientationMatrix(ImageData data) {
        return (data.orientation < 2 || data.orientation > 8) ? "" : ORIENTATION_MATRICES[data.orientation];
    }

    // Adds the image to the objects when there are any, or else to the pdf.
    private void add(
            PDF pdf,
            List<PDFobj> objects,
            byte[] data,
            byte[] alpha,
            ImageType imageType,
            String colorSpace,
            int bitsPerComponent) throws Exception {
        if (objects != null) {
            addImageToObjects(objects, data, alpha, imageType, colorSpace, bitsPerComponent);
        } else {
            addImage(pdf, data, alpha, imageType, colorSpace, bitsPerComponent);
        }
    }

    // The number of the key, which is a number in decimal, with an exponent
    // or not, in the four ports: Java read 100f and hex, C# white space and
    // Infinity, Go inf, and Swift took any other text for 0 (review of
    // 17 October 2026). One past a double is its infinity. It is a pixel or
    // more: -5 and 0 were written as they were.
    private static double sizeOf(PDFobj obj, String key) {
        String value = copiedValue(obj, key);
        if (!Util.isDecimalNumber(value)) {
            throw new IllegalArgumentException("The " + key + " of the image object is not a number: " + value);
        }
        double number = Double.parseDouble(value);
        if ((int) number < 1) {
            throw new IllegalArgumentException(
                    "The " + key + " of the image object is not a positive number: " + value);
        }
        return number;
    }

    // The value of the key of the image object, read from the object it
    // refers to when it is a reference, which ISO 32000-1 7.3.10 allows:
    // /Width 4 0 R was taken for 4.
    private static String copiedValue(PDFobj obj, String key) {
        List<String> tokens = obj.valueTokens(key);
        if (PDF.isReference(tokens, 0)) {
            PDFobj value = (obj.readObjects != null) ? obj.readObjects.get(Integer.parseInt(tokens.get(0))) : null;
            if (value == null) {
                throw new IllegalArgumentException(
                        "The image refers to another object of the PDF it was read from, "
                        + "which is not copied with it: " + key + " " + String.join(" ", tokens));
            }
            tokens = PDF.valueOf(value);
        }
        return String.join(" ", tokens);
    }

    // The value of the key of the image object, one of the values it can
    // have, or "" when it has none: a value that is not one, as
    // /BitsPerComponent ], was written as it was read.
    private static String copiedEntry(PDFobj obj, String key, String... values) {
        String value = copiedValue(obj, key);
        if (!value.isEmpty() && !Arrays.asList(values).contains(value)) {
            throw new IllegalArgumentException("The " + key + " of the image object is not "
                    + String.join(", ", Arrays.asList(values).subList(0, values.length - 1))
                    + " or " + values[values.length - 1] + ": " + value);
        }
        return value;
    }

    // The /BitsPerComponent of the image object, or "" when it has none.
    private static String copiedBitsPerComponent(PDFobj obj) {
        return copiedEntry(obj, "/BitsPerComponent", "1", "2", "4", "8", "16");
    }

    // The /SMaskInData of the image object, which says a JPEG 2000 image has
    // its alpha in its data, or "" when it has none.
    private static String copiedSMaskInData(PDFobj obj) {
        return copiedEntry(obj, "/SMaskInData", "0", "1", "2");
    }

    // The filters of the image object, which are names: a string was written
    // as it was read, not encrypted when the document is.
    private static List<String> copiedFilters(PDFobj obj) {
        List<String> filters = obj.getFilters();
        for (String filter : filters) {
            if (!filter.startsWith("/")) {
                throw new IllegalArgumentException(
                        "The /Filter of the image object is not a name or an array of names: "
                        + String.join(" ", filters));
            }
        }
        return filters;
    }

    // The filters of ISO 32000-1 Table 6 that a PDF/A document can hold: not
    // LZWDecode, which ISO 19005 forbids, or Crypt.
    private static final List<String> PDFA_FILTERS = Arrays.asList("/ASCIIHexDecode", "/ASCII85Decode",
            "/FlateDecode", "/RunLengthDecode", "/CCITTFaxDecode", "/JBIG2Decode", "/DCTDecode", "/JPXDecode");

    // Fails a PDF/A document that cannot hold the filters of the image object
    // or of its masks: an image of LZWDecode, which older scans have, was
    // copied into it as it was. The image is not decoded and compressed
    // again, as PDFjet does not decode LZW.
    private static void checkPDFAFilters(PDF pdf, PDFobj obj) {
        Compliance level = pdf.getCompliance();
        if (level == Compliance.PDF_1_7 || level == Compliance.PDF_UA_1) {
            return;
        }
        List<PDFobj> images = new ArrayList<PDFobj>();
        images.add(obj);
        for (String key : new String[] {"/SMask", "/Mask"}) {
            List<String> tokens = obj.valueTokens(key);
            if (PDF.isReference(tokens, 0) && obj.readObjects != null) {
                PDFobj mask = obj.readObjects.get(Integer.parseInt(tokens.get(0)));
                if (mask != null) {
                    images.add(mask);
                }
            }
        }
        for (PDFobj image : images) {
            for (String filter : copiedFilters(image)) {
                if (!PDFA_FILTERS.contains(filter)) {
                    pdf.fail(new IllegalStateException("A document of " + level
                            + " cannot hold an image compressed with "
                            + filter + ": PDF/A forbids LZWDecode, Crypt and the filters that are not standard."));
                }
            }
        }
    }

    /**
     * Creates new image from PDFobj, an image object of a PDF that was read.
     * Its soft mask, the alpha of a PNG, and its mask, a color key or a
     * stencil, are copied with it.
     *
     * @param pdf the PDF
     * @param obj the PDFobj
     * @throws Exception if can not parse the width or height
     */
    public Image(PDF pdf, PDFobj obj) throws Exception {
        this.pdf = pdf;
        setPixels((int) sizeOf(obj, "/Width"), (int) sizeOf(obj, "/Height"));
        // The soft mask, the alpha of a PNG, and the mask, a color key or a
        // stencil, are copied with the image: they were left out, and a logo
        // on a transparent background was drawn on a solid box (22 October
        // 2026)
        // A PDF/A document refuses a copied image it cannot hold, as it does
        // an image made from a file: a soft mask went into PDF/A-1 once masks
        // were copied, and a CMYK image, or one of 16 bits, always had (the
        // review of 28 October 2026)
        // A JPEG 2000 image with its alpha in its data has transparency too.
        List<String> softMaskTokens = obj.valueTokens("/SMask");
        String smaskInData = copiedSMaskInData(obj);
        boolean hasSoftMask = (!softMaskTokens.isEmpty()
                && !(softMaskTokens.size() == 1 && softMaskTokens.get(0).equals("/None")))
                || (!smaskInData.isEmpty() && !smaskInData.equals("0"));
        checkPDFA(pdf, hasSoftMask ? new byte[0] : null,
                obj.valueTokens("/ColorSpace").contains("/DeviceCMYK") ? "DeviceCMYK" : "",
                bitsOf(obj));
        checkPDFAFilters(pdf, obj);
        int softMask = copiedMask(pdf, obj, "/SMask");
        int mask = 0;
        List<String> maskArray = obj.valueTokens("/Mask");
        if (maskArray.contains("R")) {
            mask = copiedMask(pdf, obj, "/Mask");
            maskArray = new ArrayList<String>();
        }
        appendImageObject(pdf, obj, softMask, mask, maskArray);
        pdf.images.add(this);
        objNumber = pdf.getObjNumber();
    }

    // The bits per component of an image copied from another PDF, or 0.
    private static int bitsOf(PDFobj obj) {
        try {
            return Integer.parseInt(copiedBitsPerComponent(obj));
        } catch (NumberFormatException e) {
            return 0;
        }
    }

    // Copies the image that the key of the image refers to, its soft mask or
    // its stencil mask, from the PDF it was read from, and returns its number
    // in this PDF, or 0 when the image has none.
    private static int copiedMask(PDF pdf, PDFobj obj, String key) throws Exception {
        List<String> tokens = obj.valueTokens(key);
        if (tokens.isEmpty() || (tokens.size() == 1 && tokens.get(0).equals("/None"))) {
            return 0;
        }
        if (tokens.size() != 3 || !tokens.get(2).equals("R") || !tokens.get(0).matches("[0-9]{1,9}")) {
            throw new IllegalArgumentException(
                    "The " + key + " of the image is not a reference to an image: " + String.join(" ", tokens));
        }
        PDFobj mask = (obj.readObjects != null) ? obj.readObjects.get(Integer.parseInt(tokens.get(0))) : null;
        if (mask == null) {
            throw new IllegalArgumentException(
                    "The image refers to another object of the PDF it was read from, "
                    + "which is not copied with it: " + key + " " + String.join(" ", tokens));
        }
        if (!mask.getValue("/Subtype").equals("/Image")) {
            throw new IllegalArgumentException(
                    "The " + key + " of the image is not an image: " + String.join(" ", tokens));
        }
        if (!mask.valueTokens("/SMask").isEmpty() || !mask.valueTokens("/Mask").isEmpty()) {
            throw new IllegalArgumentException("The " + key + " of the image has a mask of its own.");
        }
        sizeOf(mask, "/Width");
        sizeOf(mask, "/Height");
        appendImageObject(pdf, mask, 0, 0, new ArrayList<String>());
        return pdf.getObjNumber();
    }

    // Writes an image object copied from another PDF, with the numbers of its
    // soft mask and its stencil mask in this PDF, or 0, or the array of its
    // color key mask.
    private static void appendImageObject(
            PDF pdf, PDFobj obj, int softMask, int mask, List<String> maskArray) throws Exception {
        // The values copied as they are, but for their strings, encrypted when
        // the document is, as the palette of an /Indexed color space; and the
        // stream, encrypted too (review of 11 October 2026, #11)
        List<String> colorSpace = obj.valueTokens("/ColorSpace");
        List<String> decodeParms = obj.copiedDecodeParms();
        List<String> decode = obj.valueTokens("/Decode");
        List<String> matte = obj.valueTokens("/Matte");
        for (List<String> tokens : Arrays.asList(colorSpace, decodeParms, decode, matte, maskArray)) {
            if (tokens.contains("R")) {
                throw new IllegalArgumentException(
                        "The image refers to another object of the PDF it was read from, "
                        + "which is not copied with it: " + String.join(" ", tokens));
            }
        }
        // A /Filter in an object that cannot be read was written as no filter,
        // and the compressed samples taken for the image's own
        int i = obj.dict.indexOf("/Filter") + 1;
        if (i > 0 && PDF.isReference(obj.dict, i)) {
            int number = Integer.parseInt(obj.dict.get(i));
            if (obj.readObjects == null || obj.readObjects.get(number) == null) {
                throw new IllegalArgumentException(
                        "The image refers to another object of the PDF it was read from, "
                        + "which is not copied with it: " + String.join(" ", obj.dict.subList(i, i + 3)));
            }
        }
        // An image object with no stream is refused before anything of it is
        // written: it was half written, and complete() then wrote a corrupt
        // PDF; and /Filter and /BitsPerComponent are written only when it has
        // them, an empty value took the next key for its own (review of 17
        // October 2026)
        if (obj.stream == null) {
            throw new IllegalArgumentException("The image object has no stream.");
        }
        String filters = filterValue(copiedFilters(obj));
        int width = (int) sizeOf(obj, "/Width");
        int height = (int) sizeOf(obj, "/Height");
        String bitsPerComponent = copiedBitsPerComponent(obj);
        String imageMask = copiedEntry(obj, "/ImageMask", "true", "false");
        String smaskInData = copiedSMaskInData(obj);    // The alpha of a JPEG 2000 image
        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /XObject\n");
        pdf.append("/Subtype /Image\n");
        appendIfAny(pdf, "/Filter", filters);
        pdf.append("/Width ");
        pdf.append(width);
        pdf.append('\n');
        pdf.append("/Height ");
        pdf.append(height);
        pdf.append('\n');
        pdf.appendCopiedValue("/ColorSpace", colorSpace);
        appendIfAny(pdf, "/BitsPerComponent", bitsPerComponent);
        pdf.appendCopiedValue("/DecodeParms", decodeParms);
        pdf.appendCopiedValue("/Decode", decode);
        pdf.appendCopiedValue("/Matte", matte);
        appendIfAny(pdf, "/ImageMask", imageMask);
        appendIfAny(pdf, "/SMaskInData", smaskInData);
        if (softMask != 0) {
            pdf.append("/SMask ");
            pdf.append(softMask);
            pdf.append(" 0 R\n");
        }
        if (mask != 0) {
            pdf.append("/Mask ");
            pdf.append(mask);
            pdf.append(" 0 R\n");
        }
        pdf.appendCopiedValue("/Mask", maskArray);
        byte[] stream = obj.stream;
        if (pdf.encryption != null) {
            stream = AES256.encrypt(stream, pdf.encryption.getKey());
        }
        pdf.appendStreamBody(stream);
    }

    // Returns the filters as the value of /Filter: a name, or an array of names
    // for more than one. A /Filter that is an object of its own was written as
    // its number, and the image could not be decoded.
    static String filterValue(List<String> filters) {
        if (filters.size() < 2) {
            return String.join("", filters);
        }
        return "[" + String.join(" ", filters) + "]";
    }

    // Writes the key and its value, when it has one
    private static void appendIfAny(PDF pdf, String key, String value) throws java.io.IOException {
        if (!value.isEmpty()) {
            pdf.append(key);
            pdf.append(" ");
            pdf.append(value);
            pdf.append("\n");
        }
    }

    // Sets the pixels of the image across and down, which it is drawn at, a
    // pixel to a point, unless the file asks for another size.
    private void setPixels(int width, int height) {
        this.pixelWidth = width;
        this.pixelHeight = height;
        this.w = width;
        this.h = height;
    }

    // Draws the image at the size the file asks for, when it asks for one: the
    // pHYs chunk of a PNG, the JFIF density of a JPEG or the pixels per metre
    // of a BMP. The width and the height are the pixels of the image until
    // here, which is what the image object of the PDF is written with, and are
    // the size it is drawn at from here on.
    private void setPhysicalSize(float width, float height) {
        if (width > 0f && height > 0f) {
            this.w = width;
            this.h = height;
        }
    }

    // Keeps the Exif orientation of a JPEG, which is drawn as it is meant to be
    // seen: turned a quarter of the way (5 to 8), its size as seen is its
    // height by its width. 1, upright as stored, is drawn as without one.
    private void setOrientation(int orientation) {
        if (orientation < 2 || orientation > 8) {
            return;
        }
        this.orientation = orientation;
        if (orientation >= 5) {
            float width = this.w;
            this.w = this.h;
            this.h = width;
        }
    }

    // Turn or flip the unit square of an image as stored into the image as
    // seen, for the Exif orientations 2 to 8.
    private static final String[] ORIENTATION_MATRICES = {
        null,
        null,
        "-1 0 0 1 1 0 cm\n",
        "-1 0 0 -1 1 1 cm\n",
        "1 0 0 -1 0 1 cm\n",
        "0 -1 -1 0 1 1 cm\n",
        "0 -1 1 0 0 1 cm\n",
        "0 1 1 0 0 0 cm\n",
        "0 1 -1 0 1 0 cm\n",
    };

    /**
     * Sets the location of this image on the page to (x, y).
     *
     * @param x the x coordinate of the top left corner of the image.
     * @param y the y coordinate of the top left corner of the image.
     * @return this Image object.
     */
    public Image setLocation(float x, float y) {
        this.x = x;
        this.y = y;
        return this;
    }

    /**
     * Scales this image by the specified factor.
     *
     * @param factor the factor used to scale the image.
     * @return this Image object.
     */
    public Image scaleBy(float factor) {
        return this.scaleBy(factor, factor);
    }

    /**
     * Scales this image by the specified width and height factor.
     * <p><i>Author:</i> <strong>Pieter Libin</strong>, pieter@emweb.be</p>
     *
     * @param widthFactor the factor used to scale the width of the image
     * @param heightFactor the factor used to scale the height of the image
     * @return this Image object.
     */
    public Image scaleBy(float widthFactor, float heightFactor) {
        this.w *= widthFactor;
        this.h *= heightFactor;
        return this;
    }

    /**
     * Resizes the image
     *
     * @param width the desired width
     * @return the image
     */
    public Image resizeWidth(float width) {
        float factor = width / getWidth();
        return this.scaleBy(factor, factor);
    }

    /**
     * Resizes the image
     *
     * @param height the desired height
     * @return the image
     */
    public Image resizeHeight(float height) {
        float factor = height / getHeight();
        return this.scaleBy(factor, factor);
    }

    /**
     * Sets the URI for the "click box" action.
     *
     * @param uri the URI
     * @return this Image object.
     */
    public Image setURIAction(String uri) {
        this.uri = uri;
        return this;
    }

    /**
     * Sets the destination key for the action.
     *
     * @param key the destination name.
     * @return this Image object.
     */
    public Image setGoToAction(String key) {
        this.key = key;
        return this;
    }

    /**
     * Rotates this image clockwise, as every rotation in PDFjet turns.
     *
     * @param degrees the angle: 0, 90, 180 or 270.
     * @return this Image object.
     * @throws Exception if the angle is not one of the four.
     */
    public Image setRotation(int degrees) throws Exception {
        if (degrees != 0 && degrees != 90 && degrees != 180 && degrees != 270) {
            throw new Exception("The rotation angle must be 0, 90, 180 or 270");
        }
        this.degrees = degrees;
        return this;
    }

    /**
     * Sets the alternate description of this image.
     *
     * @param altDescription the alternate description of the image.
     * @return this Image.
     */
    public Image setAltDescription(String altDescription) {
        this.altDescription = altDescription;
        return this;
    }

    /**
     * Sets the actual text for this image.
     *
     * @param actualText the actual text for the image.
     * @return this Image.
     */
    public Image setActualText(String actualText) {
        this.actualText = actualText;
        return this;
    }

    /**
     * Sets the language of this image.
     *
     * @param language the language, for example "en-US".
     * @return this Image.
     */
    public Image setLanguage(String language) {
        this.language = language;
        return this;
    }

    // Writes the matrix that scales the unit square of the image to a by d
    // and moves it to e, f: "a 0 0 d e f cm".
    private static void appendMatrix(Page page, float a, float d, float e, float f) {
        page.append(a);
        page.append(' ');
        page.append(0f);
        page.append(' ');
        page.append(0f);
        page.append(' ');
        page.append(d);
        page.append(' ');
        page.append(e);
        page.append(' ');
        page.append(f);
        page.append(" cm\n");
    }

    /**
     * Draws this image on the specified page.
     *
     * @param page the page to draw this image on.
     * @return x and y coordinates of the bottom right corner of this component.
     * @throws Exception If an input or output exception occurred
     */
    public float[] drawOn(Page page) throws Exception {
        // The corner of the image as it is drawn, turned or not: an image
        // turned a quarter of the way gave its corner unturned, and in a table
        // cell ran over the rows after it (review of 12 October 2026, F3)
        float[] corner = new float[] {x + getWidth(), y + getHeight()};
        if (page == null) {
            return corner;  // Measured, not drawn
        }
        if (pdf != null && page.pdf != pdf) {
            page.pdf.fail(new IllegalArgumentException("The image belongs to another PDF."));
        }
        if (w == 0f || h == 0f) {
            return corner;  // A zero size image paints nothing.
        }
        // A linked image is a Figure in the Link its annotation joins.
        StructElement link = null;
        if (uri != null || key != null) {
            link = page.beginLink();
        }
        page.addBDC(StructElem.FIGURE, language, actualText, altDescription);
        page.saveGraphicsState();

        if (degrees == 0) {
            appendMatrix(page, w, h, x, page.height - (y + h));
        } else if (degrees == 90) {
            appendMatrix(page, h, w, x, page.height - y);
            page.append("0 -1 1 0 0 0 cm\n");
        } else if (degrees == 180) {
            appendMatrix(page, w, h, x + w, page.height - y);
            page.append("-1 0 0 -1 0 0 cm\n");
        } else if (degrees == 270) {
            appendMatrix(page, h, w, x + h, page.height - (y + w));
            page.append("0 1 -1 0 0 0 cm\n");
        }

        if (flipUpsideDown) {
            page.append("1 0 0 -1 0 1 cm\n");
        }
        if (orientation != 0) {
            page.append(ORIENTATION_MATRICES[orientation]);
        }

        page.append("/Im");
        page.append(objNumber);
        page.append(" Do\n");

        page.restoreGraphicsState();

        // Turned a quarter of the way, the image is as wide as it is tall unturned
        if (degrees == 90 || degrees == 270) {
            page.setFigureBoundingBox(x, y, h, w);
        } else {
            page.setFigureBoundingBox(x, y, w, h);
        }
        page.addEMC();

        page.endLink(link);
        if (uri != null || key != null) {
            // The link covers the image as it is drawn, turned or not.
            boolean turned = degrees == 90 || degrees == 270;
            Annotation linkAnnotation = Annotation.link(
                    x, y, x + (turned ? h : w), y + (turned ? w : h),
                    uri, key, language, actualText, altDescription);
            linkAnnotation.linkElement = link;
            page.addAnnotation(linkAnnotation);
        }

        return corner;
    }

    /**
     * Returns the width of this image when drawn on the page, its height before
     * it is turned when it is turned a quarter of the way.
     * The scaling is take into account.
     *
     * @return w - the width of this image.
     */
    public float getWidth() {
        return (degrees == 90 || degrees == 270) ? this.h : this.w;
    }

    /**
     * Returns the height of this image when drawn on the page, its width before
     * it is turned when it is turned a quarter of the way.
     * The scaling is take into account.
     *
     * @return h - the height of this image.
     */
    public float getHeight() {
        return (degrees == 90 || degrees == 270) ? this.w : this.h;
    }

    // Asks for a picture that is smooth when it is drawn larger. On a page of a
    // PDF that was read, which may be a PDF/A, none is.
    private void appendInterpolate(PDF pdf) throws Exception {
        if (interpolated && !pdf.isPDFA()) {
            pdf.append("/Interpolate true\n");
        }
    }

    private void addSoftMask(
            PDF pdf,
            byte[] data,
            String colorSpace,
            int bitsPerComponent) throws Exception {
        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /XObject\n");
        pdf.append("/Subtype /Image\n");
        pdf.append("/Filter /FlateDecode\n");
        pdf.append("/Width ");
        pdf.append(pixelWidth);
        pdf.append('\n');
        pdf.append("/Height ");
        pdf.append(pixelHeight);
        pdf.append('\n');
        pdf.append("/ColorSpace /");
        pdf.append(colorSpace);
        pdf.append('\n');
        pdf.append("/BitsPerComponent ");
        pdf.append(bitsPerComponent);
        pdf.append('\n');
        appendInterpolate(pdf);

        byte[] buf = data;
        if (pdf.encryption != null) {
            buf = AES256.encrypt(data, pdf.encryption.getKey());
        }
        pdf.appendStreamBody(buf);
        objNumber = pdf.getObjNumber();
    }

    // Adds the function of the colors of a JPEG, and returns the number of its
    // object.
    private int addRecolorFunction(PDF pdf) throws Exception {
        pdf.newObj();
        pdf.append("<<\n/FunctionType 0\n/Domain [0 1 0 1 0 1]\n/Range [0 1 0 1 0 1]\n");
        pdf.append("/Size [17 17 17]\n/BitsPerSample 8\n/Filter /FlateDecode\n");
        byte[] buf = recolor;
        if (pdf.encryption != null) {
            buf = AES256.encrypt(recolor, pdf.encryption.getKey());
        }
        pdf.appendStreamBody(buf);
        return pdf.getObjNumber();
    }

    private void addImage(
            PDF pdf,
            byte[] data,
            byte[] alpha,
            ImageType imageType,
            String colorSpace,
            int bitsPerComponent) throws Exception {
        checkPDFA(pdf, alpha, colorSpace, bitsPerComponent);
        if (alpha != null) {
            addSoftMask(pdf, alpha, "DeviceGray", 8);
        }
        int function = (recolor != null) ? addRecolorFunction(pdf) : 0;
        pdf.newObj();
        pdf.append("<<\n");
        pdf.append("/Type /XObject\n");
        pdf.append("/Subtype /Image\n");
        if (imageType == ImageType.JPG) {
            pdf.append("/Filter /DCTDecode\n");
        } else if (imageType == ImageType.PNG || imageType == ImageType.BMP ||
                imageType == ImageType.WEBP) {
            pdf.append("/Filter /FlateDecode\n");
            if (alpha != null) {
                pdf.append("/SMask ");
                pdf.append(objNumber);
                pdf.append(" 0 R\n");
            } else if (colorKeyMask != null) {
                pdf.append("/Mask [");
                for (int i = 0; i < colorKeyMask.length; i++) {
                    pdf.append((i == 0) ? "" : " ");
                    pdf.append(colorKeyMask[i]);
                }
                pdf.append("]\n");
            }
        }
        pdf.append("/Width ");
        pdf.append(pixelWidth);
        pdf.append('\n');
        pdf.append("/Height ");
        pdf.append(pixelHeight);
        pdf.append('\n');
        if (palette != null) {
            byte[] colors = palette;
            if (pdf.encryption != null) {
                colors = AES256.encrypt(palette, pdf.encryption.getKey());
            }
            pdf.append("/ColorSpace [/Indexed /DeviceRGB ");
            pdf.append(palette.length / 3 - 1);
            pdf.append(" <");
            pdf.append(Util.toHexString(colors));
            pdf.append(">]\n");
        } else if (function != 0) {
            pdf.append("/ColorSpace [/DeviceN [/R /G /B] /DeviceRGB ");
            pdf.append(function);
            pdf.append(" 0 R <</Subtype /NChannel /Process <</ColorSpace /DeviceRGB /Components [/R /G /B]>>>>]\n");
        } else {
            pdf.append("/ColorSpace /");
            pdf.append(colorSpace);
            pdf.append('\n');
        }
        pdf.append("/BitsPerComponent ");
        pdf.append(bitsPerComponent);
        pdf.append('\n');
        appendInterpolate(pdf);
        if (colorSpace.equals("DeviceCMYK") && invertedInks) {
            // Adobe software, Photoshop among them, stores the inks inverted.
            pdf.append("/Decode [1.0 0.0 1.0 0.0 1.0 0.0 1.0 0.0]\n");
        }
        if (decodeColors != 0) {
            // The rows of a PNG, each with the filter type of its PNG filter.
            pdf.append("/DecodeParms <</Predictor 15 /Colors ");
            pdf.append(decodeColors);
            pdf.append(" /BitsPerComponent ");
            pdf.append(bitsPerComponent);
            pdf.append(" /Columns ");
            pdf.append(pixelWidth);
            pdf.append(">>\n");
        }

        byte[] buf = data;
        if (pdf.encryption != null) {
            buf = AES256.encrypt(data, pdf.encryption.getKey());
        }
        pdf.appendStreamBody(buf);
        pdf.images.add(this);
        objNumber = pdf.getObjNumber();
    }

    // Fails the document when it is PDF/A and cannot hold the image. Its output
    // intent is sRGB, an RGB profile, so its images are gray or RGB and not
    // CMYK, as ISO 19005 asks of a device color space. PDF/A-1 is PDF 1.4,
    // which has no soft masks, and 8 bits per component at most. Any other
    // document holds any image.
    private static void checkPDFA(PDF pdf, byte[] alpha, String colorSpace, int bitsPerComponent) {
        Compliance level = pdf.getCompliance();
        if (level == Compliance.PDF_1_7 || level == Compliance.PDF_UA_1) {
            return;
        }
        boolean pdfA1 = level == Compliance.PDF_A_1A || level == Compliance.PDF_A_1B;
        if (colorSpace.equals("DeviceCMYK")) {
            pdf.fail(new IllegalStateException("A document of " + level + " cannot hold a CMYK image: "
                    + "its output intent is sRGB, so its images are gray or RGB."));
        }
        if (pdfA1 && alpha != null) {
            pdf.fail(new IllegalStateException("A document of " + level + " cannot hold an image with transparency: "
                    + "PDF/A-1 has no soft masks, so its images are opaque."));
        }
        if (pdfA1 && bitsPerComponent > 8) {
            pdf.fail(new IllegalStateException("A document of " + level + " cannot hold an image of "
                    + bitsPerComponent + " bits per component: PDF/A-1 has 8 at most."));
        }
    }

    private void addSoftMask(
            List<PDFobj> objects,
            byte[] data,
            String colorSpace,
            int bitsPerComponent) {
        PDFobj obj = new PDFobj();
        obj.dict.add("<<");
        obj.dict.add("/Type");
        obj.dict.add("/XObject");
        obj.dict.add("/Subtype");
        obj.dict.add("/Image");
        obj.dict.add("/Filter");
        obj.dict.add("/FlateDecode");
        obj.dict.add("/Width");
        obj.dict.add(String.valueOf(pixelWidth));
        obj.dict.add("/Height");
        obj.dict.add(String.valueOf(pixelHeight));
        obj.dict.add("/ColorSpace");
        obj.dict.add("/" + colorSpace);
        obj.dict.add("/BitsPerComponent");
        obj.dict.add(String.valueOf(bitsPerComponent));
        obj.dict.add("/Length");
        obj.dict.add(String.valueOf(data.length));
        obj.dict.add(">>");
        obj.setStream(data);
        obj.number = objects.size() + 1;
        objects.add(obj);
        objNumber = obj.number;
    }

    // Adds the words, with a space between them, to the dictionary of the object.
    private static void addWords(PDFobj obj, String words) {
        for (String word : words.split(" ")) {
            obj.dict.add(word);
        }
    }

    private void addImageToObjects(
            List<PDFobj> objects,
            byte[] data,
            byte[] alpha,
            ImageType imageType,
            String colorSpace,
            int bitsPerComponent) {
        if (alpha != null) {
            addSoftMask(objects, alpha, "DeviceGray", 8);
        }
        int function = 0;
        if (recolor != null) {
            PDFobj made = new PDFobj();
            addWords(made, "<< /FunctionType 0 /Domain [ 0 1 0 1 0 1 ] /Range [ 0 1 0 1 0 1 ] "
                    + "/Size [ 17 17 17 ] /BitsPerSample 8 /Filter /FlateDecode /Length " + recolor.length + " >>");
            made.setStream(recolor);
            made.number = objects.size() + 1;
            objects.add(made);
            function = made.number;
        }
        PDFobj obj = new PDFobj();
        obj.dict.add("<<");
        obj.dict.add("/Type");
        obj.dict.add("/XObject");
        obj.dict.add("/Subtype");
        obj.dict.add("/Image");
        if (imageType == ImageType.JPG) {
            obj.dict.add("/Filter");
            obj.dict.add("/DCTDecode");
        } else if (imageType == ImageType.PNG || imageType == ImageType.BMP ||
                imageType == ImageType.WEBP) {
            obj.dict.add("/Filter");
            obj.dict.add("/FlateDecode");
            if (alpha != null) {
                obj.dict.add("/SMask");
                obj.dict.add(String.valueOf(objNumber));
                obj.dict.add("0");
                obj.dict.add("R");
            } else if (colorKeyMask != null) {
                obj.dict.add("/Mask");
                obj.dict.add("[");
                for (int value : colorKeyMask) {
                    obj.dict.add(String.valueOf(value));
                }
                obj.dict.add("]");
            }
        }
        obj.dict.add("/Width");
        obj.dict.add(String.valueOf(pixelWidth));
        obj.dict.add("/Height");
        obj.dict.add(String.valueOf(pixelHeight));
        obj.dict.add("/ColorSpace");
        if (palette != null) {
            obj.dict.add("[");
            obj.dict.add("/Indexed");
            obj.dict.add("/DeviceRGB");
            obj.dict.add(String.valueOf(palette.length / 3 - 1));
            obj.dict.add("<" + Util.toHexString(palette) + ">");
            obj.dict.add("]");
        } else if (function != 0) {
            addWords(obj, "[ /DeviceN [ /R /G /B ] /DeviceRGB " + function
                    + " 0 R << /Subtype /NChannel /Process << /ColorSpace /DeviceRGB /Components [ /R /G /B ] >> >> ]");
        } else {
            obj.dict.add("/" + colorSpace);
        }
        obj.dict.add("/BitsPerComponent");
        obj.dict.add(String.valueOf(bitsPerComponent));
        if (colorSpace.equals("DeviceCMYK") && invertedInks) {
            // Adobe software, Photoshop among them, stores the inks inverted.
            obj.dict.add("/Decode");
            obj.dict.add("[");
            obj.dict.add("1.0");
            obj.dict.add("0.0");
            obj.dict.add("1.0");
            obj.dict.add("0.0");
            obj.dict.add("1.0");
            obj.dict.add("0.0");
            obj.dict.add("1.0");
            obj.dict.add("0.0");
            obj.dict.add("]");
        }
        if (decodeColors != 0) {
            // The rows of a PNG, each with the filter type of its PNG filter.
            obj.dict.add("/DecodeParms");
            obj.dict.add("<<");
            obj.dict.add("/Predictor");
            obj.dict.add("15");
            obj.dict.add("/Colors");
            obj.dict.add(String.valueOf(decodeColors));
            obj.dict.add("/BitsPerComponent");
            obj.dict.add(String.valueOf(bitsPerComponent));
            obj.dict.add("/Columns");
            obj.dict.add(String.valueOf(pixelWidth));
            obj.dict.add(">>");
        }
        obj.dict.add("/Length");
        obj.dict.add(String.valueOf(data.length));
        obj.dict.add(">>");
        obj.setStream(data);
        obj.number = objects.size() + 1;
        objects.add(obj);
        objNumber = obj.number;
    }

    /**
     * Resizes this image
     *
     * @param page the PDF page
     * @param keepAspectRatio flag
     */
    public void resizeToFit(Page page, boolean keepAspectRatio) {
        // The page fits the image as it is drawn, turned or not
        float across = (page.width - x) / getWidth();
        float down = (page.height - y) / getHeight();
        if (keepAspectRatio) {
            this.scaleBy(Math.min(across, down));
        } else if (degrees == 90 || degrees == 270) {
            this.scaleBy(down, across);
        } else {
            this.scaleBy(across, down);
        }
    }

    /**
     * Sets whether this image is drawn upside down.
     *
     * @param flipUpsideDown true to draw this image upside down.
     * @return this Image object.
     */
    public Image setFlipUpsideDown(boolean flipUpsideDown) {
        this.flipUpsideDown = flipUpsideDown;
        return this;
    }

    /** Returns the type of the image from its first bytes. */
    static ImageType typeOf(byte[] bytes) throws Exception {
        if (bytes.length >= 4 && (bytes[0] & 0xFF) == 0x89 && bytes[1] == 'P' && bytes[2] == 'N' && bytes[3] == 'G') {
            return ImageType.PNG;
        }
        if (bytes.length >= 2 && (bytes[0] & 0xFF) == 0xFF && (bytes[1] & 0xFF) == 0xD8) {
            return ImageType.JPG;
        }
        if (bytes.length >= 2 && bytes[0] == 'B' && bytes[1] == 'M') {
            return ImageType.BMP;
        }
        if (WebPImage.isWebP(bytes, bytes.length)) {
            return ImageType.WEBP;
        }
        throw new Exception("The image is not a PNG, JPEG, BMP or WebP file.");
    }
}   // End of Image.java
