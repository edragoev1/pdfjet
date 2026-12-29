/*
 * PDFobj.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.io.ByteArrayOutputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.HashSet;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.Set;
import java.util.zip.DataFormatException;

/**
 * An object of a PDF that was read with PDF.read, which holds the tokens of
 * its dictionary and its stream. See Example_34, Example_48 and Example_50.
 */
public class PDFobj {
    /** The object number. */
    int number;           // The object number
    /** The byte offset of the object. */
    int offset;           // The object offset
    /** Where the object ends at the latest. */
    int end;
    /** The offset up to which its tokens were read. */
    int read;
    /** The tokens of the object dictionary. */
    List<String> dict;
    /** The byte offset of the stream. */
    int streamOffset;
    /** The compressed stream. */
    byte[] stream;        // The compressed stream
    /** The decompressed data. */
    byte[] data;          // The decompressed data
    /** True while the stream is to be decoded when the data is first asked for. */
    boolean undecoded;
    /** What the streams of the PDF this object was read from may still decode to. */
    DecodeBudget budget;
    /** The number of the graphics state resource, or -1. */
    int gsNumber = -1;
    /** True for the catalog that the trailer's /Root names. */
    boolean root;
    /** True for the information dictionary that the trailer's /Info names. */
    boolean info;
    /** A font added to the objects, filled in when they are added to a PDF. */
    Font font;
    /**
     * The /Resources a page inherits from the page tree, when it is a large
     * dictionary in a node: shared by the pages under the node, not copied
     * into each (see PDF.addInheritedEntries), and never changed.
     */
    List<String> inheritedResources;
    int inheritedFrom;      // The number of that node
    // The objects of the PDF it was read from, by number, for the masks of an
    // image copied into another PDF; null for an object not read
    Map<Integer, PDFobj> readObjects;
    // The number in the PDF being written of an object that a page that was
    // read uses, like a stamp: this object stands for it among the objects,
    // and only merge reads the number
    int writtenNumber;
    // The group of the document that this object, a copy of it in the objects
    // of pages that were read, is: addObjects lists it in the /OCProperties,
    // and merge takes the group for it
    OptionalContentGroup group;
    // The annotation of a page that was read that this object stands for,
    // written when the PDF is completed under the number it is given then
    Annotation annotation;
    // The destinations added to the page read from a PDF that this object
    // is, which a link goes to under the number the page is written with
    final List<Destination> destinations = new ArrayList<Destination>();

    /**
     * Creates an object with an empty dictionary.
     */
    PDFobj() {
        this.dict = new ArrayList<String>();
    }

    /**
     * Returns the PDFobj number.
     *
     * @return the PDFobj number.
     */
    public int getNumber() {
        return this.number;
    }

    /**
     * Returns the object dictionary.
     *
     * @return the object dictionary.
     */
    public List<String> getDict() {
        return this.dict;
    }

    /**
     * Returns the uncompressed stream data. A stream that is not a
     * cross-reference or an object stream is decoded the first time its data
     * is asked for, and the data is kept in the object: the first call
     * changes the object, so two threads do not call it at once on the same
     * object. The streams of one PDF that {@code read} returns share a budget
     * of 256 MiB of decoded data, {@code MAX_DECODED_TOTAL}: a stream past
     * what is left of it, or one that cannot be decoded, has no data.
     *
     * @return the uncompressed stream data, or null when there is none.
     */
    public byte[] getData() {
        if (undecoded) {
            // A stream that is not a cross-reference or an object stream is
            // decoded when its data is first asked for, not when the PDF is
            // read, so that reading a PDF of large images takes the memory
            // of none of them.
            undecoded = false;
            try {
                data = decodeStream();
            } catch (Exception e) {
                data = null;    // A stream that cannot be decoded has no data.
            }
        }
        return this.data;
    }

    /**
     * What all the streams of one PDF may decode to together, 256 MiB: a PDF
     * of a few megabytes can hold hundreds of streams that each decode to
     * hundreds of megabytes, and each one alone is within the limit of a
     * stream. Not final, for the tests.
     */
    static int MAX_DECODED_TOTAL = Decompressor.MAX_DECODED_LENGTH;

    /**
     * How many times the length of a PDF the reader may read in all to find
     * the objects that its cross-reference sections list and the endstream of
     * the streams whose /Length is wrong. Each of those reads ends where its
     * object does, but a PDF can list one object many times, and the last
     * object of a section ends at the end of the PDF.
     */
    static final int READ_PER_BYTE = 8;

    // The bytes of a PDF for each object of its object streams that takes
    // nothing of the budget, as many as a PDF of its length can hold of its own;
    // those past them take PDF.OBJECT_COST of it. Each one took it, and a real PDF of 5 MB
    // of 1.1 million objects was refused (review of 12 October 2026, R32).
    static final int BYTES_PER_FREE_OBJECT = 8;

    /**
     * What the streams of one PDF may still decode to, shared by its objects.
     * It also holds what the reader may still read of the PDF, READ_PER_BYTE
     * times its length, so that no PDF is read in more than linear time:
     * thousands of streams with a wrong /Length and no endstream each searched
     * to the end of the PDF.
     */
    static final class DecodeBudget {
        int left = MAX_DECODED_TOTAL;
        int readLeft;
        int freeObjects;

        DecodeBudget(int size) {
            this.readLeft = (int) Math.min((long) READ_PER_BYTE * size, Integer.MAX_VALUE);
            this.freeObjects = size / BYTES_PER_FREE_OBJECT;
        }
    }

    /** The error of a PDF whose streams decode to more than the budget together. */
    static final class DecodedTotalException extends Exception {
        private static final long serialVersionUID = 1L;
        DecodedTotalException() {
            super("the streams of the PDF decode to more than " + MAX_DECODED_TOTAL + " bytes together");
        }
    }

    /**
     * Copies the stream from the buffer, and decodes it with the filters of
     * its /Filter entry.
     *
     * @param buf the PDF bytes.
     * @param length the length of the stream.
     * @throws Exception if the stream cannot be decoded.
     */
    void setStreamAndData(byte[] buf, int length, DecodeBudget budget) throws Exception {
        setStreamAndData(buf, length, null, budget);
    }

    // Copies the stream from the buffer, decrypts it when the PDF is encrypted,
    // and decodes it with the filters of its /Filter entry. The decrypted
    // stream replaces the encrypted one, so that it can be copied.
    void setStreamAndData(byte[] buf, int length, Decryptor decryptor, DecodeBudget budget) throws Exception {
        if (this.stream == null) {
            this.budget = budget;
            int actual = streamLength(buf, streamOffset, length, end, budget);
            if (actual != length) {
                length = actual;
                setLength(length);
            }
            // A /Length the PDF does not have is checked before the stream is
            // made, so that a file of a few bytes that says its stream is a
            // gigabyte takes no memory.
            if (length < 0 || streamOffset < 0 || length > buf.length - streamOffset) {
                throw new Exception("The stream of an object is not in the PDF.");
            }
            this.stream = new byte[length];
            System.arraycopy(buf, streamOffset, stream, 0, length);
            if (decryptor != null) {
                this.stream = decryptor.decryptStream(this, stream);
                setLength(stream.length);
            }
            String type = getValue("/Type");
            if (type.equals("/XRef") || type.equals("/ObjStm")) {
                this.data = decodeStream();     // The objects in it are read now
            } else {
                this.undecoded = true;
            }
        }
    }

    // Returns the decoded stream. A cross-reference stream or an object stream
    // that cannot be decoded throws, as the objects in it cannot be read. Any
    // other stream that cannot be decoded, like an image or the content of a
    // page that is cut short, has no data: the rest of the PDF is read, and a
    // merge copies the stream as it is.
    private byte[] decodeStream() throws Exception {
        String type = getValue("/Type");
        if (type.equals("/XRef") || type.equals("/ObjStm")) {
            try {
                return decode(stream);
            } catch (Exception e) {
                if (budget != null && budget.left < Decompressor.MAX_DECODED_LENGTH &&
                        e.getMessage() != null && e.getMessage().contains("decodes to more than")) {
                    throw new DecodedTotalException();
                }
                throw e;
            }
        }
        try {
            return decode(stream);
        } catch (DataFormatException e) {
            return null;
        }
    }

    // Returns the length of the stream that starts at the offset. It is the
    // /Length when the endstream keyword follows it, as it must; when it does
    // not -- a /Length that is missing, too short or too long -- the stream
    // ends at the end of line before the next endstream, as MuPDF and pdf.js
    // read it. A stream with no endstream after it keeps its /Length.
    //
    // The endstream is looked for before end, where the object ends at the
    // latest, and within what is left of what the budget may read: a PDF of
    // thousands of streams with a wrong /Length and no endstream was searched
    // to its end for each of them. A search the budget does not finish keeps
    // the /Length too.
    static int streamLength(byte[] buf, int offset, int length, int end, DecodeBudget budget) {
        if (offset < 0 || offset > buf.length || endstreamAfter(buf, offset, length, budget) != -1) {
            return length;
        }
        end = (int) Math.max(Math.min(Math.min(end, buf.length), (long) offset + budget.readLeft), offset);
        int found = endstreamOf(buf, offset, end);
        if (found == -1) {
            found = PDF.indexOf(buf, "endstream", offset, end);
        }
        if (found == -1) {
            budget.readLeft -= end - offset;
            return length;
        }
        budget.readLeft -= found - offset;
        if (found > offset && buf[found - 1] == '\n') {
            found--;
        }
        if (found > offset && buf[found - 1] == '\r') {
            found--;
        }
        return found - offset;
    }

    // Returns the offset of the endstream keyword that ends the stream that
    // starts at from, before to, or -1: the first endstream that ends no stream
    // nested in it, as the stream of an embedded PDF, unfiltered, holds objects
    // and streams of its own, each a stream keyword after a dictionary and an
    // endstream, and the first endstream would cut it short. The endstream is
    // the stream's only when every object that started in the stream has
    // ended: one inside an object still open is that object's, whose stream
    // keyword was not found, and the search gives up, -1, for the caller to
    // read the stream as before.
    static int endstreamOf(byte[] buf, int from, int to) {
        to = Math.min(to, buf.length);
        int streams = 0;
        int objects = 0;
        for (int i = Math.max(from, 0); i < to; i++) {
            if (buf[i] == 's' && i + 6 <= to && PDF.startsWith(buf, i, "stream")) {
                if (i - 3 >= from && PDF.startsWith(buf, i - 3, "end")) {
                    if (streams == 0) {
                        return (objects == 0) ? i - 3 : -1;
                    }
                    streams--;
                } else if (opensStream(buf, i)) {
                    streams++;
                }
            } else if (buf[i] == 'e' && PDF.startsWith(buf, i, "endobj")) {
                if (objects > 0) {
                    objects--;
                }
            } else if (buf[i] >= '0' && buf[i] <= '9' && PDF.isObjectStart(buf, i)) {
                objects++;
                while (i < to && buf[i] != 'j') {     // Past the obj
                    i++;
                }
            }
        }
        return -1;
    }

    // Returns true when the stream keyword at the offset opens a stream: after
    // the >> of its dictionary and white space, and before an end of line, as
    // the syntax of a stream object has it.
    private static boolean opensStream(byte[] buf, int off) {
        int after = off + 6;
        if (after >= buf.length || (buf[after] != '\r' && buf[after] != '\n')) {
            return false;
        }
        int i = off - 1;
        while (i >= 0 && PDF.isWhiteSpace(buf[i])) {
            i--;
        }
        return i >= 1 && buf[i] == '>' && buf[i - 1] == '>';
    }

    // Returns the offset after the endobj keyword that follows the endstream
    // at the offset, after white space, or -1.
    static int endobjAfter(byte[] buf, int endstream) {
        int i = endstream + 9;
        while (i < buf.length && PDF.isWhiteSpace(buf[i])) {
            i++;
        }
        return PDF.startsWith(buf, i, "endobj") ? i + 6 : -1;
    }

    // Returns the offset of the endstream keyword that follows the /Length of
    // the stream at the offset, after white space, or -1. The white space is
    // taken from the budget, as streams whose /Length ends in the same run of
    // white space each read it.
    static int endstreamAfter(byte[] buf, int offset, int length, DecodeBudget budget) {
        if (offset < 0 || length < 0 || length > buf.length - offset) {
            return -1;
        }
        int i = offset + length;
        int end = (int) Math.min(buf.length, (long) i + Math.max(budget.readLeft, 0));
        while (i < end && PDF.isWhiteSpace(buf[i])) {
            i++;
        }
        budget.readLeft -= i - (offset + length);
        return PDF.startsWith(buf, i, "endstream") ? i : -1;
    }


    // Sets the /Length of the stream, replacing a reference to the length, and
    // adds it to a stream dictionary that has none.
    private void setLength(int length) {
        int i = dict.indexOf("/Length");
        if (i == -1) {
            int open = dict.indexOf("<<");
            if (open != -1) {
                dict.add(open + 1, String.valueOf(length));
                dict.add(open + 1, "/Length");
            }
            return;
        }
        if (i + 1 >= dict.size()) {
            return;
        }
        if (i + 3 < dict.size() && dict.get(i + 3).equals("R")) {
            dict.remove(i + 3);
            dict.remove(i + 2);
        }
        dict.set(i + 1, String.valueOf(length));
    }

    // Decodes the stream with each filter of its /Filter entry in turn. A
    // filter that is not supported, like DCTDecode, ends the decoding, and
    // the data is what the filters before it decoded.
    private byte[] decode(byte[] stream) throws Exception {
        List<String> filters = getFilters();
        byte[] decoded = stream;
        for (int i = 0; i < filters.size(); i++) {
            String filter = filters.get(i);
            if (filter.equals("/FlateDecode") || filter.equals("/Fl")) {
                decoded = applyDecodeParms(decoded(Decompressor.inflateStream(decoded, maxDecodedLength())), i);
            } else if (filter.equals("/LZWDecode") || filter.equals("/LZW")) {
                int earlyChange = getDecodeParm(getDecodeParms(i), "/EarlyChange", 1);
                decoded = applyDecodeParms(decoded(Decompressor.lzwDecode(decoded, maxDecodedLength(), earlyChange)),
                        i);
            } else if (filter.equals("/ASCIIHexDecode") || filter.equals("/AHx")) {
                decoded = decodedHex(Decompressor.asciiHexDecode(decoded));
            } else if (filter.equals("/ASCII85Decode") || filter.equals("/A85")) {
                decoded = decoded(Decompressor.ascii85Decode(decoded, maxDecodedLength()));
            } else if (filter.equals("/RunLengthDecode") || filter.equals("/RL")) {
                decoded = decoded(Decompressor.runLengthDecode(decoded, maxDecodedLength()));
            } else if (!filter.equals("/Crypt")) {  // decryptStream reads that one (review
                break;                              // of 30 October 2026, B10)
            }
        }
        return decoded;
    }

    // Returns what a stream of the object may decode to: the limit of a
    // stream, or what is left of the PDF's budget when that is less. A budget
    // with nothing left decodes nothing, which the decoders report as too long.
    private int maxDecodedLength() {
        if (budget != null && budget.left < Decompressor.MAX_DECODED_LENGTH) {
            return budget.left;
        }
        return Decompressor.MAX_DECODED_LENGTH;
    }

    // Takes the decoded data from the PDF's budget and returns it.
    private byte[] decoded(byte[] data) {
        if (budget != null) {
            budget.left = Math.max(0, budget.left - data.length);
        }
        return data;
    }

    // Takes the output of ASCIIHexDecode from the PDF's budget, as the other
    // filters' is (review of 11 October 2026, #32). ASCII85Decode stops at the
    // budget itself, as a 'z' of it is four bytes.
    private byte[] decodedHex(byte[] data) throws DataFormatException {
        if (data.length > maxDecodedLength()) {
            throw new DataFormatException(
                    "The stream decodes to more than " + maxDecodedLength() + " bytes");
        }
        return decoded(data);
    }

    // Returns the filters of the stream, whose /Filter can be an object of its
    // own, a name or an array: the data was the bytes as they are.
    List<String> getFilters() {
        int i = dict.indexOf("/Filter") + 1;
        if (i == 0 || !PDF.isReference(dict, i)) {
            return getValues("/Filter");
        }
        List<String> filters = new ArrayList<String>();
        PDFobj filter = (readObjects == null) ? null : readObjects.get(Integer.parseInt(dict.get(i)));
        if (filter != null) {
            for (String token : PDF.valueOf(filter)) {
                if (!token.equals("[") && !token.equals("]")) {
                    filters.add(token);
                }
            }
        }
        return filters;
    }

    // Returns true for a stream with a /Crypt filter that is the Identity one,
    // whose name is the default: the stream is not encrypted. With parameters in
    // an object of their own that cannot be read, the name is not known, and the
    // stream is taken to be encrypted, as most are.
    boolean hasIdentityCrypt() {
        List<String> filters = getFilters();
        for (int i = 0; i < filters.size(); i++) {
            if (filters.get(i).equals("/Crypt")) {
                List<String> parms = getDecodeParms(i);
                if (parms.isEmpty() && decodeParmsHaveUnreadReference()) {
                    return false;
                }
                int j = parms.indexOf("/Name");
                return j == -1 || tokenAt(parms, j + 1).equals("/Identity");
            }
        }
        return false;
    }

    // Returns true when /DecodeParms is a reference, or an array with one, to an
    // object that cannot be read. A null for a /Crypt in an array that is read
    // is the Identity filter, not a name not known.
    private boolean decodeParmsHaveUnreadReference() {
        List<String> tokens = valueTokens("/DecodeParms");
        if (tokens == null) {
            return false;
        }
        if (PDF.isReference(tokens, 0)) {
            List<String> value = referencedDecodeParms(tokens.get(0));
            if (value == null || value.isEmpty()) {
                return true;
            }
            tokens = value;
        }
        for (int j = 0; j < tokens.size(); j++) {
            if (PDF.isReference(tokens, j)) {
                List<String> value = referencedDecodeParms(tokens.get(j));
                if (value == null || value.isEmpty()) {
                    return true;
                }
            }
        }
        return false;
    }

    // Returns the elements of the array that is the value of the key, or the
    // value itself when it is not an array.
    private List<String> getValues(String key) {
        List<String> values = new ArrayList<String>();
        int i = dict.indexOf(key) + 1;
        if (i == 0 || i >= dict.size()) {
            return values;
        }
        if (!dict.get(i).equals("[")) {
            values.add(dict.get(i));
            return values;
        }
        for (i += 1; i < dict.size() && !dict.get(i).equals("]"); i++) {
            values.add(dict.get(i));
        }
        return values;
    }

    // Undoes the predictor in the parameters of the filter at the index, of
    // an image too: the data of an image is its samples, which a copy of the
    // image does not use, as it copies the stream.
    private byte[] applyDecodeParms(byte[] decoded, int index) {
        List<String> parms = getDecodeParms(index);
        return Decompressor.applyPredictor(
                decoded,
                getDecodeParm(parms, "/Predictor", 1),
                getDecodeParm(parms, "/Colors", 1),
                getDecodeParm(parms, "/BitsPerComponent", 8),
                getDecodeParm(parms, "/Columns", 1));
    }

    // Returns the tokens of the parameters dictionary of the filter at the
    // index. /DecodeParms is a dictionary for a single filter, or an array
    // with a dictionary or null for each filter.
    private List<String> getDecodeParms(int index) {
        List<String> dict = this.dict;
        int i = dict.indexOf("/DecodeParms") + 1;
        if (i == 0 || i >= dict.size()) {
            return new ArrayList<String>();
        }
        if (PDF.isReference(dict, i)) {
            // An object of its own, a dictionary for a single filter or an
            // array of them: the array was taken for the dictionary of the
            // first filter, and its second filter's predictor applied to the
            // first's output.
            List<String> value = referencedDecodeParms(dict.get(i));
            if (value == null || value.isEmpty() || !value.get(0).equals("[")) {
                if (index == 0 && value != null) {
                    return value;
                }
                return new ArrayList<String>();
            }
            dict = value;
            i = 0;
        }
        return decodeParmsElement(dict, i, index);
    }

    // Returns the parameters of the filter at the index of the value of
    // /DecodeParms that starts at i of the tokens.
    private List<String> decodeParmsElement(List<String> dict, int i, int index) {
        List<String> parms = new ArrayList<String>();
        boolean array = dict.get(i).equals("[");
        if (array) {
            i += 1;
        }
        for (int element = 0; i < dict.size() && !dict.get(i).equals("]"); element++) {
            int start = i;
            if (dict.get(i).equals("<<")) {
                int level = 0;
                do {
                    String token = dict.get(i++);
                    if (token.equals("<<")) {
                        level++;
                    } else if (token.equals(">>")) {
                        level--;
                    }
                } while (level > 0 && i < dict.size());
            } else if (i + 2 < dict.size() && dict.get(i + 2).equals("R")) {
                i += 3;
            } else {
                i += 1;     // null
            }
            if (element == index) {
                if (dict.get(start).equals("<<")) {
                    parms.addAll(dict.subList(start, i));
                } else if (i - start == 3) {
                    // In an object of its own
                    List<String> referenced = referencedDecodeParms(dict.get(start));
                    if (referenced != null) {
                        parms.addAll(referenced);
                    }
                }
                break;
            }
            if (!array) {
                break;
            }
        }
        return parms;
    }

    // Returns the tokens of the parameters dictionary that is an object of its
    // own, or null when the object cannot be read.
    private List<String> referencedDecodeParms(String number) {
        if (readObjects == null) {
            return null;
        }
        int n;
        try {
            n = Integer.parseInt(number);
        } catch (NumberFormatException e) {
            return null;
        }
        PDFobj parms = readObjects.get(n);
        if (parms == null) {
            return null;
        }
        return PDF.valueOf(parms);
    }

    // Returns the value of /DecodeParms for a copy of the object, with the
    // parameters that are objects of their own, the value or an element of its
    // array, written in their place. One that cannot be read is left a
    // reference, which the copy refuses.
    List<String> copiedDecodeParms() {
        List<String> tokens = valueTokens("/DecodeParms");
        if (PDF.isReference(tokens, 0)) {
            List<String> value = referencedDecodeParms(tokens.get(0));
            if (value != null) {
                tokens = value;
            }
        }
        if (tokens.isEmpty() || !tokens.get(0).equals("[")) {
            return tokens;
        }
        List<String> copied = new ArrayList<String>(tokens.size());
        for (int i = 0; i < tokens.size(); i++) {
            if (PDF.isReference(tokens, i)) {
                List<String> value = referencedDecodeParms(tokens.get(i));
                if (value != null) {
                    copied.addAll(value);
                    i += 2;
                    continue;
                }
            }
            copied.add(tokens.get(i));
        }
        return copied;
    }

    // Returns the integer value of the key in the parameters dictionary.
    private static int getDecodeParm(List<String> parms, String key, int defaultValue) {
        int i = parms.indexOf(key);
        if (i != -1 && i + 1 < parms.size()) {
            try {
                return Integer.parseInt(parms.get(i + 1));
            } catch (NumberFormatException e) {
                return defaultValue;
            }
        }
        return defaultValue;
    }

    /**
     * Sets the stream.
     *
     * @param stream the stream.
     */
    void setStream(byte[] stream) {
        this.stream = stream;
    }

    /**
     * Sets the object number.
     *
     * @param number the object number.
     */
    void setNumber(int number) {
        this.number = number;
    }

    /**
     * Returns the dictionary value for the specified key. The key is an entry
     * of the dictionary of the object, and not of a dictionary inside it: the
     * /Type of a /Group before the /Type of a page is not the type of the page.
     *
     * @param key the specified key.
     * @return the value, or "" when the object has no such key.
     */
    public String getValue(String key) {
        int open = dict.indexOf("<<");
        if (open == -1) {
            return "";
        }
        int i = PDF.entryIndex(dict.subList(open, dict.size()), key);
        if (i == -1) {
            return "";
        }
        i += open;
        if (i + 1 >= dict.size()) {
            return "";
        }
        String token = dict.get(i + 1);
        if (token.equals("<<")) {
            return valueUpTo(i + 2, ">>", "<< ");
        } else if (token.equals("[")) {
            return valueUpTo(i + 2, "]", "[ ");
        }
        return token;
    }

    // Returns the tokens of the value of the key: one, a reference to an
    // object, as 5 0 R, or an array or a dictionary with the arrays and
    // dictionaries in it, from its opening token to its closing one.
    List<String> valueTokens(String key) {
        List<String> tokens = new ArrayList<String>();
        int open = dict.indexOf("<<");
        if (open == -1) {
            return tokens;
        }
        int i = PDF.entryIndex(dict.subList(open, dict.size()), key);
        if (i == -1) {
            return tokens;
        }
        int start = open + i + 1;
        if (start + 2 < dict.size() && dict.get(start + 2).equals("R")) {
            tokens.addAll(dict.subList(start, start + 3));
            return tokens;
        }
        int depth = 0;
        for (int j = start; j < dict.size(); j++) {
            String token = dict.get(j);
            if (token.equals("[") || token.equals("<<")) {
                depth++;
            } else if (token.equals("]") || token.equals(">>")) {
                depth--;
            }
            if (depth <= 0) {
                tokens.addAll(dict.subList(start, j + 1));
                return tokens;
            }
        }
        if (start < dict.size()) {
            tokens.addAll(dict.subList(start, dict.size()));
        }
        return tokens;
    }

    // Returns the tokens from the index up to the closing one, with the
    // opening before them and the closing after them.
    private String valueUpTo(int i, String closing, String opening) {
        StringBuilder buffer = new StringBuilder();
        buffer.append(opening);
        while (i < dict.size() && !dict.get(i).equals(closing)) {
            buffer.append(dict.get(i));
            buffer.append(" ");
            i += 1;
        }
        buffer.append(closing);
        return buffer.toString();
    }

    /**
     * Returns the object numbers referenced by the specified dictionary key.
     *
     * @param key the key, for example "/Contents".
     * @return the object numbers.
     */
    // Returns the object numbers of the key, which is one reference or an
    // array of them. A dictionary that ends in the middle of them, or a token
    // that is not a number where one belongs, ends the list: a PDF that was
    // read can hold anything.
    List<Integer> getObjectNumbers(String key) {
        List<Integer> numbers = new ArrayList<Integer>();
        // The key of this dictionary, not one of a dictionary in it: the
        // /Contents of an annotation of /Annots before the page's own was
        // taken for the page's (review of 17 October 2026)
        int entry = entryIndexOf(key);
        for (int i = entry; i >= 0 && i < dict.size(); i++) {
            String token = dict.get(i);
            if (token.equals(key)) {
                if (++i >= dict.size()) {
                    break;
                }
                String str = dict.get(i);
                if (str.equals("[")) {
                    while (true) {
                        if (++i >= dict.size()) {
                            break;
                        }
                        str = dict.get(i);
                        if (str.equals("]")) {
                            break;
                        }
                        Integer number = toObjectNumber(str);
                        if (number == null) {
                            break;
                        }
                        numbers.add(number);
                        ++i;    // 0
                        ++i;    // R
                    }
                } else {
                    Integer number = toObjectNumber(str);
                    if (number != null) {
                        numbers.add(number);
                    }
                }
                break;
            }
        }
        return numbers;
    }

    // The index of the key among this dictionary's own entries, not those of
    // the dictionaries in it, or -1 when it has none
    int entryIndexOf(String key) {
        int open = dict.indexOf("<<");
        if (open == -1) {
            return dict.indexOf(key);   // Tokens with no dictionary, as an object made by hand
        }
        int i = PDF.entryIndex(dict.subList(open, dict.size()), key);
        return i == -1 ? -1 : i + open;
    }

    // Returns the object number of the token, or null when it is not one.
    private static Integer toObjectNumber(String token) {
        try {
            return Integer.valueOf(token);
        } catch (NumberFormatException e) {
            return null;
        }
    }

    // Returns the object with the number, or null when the PDF that was read
    // does not have one: a reference can name an object that is not in the file.
    static PDFobj objectNumbered(List<PDFobj> objects, int number) {
        if (number < 1 || number > objects.size()) {
            return null;
        }
        return objects.get(number - 1);
    }

    // Returns the token at the index, or an empty string when the dictionary
    // of an object that was read ends before it.
    private static String tokenAt(List<String> dict, int index) {
        return (index < 0 || index >= dict.size()) ? "" : dict.get(index);
    }

    // Returns the object that the token names, or null when the token is not
    // the number of an object the PDF has: a page of a file that was changed
    // can name an object that is not in it.
    static PDFobj objectAt(List<PDFobj> objects, String token) {
        Integer number = toObjectNumber(token);
        return (number == null) ? null : objectNumbered(objects, number);
    }

    // Returns the index to insert at, which is the end of the dictionary when
    // the index is past it.
    private static int indexAt(List<String> dict, int index) {
        return (index < 0) ? 0 : Math.min(index, dict.size());
    }

    /**
     * Returns the width and height of the page, which its /MediaBox gives as
     * the two corners of a rectangle, in either order. A page with no
     * /MediaBox of its own, one that is not four numbers, or an empty one is
     * letter size, as MuPDF and pdf.js draw it. PDF.getPageObjects gives a
     * page the box it inherits from the page tree, which a page of another
     * program's PDF often does not carry itself, and the numbers of a box
     * that is an object of its own or refers to them.
     *
     * @return the PDF page size.
     */
    public PageSize getPageSize() {
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals("/MediaBox")) {
                if (!tokenAt(dict, i + 1).equals("[")) {
                    break;
                }
                float[] box = new float[4];
                for (int j = 0; j < 4; j++) {
                    // Only a number in decimal, as in the four ports: Java read
                    // 595f and hex (review of 17 October 2026)
                    String token = tokenAt(dict, i + 2 + j);
                    if (!Util.isDecimalNumber(token)) {
                        return Letter.PORTRAIT;
                    }
                    box[j] = Float.parseFloat(token);
                }
                float width = Math.abs(box[2] - box[0]);
                float height = Math.abs(box[3] - box[1]);
                // A box of a NaN or infinite size is no size, as one of 0 is
                // not: a page of NaN by 792 stopped Swift where it was
                // watermarked (review of 12 October 2026, K1).
                if (!(width > 0f && height > 0f) || Float.isInfinite(width) || Float.isInfinite(height)) {
                    return Letter.PORTRAIT;
                }
                return new PageSize(width, height);
            }
        }
        return Letter.PORTRAIT;
    }

    /**
     * Returns the length of the stream, resolving an indirect reference. A
     * length that is an object of its own is found by its number in numbered,
     * which holds the newest version of each object: an object of a PDF that
     * was updated is in it once, as the last one of its number.
     *
     * @param numbered the objects in the PDF by their number.
     * @return the length of the stream.
     */
    int getLength(Map<Integer, PDFobj> numbered) throws Exception {
        // The entry of the dictionary, and not a /Length inside another value
        // or that is the value of another entry, "/Height/Length", as pdf.js
        // tests it in issue19611.
        int open = dict.indexOf("<<");
        if (open == -1) {
            return 0;
        }
        int i = PDF.entryIndex(dict.subList(open, dict.size()), "/Length");
        if (i == -1) {
            return 0;
        }
        i += open;
        int number = toLength(tokenAt(dict, i + 1));
        if (i + 2 >= dict.size()) {
            throw new Exception("The dictionary ends after the /Length.");
        }
        if (dict.get(i + 2).equals("0")) {
            if (i + 3 >= dict.size()) {
                throw new Exception("The dictionary ends after the /Length.");
            }
            if (dict.get(i + 3).equals("R")) {
                return getLength(numbered, number);
            }
        }
        return number;
    }

    // Returns the length the token holds, which a PDF that was read can write
    // as anything. A real number and null are other programs' ways to write it,
    // and were refused: the stream ends at its endstream when the length is
    // wrong, as with null, for which it is 0 (review of 30 October 2026, B11).
    private static int toLength(String token) throws Exception {
        if (token.equals("null")) {
            return 0;
        }
        try {
            return Integer.parseInt(token);
        } catch (NumberFormatException e) {
            if (Util.isDecimalNumber(token) && Math.abs(Double.parseDouble(token)) <= Integer.MAX_VALUE) {
                return (int) Double.parseDouble(token);
            }
            throw new Exception("The /Length of a stream is not a number.");
        }
    }

    /**
     * Returns the length stored in the object with the specified number, or 0
     * when the PDF has no such object.
     *
     * @param numbered the objects in the PDF by their number.
     * @param number the object number.
     * @return the length.
     */
    static int getLength(Map<Integer, PDFobj> numbered, int number) throws Exception {
        PDFobj obj = numbered.get(number);
        if (obj == null) {
            return 0;
        }
        return toLength(tokenAt(obj.dict, 3));
    }

    /**
     * Returns how far this page is turned clockwise when it is displayed: 0,
     * 90, 180 or 270 degrees, from the /Rotate of the page or of the page tree.
     * Use it on a page object that getPageObjects returned.
     *
     * @return the angle.
     */
    public int getRotation() {
        String value = getValue("/Rotate");
        int degrees;
        try {
            degrees = Integer.parseInt(value);
        } catch (NumberFormatException e) {
            return 0;
        }
        if (degrees % 90 != 0) {
            return 0;
        }
        return ((degrees % 360) + 360) % 360;
    }

    /**
     * Turns this page clockwise when it is displayed, as Page.setRotation turns
     * a page of a new PDF: a page that was scanned on its side is turned with
     * page.setRotation(page.getRotation() + 90). The content stays as it is,
     * and so do the coordinates of what is drawn on the page. An angle that is
     * not a multiple of 90 is ignored. Use it on a page object that
     * getPageObjects returned, before the objects are added or merged.
     *
     * @param degrees the angle: 0, 90, 180 or 270, or any multiple of 90.
     */
    public void setRotation(int degrees) {
        if (degrees % 90 != 0) {
            return;
        }
        int open = dict.indexOf("<<");
        if (open == -1) {
            return;
        }
        List<String> tokens = PDF.valueTokens(this);
        List<String> value = new ArrayList<String>();
        value.add(String.valueOf(((degrees % 360) + 360) % 360));
        PDF.setEntry(tokens, "/Rotate", value);
    }

    /**
     * Returns the PDF contents object.
     * The content of a page can be split into several streams, listed in an
     * array that is either in the page dictionary or an object of its own.
     * Together they are one content stream, so they are returned joined in
     * a new object, which is not in the objects list.
     *
     * @param objects the objects list.
     * @return the contents object, or null if the page has no contents.
     */
    public PDFobj getContentObject(List<PDFobj> objects) {
        List<Integer> numbers = getObjectNumbers("/Contents");
        if (numbers.size() == 1) {
            PDFobj obj = objectNumbered(objects, numbers.get(0));
            if (obj == null) {
                return null;
            }
            if (obj.stream != null) {
                return obj;
            }
            // "/Contents 39 0 R" where the object is "[ 41 0 R 43 0 R ]"
            numbers = new ArrayList<Integer>();
            int i = obj.dict.indexOf("[");
            while (i != -1 && i + 3 < obj.dict.size() && obj.dict.get(i + 3).equals("R")) {
                Integer number = toObjectNumber(obj.dict.get(i + 1));
                if (number == null) {
                    break;
                }
                numbers.add(number);
                i += 3;
            }
        }
        if (numbers.isEmpty()) {
            return null;
        }
        if (numbers.size() == 1) {
            return objectNumbered(objects, numbers.get(0));
        }
        ByteArrayOutputStream buf = new ByteArrayOutputStream();
        // Each stream copied into the content is charged to the budget, as the
        // copy is memory of its own, which decoding the stream does not pay
        // for: /Contents [4 0 R 4 0 R ...] of a stream of 16 MB made gigabytes
        // of a PDF of a few KB (review of 11 October 2026, #29), and 64 pages
        // of /Contents [4 0 R 5 0 R] held 1 GB against the budget of 256 MB
        // (review of 12 October 2026, R16). Past the budget, the page has no
        // content, as a stream past it has no data.
        for (int number : numbers) {
            PDFobj page = objectNumbered(objects, number);
            if (page == null) {
                continue;
            }
            byte[] data = page.getData();
            if (data != null) {
                if (page.budget != null) {
                    page.budget.left -= data.length + 1;
                    if (page.budget.left < 0) {
                        page.budget.left = 0;
                        return null;
                    }
                }
                buf.write(data, 0, data.length);
                buf.write('\n');    // A stream can end in the middle of a line.
            }
        }
        PDFobj content = new PDFobj();
        content.data = buf.toByteArray();
        return content;
    }

    /**
     * Returns the PDF resources object.
     *
     * @param objects the objects list.
     * @return the resources object.
     */
    public PDFobj getResourcesObject(List<PDFobj> objects) {
        if (inheritedResources != null) {
            // The dictionary the page shares with the others under its node,
            // as an object of its own, which is read and not changed.
            PDFobj resources = new PDFobj();
            resources.dict = inheritedResources;
            return resources;
        }
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals("/Resources")) {
                if (i + 1 >= dict.size()) {
                    return null;
                }
                String token = dict.get(i + 1);
                if (token.equals("<<")) {
                    return this;
                }
                Integer number = toObjectNumber(token);
                if (number == null) {
                    return null;
                }
                return objectNumbered(objects, number);
            }
        }
        return null;
    }

    // Gives the page a copy of the /Resources it shares with the others under
    // its node, before a resource is added to it, so that the resource is the
    // page's alone, as it was when every page had a copy. A page with no
    // /Resources gets an empty one: the fonts added to it were lost, with no
    // error (review of 30 October 2026, B5).
    private void ownResources() {
        List<String> entry = inheritedResources;
        if (entry == null) {
            if (entryIndexOf("/Resources") != -1) {
                return;
            }
            entry = Arrays.asList("<<", ">>");
        }
        int open = dict.indexOf("<<");
        if (open != -1) {
            dict.addAll(open + 1, entry);
            dict.add(open + 1, "/Resources");
        }
        inheritedResources = null;
    }

    /**
     * Adds core font resource object to the PDF.
     *
     * @param coreFont the core font.
     * @param objects the objects list.
     * @return the font object.
     */
    public Font addResource(int coreFont, List<PDFobj> objects) {
        CoreFont standard = new CoreFont(coreFont);
        String file = CoreFontFiles.of(standard);
        Font font;
        if (file != null) {
            font = new Font(objects, standard, file);
            font.referenced = true;
        } else {
            font = new Font(standard);
            PDFobj obj = new PDFobj();
            obj.dict.add("<<");
            obj.dict.add("/Type");
            obj.dict.add("/Font");
            obj.dict.add("/Subtype");
            obj.dict.add("/Type1");
            obj.dict.add("/BaseFont");
            obj.dict.add("/" + font.name);
            obj.dict.add(">>");
            obj.number = objects.size() + 1;
            font.objNumber = obj.number;    // For a form of an SVG image that draws with it
            objects.add(obj);
        }
        ownResources();
        font.fontID = standard.name.replace('-', '_').toUpperCase(Locale.ROOT);
        addNamedFont(font, objects, true);
        return font;
    }

    // Adds the font to the resources of this page by its fontID, once. With
    // rename, the fontID becomes one that no other font of the page has: a file
    // PDFjet added a font to before has a /HELVETICA of its own.
    private void addNamedFont(Font font, List<PDFobj> objects, boolean rename) {
        // The first /Resources of the page is the one, and the font is added
        // to it once: adding it to the page again, after a resources object
        // that names the page itself has grown the page dictionary, never
        // ended.
        int i = dict.indexOf("/Resources");
        if (i == -1) {
            return;
        }
        PDFobj resources = this;                    // Direct resources object
        if (!tokenAt(dict, i + 1).equals("<<")) {   // Indirect resources object
            resources = objectAt(objects, tokenAt(dict, i + 1));
            if (resources == null) {
                return;
            }
        }
        PDFobj fonts = resources;
        int j = resources.dict.indexOf("/Font");
        if (j != -1) {
            PDFobj named = objectAt(objects, tokenAt(resources.dict, j + 1));
            if (named != null) {
                fonts = named;
            }
        }
        String number = String.valueOf(font.objNumber);
        String name = font.fontID;
        for (int n = 2; ; n++) {
            j = fonts.dict.indexOf("/" + font.fontID);
            if (j == -1) {
                break;
            }
            if (!rename || tokenAt(fonts.dict, j + 1).equals(number)) {
                return;
            }
            font.fontID = name + "_" + n;
        }
        addFontResource(resources, objects, font.fontID, font.objNumber);
    }

    private void addFontResource(
            PDFobj obj, List<PDFobj> objects, String fontID, int number) {
        boolean fonts = false;
        for (String token : obj.dict) {
            if (token.equals("/Font")) {
                fonts = true;
                break;
            }
        }
        if (!fonts) {
            // Direct resources follow "/Resources <<" in the page dictionary;
            // an indirect resources object has no /Resources key, and its
            // entries follow its first "<<".
            int i = obj.dict.indexOf("/Resources");
            i = (i == -1) ? obj.dict.indexOf("<<") + 1 : i + 2;
            obj.dict.addAll(indexAt(obj.dict, i), Arrays.asList("/Font", "<<", ">>"));
        }

        for (int i = 0; i < obj.dict.size(); i++) {
            if (obj.dict.get(i).equals("/Font")) {
                String token = tokenAt(obj.dict, i + 1);
                if (token.equals("<<")) {
                    obj.dict.add(i + 2, "/" + fontID);
                    obj.dict.add(i + 3, String.valueOf(number));
                    obj.dict.add(i + 4, "0");
                    obj.dict.add(i + 5, "R");
                    return;
                }
                PDFobj o2 = objectAt(objects, token);
                if (o2 != null) {
                    for (int j = 0; j < o2.dict.size(); j++) {
                        if (o2.dict.get(j).equals("<<")) {
                            o2.dict.add(j + 1, "/" + fontID);
                            o2.dict.add(j + 2, String.valueOf(number));
                            o2.dict.add(j + 3, "0");
                            o2.dict.add(j + 4, "R");
                            return;
                        }
                    }
                }
            }
        }
    }

    private void insertNewObject(
            List<String> dict, List<String> list, String type) {
        for (String token : dict) {
            if (token.equals(list.get(0))) {
                return;
            }
        }
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals(type)) {
                dict.addAll(indexAt(dict, i + 2), list);
                return;
            }
        }
        if (tokenAt(dict, 3).equals("<<")) {
            dict.addAll(4, list);
            return;
        }
    }

    private void addResource(
            String type, PDFobj obj, List<PDFobj> objects, int objNumber) {
        String tag = type.equals("/Font") ? "/F" : "/Im";
        String number = String.valueOf(objNumber);
        List<String> list = Arrays.asList(tag + number, number, "0", "R");
        for (int i = 0; i < obj.dict.size(); i++) {
            String token = obj.dict.get(i);
            if (token.equals(type)) {
                token = tokenAt(obj.dict, i + 1);
                if (token.equals("<<")) {
                    insertNewObject(obj.dict, list, type);
                } else {
                    PDFobj o2 = objectAt(objects, token);
                    if (o2 != null) {
                        insertNewObject(o2.dict, list, type);
                    }
                }
                return;
            }
        }

        // Handle the case where the page originally does not have any font resources.
        list = Arrays.asList(type, "<<", tag + number, number, "0", "R", ">>");
        for (int i = 0; i < obj.dict.size(); i++) {
            if (obj.dict.get(i).equals("/Resources")) {
                obj.dict.addAll(indexAt(obj.dict, i + 2), list);
                return;
            }
        }
        for (int i = 0; i < obj.dict.size(); i++) {
            if (obj.dict.get(i).equals("<<")) {
                obj.dict.addAll(i + 1, list);
                return;
            }
        }
    }

    /**
     * Adds image resource object to the PDF.
     *
     * @param image the image resource object.
     * @param objects the objects list.
     */
    public void addResource(Image image, List<PDFobj> objects) {
        ownResources();
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals("/Resources")) {
                String token = tokenAt(dict, i + 1);
                if (token.equals("<<")) {   // Direct resources object
                    addResource("/XObject", this, objects, image.objNumber);
                } else {                    // Indirect resources object
                    PDFobj resources = objectAt(objects, token);
                    if (resources != null) {
                        addResource("/XObject", resources, objects, image.objNumber);
                    }
                }
                return;
            }
        }
    }

    /**
     * Adds font resource to the PDF.
     *
     * @param font the font.
     * @param objects the objects list.
     */
    public void addResource(Font font, List<PDFobj> objects) {
        ownResources();
        font.referenced = true;
        if (font.fontID != null) {  // A core font, which the content names so
            addNamedFont(font, objects, false);
            return;
        }
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals("/Resources")) {
                String token = tokenAt(dict, i + 1);
                if (token.equals("<<")) {   // Direct resources object
                    addResource("/Font", this, objects, font.objNumber);
                } else {                    // Indirect resources object
                    PDFobj resources = objectAt(objects, token);
                    if (resources != null) {
                        addResource("/Font", resources, objects, font.objNumber);
                    }
                }
                return;
            }
        }
    }

    // Puts a content stream before the content streams of this page and
    // another after them, in a /Contents array of its own, or gives a page
    // that has none the second. Returns false when the /Contents is not a
    // stream or an array of them, and changes nothing.
    boolean wrapContents(byte[] before, byte[] after, List<PDFobj> objects) {
        int i = entryIndexOf("/Contents");
        if (i == -1) {
            // A page with no content: addContent added nothing, and the
            // drawing was lost
            int end = dict.lastIndexOf(">>");
            if (end == -1) {
                return false;
            }
            List<String> value = new ArrayList<String>(Arrays.asList("/Contents", "["));
            // The content before, which saves the graphics state that the
            // content after restores, in the one stream
            byte[] both = new byte[before.length + after.length];
            System.arraycopy(before, 0, both, 0, before.length);
            System.arraycopy(after, 0, both, before.length, after.length);
            value.addAll(addStream(both, objects));
            value.add("]");
            dict.addAll(end, value);
            return true;
        }
        int start = i + 1;
        List<String> refs;
        int end;
        if (tokenAt(dict, start).equals("[")) {
            end = arrayEnd(dict, start + 1);
            if (end == -1) {
                return false;
            }
            refs = new ArrayList<String>(dict.subList(start + 1, end - 1));
        } else {
            if (!PDF.isReference(dict, start)) {
                return false;
            }
            end = start + 3;
            PDFobj contents = objectAt(objects, dict.get(start));
            if (contents == null) {
                return false;
            }
            if (contents.data == null && contents.stream == null) {
                // An array of streams that is an object of its own
                int k = contents.dict.indexOf("[");
                int arrayEnd = (k == -1) ? -1 : arrayEnd(contents.dict, k + 1);
                if (arrayEnd == -1) {
                    return false;
                }
                refs = new ArrayList<String>(contents.dict.subList(k + 1, arrayEnd - 1));
            } else {
                refs = new ArrayList<String>(dict.subList(start, end));
            }
        }
        List<String> value = new ArrayList<String>();
        value.add("[");
        value.addAll(addStream(before, objects));
        value.addAll(refs);
        value.addAll(addStream(after, objects));
        value.add("]");
        dict.subList(start, end).clear();
        dict.addAll(start, value);
        return true;
    }

    // Returns the index after the "]" of the array of references that starts
    // at the index, or -1 when it is not one.
    private static int arrayEnd(List<String> tokens, int from) {
        for (int j = from; j < tokens.size(); j += 3) {
            if (tokens.get(j).equals("]")) {
                return j + 1;
            }
            if (!PDF.isReference(tokens, j)) {
                return -1;
            }
        }
        return -1;
    }

    // Adds a stream object of the content, and returns its reference.
    private static List<String> addStream(byte[] content, List<PDFobj> objects) {
        PDFobj obj = new PDFobj();
        obj.setNumber(objects.size() + 1);
        obj.setStream(content);
        objects.add(obj);
        return Arrays.asList(String.valueOf(obj.number), "0", "R");
    }

    // Adds the reference to the /Annots of this page: to its array, to the array
    // that is an object of its own, or to a new one. Returns false when the
    // /Annots is neither.
    boolean addAnnotReference(int number, List<PDFobj> objects) {
        List<String> reference = Arrays.asList(String.valueOf(number), "0", "R");
        int i = entryIndexOf("/Annots");
        if (i == -1) {
            int end = dict.lastIndexOf(">>");
            if (end == -1) {
                return false;
            }
            List<String> value = new ArrayList<String>(Arrays.asList("/Annots", "["));
            value.addAll(reference);
            value.add("]");
            dict.addAll(end, value);
            return true;
        }
        if (tokenAt(dict, i + 1).equals("[")) {
            int end = closingBracket(dict, i + 1);
            if (end == -1) {
                return false;
            }
            dict.addAll(end, reference);
            return true;
        }
        PDFobj array = PDF.isReference(dict, i + 1) ? objectAt(objects, dict.get(i + 1)) : null;
        if (array == null) {
            return false;
        }
        int open = array.dict.indexOf("[");
        int end = (open == -1) ? -1 : closingBracket(array.dict, open);
        if (end == -1) {
            return false;
        }
        array.dict.addAll(end, reference);
        return true;
    }

    // Returns the index of the "]" that closes the array opened at the index,
    // whose annotations can be dictionaries and arrays, or -1.
    private static int closingBracket(List<String> tokens, int open) {
        int depth = 0;
        for (int j = open; j < tokens.size(); j++) {
            String token = tokens.get(j);
            if (token.equals("[") || token.equals("<<")) {
                depth++;
            } else if (token.equals("]") || token.equals(">>")) {
                depth--;
                if (depth == 0) {
                    return token.equals("]") ? j : -1;
                }
            }
        }
        return -1;
    }

    // Returns the lower left corner of the /MediaBox of this page, or 0, 0 when
    // it has none that is four numbers.
    float[] mediaBoxOrigin() {
        int i = dict.indexOf("/MediaBox");
        if (i == -1 || !tokenAt(dict, i + 1).equals("[")) {
            return new float[] {0f, 0f};
        }
        float[] box = new float[4];
        for (int j = 0; j < 4; j++) {
            String token = tokenAt(dict, i + 2 + j);
            if (!Util.isDecimalNumber(token)) {
                return new float[] {0f, 0f};
            }
            box[j] = Float.parseFloat(token);
            if (Float.isNaN(box[j]) || Float.isInfinite(box[j])) {
                return new float[] {0f, 0f};
            }
        }
        return new float[] {Math.min(box[0], box[2]), Math.min(box[1], box[3])};
    }

    /**
     * Adds content to the PDF.
     *
     * @param content the content.
     * @param objects the objects list.
     */
    public void addContent(byte[] content, List<PDFobj> objects) {
        String objNumber = addContentObject(content, objects);
        // The page's own /Contents, not an annotation's in it
        for (int i = entryIndexOf("/Contents"); i >= 0 && i < dict.size(); i++) {
            if (dict.get(i).equals("/Contents")) {
                i += 1;
                String token = tokenAt(dict, i);
                if (token.equals("[")) {
                    // Array of content objects, which can end before its "]".
                    for (i += 1; i < dict.size(); i += 3) {
                        if (dict.get(i).equals("]")) {
                            dict.add(i, "R");
                            dict.add(i, "0");
                            dict.add(i, objNumber);
                            return;
                        }
                    }
                    return;
                } else {
                    // Single content object
                    PDFobj obj2 = objectAt(objects, token);
                    if (obj2 == null) {
                        return;
                    }
                    if (obj2.data == null && obj2.stream == null) {
                        // This is not a stream object!
                        for (int j = 0; j < obj2.dict.size(); j++) {
                            if (obj2.dict.get(j).equals("]")) {
                                obj2.dict.add(j, "R");
                                obj2.dict.add(j, "0");
                                obj2.dict.add(j, objNumber);
                                return;
                            }
                        }
                    }
                    if (!tokenAt(dict, i + 1).equals("0") || !tokenAt(dict, i + 2).equals("R")) {
                        return;     // Not a whole "n 0 R" to put in an array.
                    }
                    dict.add(i, "[");
                    dict.add(i + 4, "]");
                    dict.add(i + 4, "R");
                    dict.add(i + 4, "0");
                    dict.add(i + 4, objNumber);
                    return;
                }
            }
        }
    }

    // Adds the content as a stream object of its own after the objects, and
    // returns its number, which addContent and addPrefixContent put in the
    // page's /Contents.
    private static String addContentObject(byte[] content, List<PDFobj> objects) {
        PDFobj obj = new PDFobj();
        obj.setNumber(objects.size() + 1);
        obj.setStream(content);
        objects.add(obj);
        return String.valueOf(obj.number);
    }

    /**
     * Adds new content object before the existing content objects.
     * The original code was provided by Stefan Ostermann author of ScribMaster and HandWrite Pro.
     * Additional code to handle PDFs with indirect array of stream objects was written by EDragoev.
     *
     * @param content the new content object to be added
     * @param objects the existing list of content objects
     */
    public void addPrefixContent(byte[] content, List<PDFobj> objects) {
        String objNumber = addContentObject(content, objects);
        // The page's own /Contents, not an annotation's in it
        for (int i = entryIndexOf("/Contents"); i >= 0 && i < dict.size(); i++) {
            if (dict.get(i).equals("/Contents")) {
                i += 1;
                String token = tokenAt(dict, i);
                if (token.equals("[")) {
                    // Array of content object streams
                    i += 1;
                    dict.add(indexAt(dict, i), "R");
                    dict.add(indexAt(dict, i), "0");
                    dict.add(indexAt(dict, i), objNumber);
                    return;
                } else {
                    // Single content object
                    PDFobj obj2 = objectAt(objects, token);
                    if (obj2 == null) {
                        return;
                    }
                    if (obj2.data == null && obj2.stream == null) {
                        // This is not a stream object!
                        for (int j = 0; j < obj2.dict.size(); j++) {
                            if (obj2.dict.get(j).equals("[")) {
                                j += 1;
                                obj2.dict.add(j, "R");
                                obj2.dict.add(j, "0");
                                obj2.dict.add(j, objNumber);
                                return;
                            }
                        }
                    }
                    if (!tokenAt(dict, i + 1).equals("0") || !tokenAt(dict, i + 2).equals("R")) {
                        return;     // Not a whole "n 0 R" to put in an array.
                    }
                    dict.add(i, "[");
                    dict.add(i + 4, "]");
                    i += 1;
                    dict.add(i, "R");
                    dict.add(i, "0");
                    dict.add(i, objNumber);
                    return;
                }
            }
        }
    }

    // Returns the largest number of the /GS names in the dictionary, or 0. A
    // name with no number after /GS, like /GSa, is skipped.
    private int getMaxGSNumber(PDFobj obj) {
        int maxGSNumber = 0;
        for (String token : obj.dict) {
            if (token.startsWith("/GS")) {
                try {
                    maxGSNumber = Math.max(maxGSNumber, Integer.parseInt(token.substring(3)));
                } catch (NumberFormatException e) {
                    // Not a /GS name with a number.
                }
            }
        }
        return maxGSNumber;
    }

    // Returns the largest number of the /GS, /Fm, /OC, /Sh and /SM names in the
    // resources of this page, or 0, so that the names of what is drawn on it are
    // not those of what it holds. They are all read from the objects of the PDF,
    // in the resources or in an /ExtGState, /XObject, /Properties or /Shading
    // dictionary that is an object of its own. A page with a /Sh1, as one PDFjet
    // drew a gradient on, had the name of a gradient drawn on it taken, and the
    // gradient drew the page's own shading.
    int maxResourceNumber() {
        if (readObjects == null) {
            return 0;
        }
        List<String> tokens = inheritedResources;
        if (tokens == null) {
            int i = entryIndexOf("/Resources");
            if (i == -1) {
                return 0;
            }
            tokens = dict;
            if (PDF.isReference(dict, i + 1)) {
                PDFobj resources = readObjects.get(Integer.parseInt(dict.get(i + 1)));
                if (resources == null) {
                    return 0;
                }
                tokens = resources.dict;
            }
        }
        int maximum = maxNameNumber(tokens);
        for (int i = 0; i < tokens.size(); i++) {
            String token = tokens.get(i);
            if ((token.equals("/ExtGState") || token.equals("/XObject") || token.equals("/Properties")
                    || token.equals("/Shading")) && PDF.isReference(tokens, i + 1)) {
                PDFobj entries = readObjects.get(Integer.parseInt(tokens.get(i + 1)));
                if (entries != null) {
                    maximum = Math.max(maximum, maxNameNumber(entries.dict));
                }
            }
        }
        return maximum;
    }

    // Returns the largest number of the names in the tokens that are /GS, /Fm,
    // /OC, /Sh or /SM and one to nine digits, or 0.
    private static int maxNameNumber(List<String> tokens) {
        int maximum = 0;
        for (String token : tokens) {
            if (token.matches("/(GS|Fm|OC|Sh|SM)[0-9]{1,9}")) {
                maximum = Math.max(maximum, Integer.parseInt(token.substring(3)));
            }
        }
        return maximum;
    }

    // Adds the names and their values, a String and a List<String> each, to a
    // dictionary of the resources of this page, like /ExtGState, but for the
    // names that it has: the last one first, and all at once, as one after the
    // other took a time that grows with the square of their number.
    void addResourceEntries(String category, List<Object[]> entries, List<PDFobj> objects) {
        Object[] found = resourceEntries(category, objects);
        if (found == null) {
            return;
        }
        PDFobj resources = (PDFobj) found[0];
        int index = (Integer) found[1];
        Set<String> names = new HashSet<String>();
        for (int i = index; i < resources.dict.size() && !resources.dict.get(i).equals(">>");
                i = PDF.valueEnd(resources.dict, i + 1)) {
            names.add(resources.dict.get(i));
        }
        List<String> added = new ArrayList<String>();
        for (int i = entries.size() - 1; i >= 0; i--) {
            String name = (String) entries.get(i)[0];
            if (!names.contains(name)) {
                added.add(name);
                for (Object value : (List<?>) entries.get(i)[1]) {
                    added.add((String) value);
                }
            }
        }
        resources.dict.addAll(index, added);
    }

    // Returns the object that holds a dictionary of the resources of this page,
    // like /ExtGState, and the index of its first entry, or null. The resources
    // and the dictionary can be objects of their own, and resources without the
    // dictionary get it.
    private Object[] resourceEntries(String category, List<PDFobj> objects) {
        ownResources();
        PDFobj obj = null;
        int index = -1;
        for (int i = 0; i < dict.size(); i++) {
            if (dict.get(i).equals("/Resources")) {
                String token = tokenAt(dict, i + 1);
                if (token.equals("<<")) {
                    obj = this;
                    index = i + 2;
                } else if ((obj = objectAt(objects, token)) != null) {
                    for (int j = 0; j < obj.dict.size(); j++) {
                        if (obj.dict.get(j).equals("<<")) {
                            index = j + 1;
                            break;
                        }
                    }
                }
                break;
            }
        }
        if (obj == null || index == -1) {
            return null;
        }
        // The entries of the resources themselves: a pattern among them has its own.
        int i = index;
        while (i < obj.dict.size() && !obj.dict.get(i).equals(">>") && !obj.dict.get(i).equals(category)) {
            i = PDF.valueEnd(obj.dict, i + 1);
        }
        if (i >= obj.dict.size() || !obj.dict.get(i).equals(category)) {
            obj.dict.addAll(index, Arrays.asList(category, "<<", ">>"));
            return new Object[] {obj, index + 2};
        }
        if (tokenAt(obj.dict, i + 1).equals("<<")) {
            return new Object[] {obj, i + 2};
        }
        PDFobj entries = objectAt(objects, tokenAt(obj.dict, i + 1));   // "/ExtGState 12 0 R"
        if (entries == null) {
            return null;
        }
        return new Object[] {entries, entries.dict.indexOf("<<") + 1};
    }

    /**
     * Sets the graphics state of the PDF.
     *
     * @param gs the graphics state.
     * @param objects the objects list.
     * @return this PDFobj object.
     */
    public PDFobj setGraphicsState(GraphicsState gs, List<PDFobj> objects) {
        Object[] found = resourceEntries("/ExtGState", objects);
        if (found == null) {
            return this;
        }
        PDFobj obj = (PDFobj) found[0];
        int index = (Integer) found[1];
        List<String> entries = Arrays.asList(gs.entries().split(" "));
        String name = sameState(obj, index, entries);
        if (name != null) {
            gsNumber = Integer.parseInt(name.substring(3)) - 1;
        } else {
            gsNumber = getMaxGSNumber(obj);
            name = "/GS" + (gsNumber + 1);
            List<String> state = new ArrayList<String>();
            state.add(name);
            state.add("<<");
            state.addAll(entries);
            state.add(">>");
            obj.dict.addAll(index, state);
        }
        addPrefixContent(("q\n" + name + " gs\n").getBytes(StandardCharsets.UTF_8), objects);
        return this;
    }

    // Returns the name of a /GS state of the /ExtGState dictionary whose
    // entries at index are these entries and no others, or null: setting the
    // same state again reuses it rather than adding another (Stefan
    // Ostermann's fork of PDFjet, 19 October 2026). Only our own /GS names
    // with a number are reused, and only for exactly the same entries, so a
    // state with a blend mode is not taken for one without.
    private static String sameState(PDFobj obj, int index, List<String> entries) {
        int i = index;
        while (i < obj.dict.size() && !obj.dict.get(i).equals(">>")) {
            String key = obj.dict.get(i);
            int end = PDF.valueEnd(obj.dict, i + 1);
            if (key.matches("/GS[0-9]{1,9}")
                    && end - i == entries.size() + 3
                    && obj.dict.get(i + 1).equals("<<")
                    && obj.dict.subList(i + 2, end - 1).equals(entries)) {
                return key;
            }
            i = end;
        }
        return null;
    }
}
