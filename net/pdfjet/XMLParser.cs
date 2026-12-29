/*
 * XMLParser.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// Reads XML into elements: their names, their namespaces, their attributes
/// in the order they are written, and their text. It is the one parser of
/// the four ports and of PDFjet Pro, which reads its electronic invoices with
/// it, and SVGImage its images, so that they read a document alike. It reads
/// what such a document is made of and no more, and what it leaves out is
/// what makes XML dangerous to read:
/// <list type="bullet">
/// <item><description>A document type declaration, a DOCTYPE, is refused by Parse, and
/// skipped by ParseSkippingDoctype, as the files of the drawing programs have
/// one. The latter reads the entities it declares as text, as the namespaces
/// of Illustrator are, and no others: an entity that names a file or a URL
/// reads what it should not, and the ones that stand for each other grow a
/// short document into gigabytes.</description></item>
/// <item><description>The entities are the five of XML, &amp;lt;, &amp;gt;, &amp;amp;,
/// &amp;quot; and &amp;apos;, and the numeric ones, such as &amp;#160; and
/// &amp;#xA0;. Any other is an error, but for those of text that a skipped
/// DOCTYPE declares, which add a million characters to the document at
/// most.</description></item>
/// <item><description>The elements nest MAX_DEPTH levels at most, and the reading does not
/// recurse, so no document overflows the stack.</description></item>
/// <item><description>The document is 20 MB at most, and has MAX_ELEMENTS elements at most.</description></item>
/// <item><description>The namespaces are looked up in the elements that declare them, from
/// the innermost out, and not copied into each element, so that no number of
/// declarations makes the reading slower than the length of the document
/// times its depth.</description></item>
/// <item><description>Nothing is fetched, and no schema is read.</description></item>
/// </list>
/// What is read is XML, and what is not is an error: a character that XML
/// does not have, such as U+0000 or U+FFFF, written or as an entity; an
/// attribute written twice, or not after a space; and a prefix that no
/// element declares. A line break is a line feed, as XML reads a carriage
/// return and the line feed after it, and the tabs and line breaks in the
/// value of an attribute are spaces, as XML normalizes them.
/// <para>
/// The document is UTF-8, or UTF-16 when it starts with a byte order mark;
/// another encoding in the declaration is an error, but for ISO-8859-1 and
/// Windows-1252 in a document whose DOCTYPE is skipped. The bytes that are not
/// valid UTF-8 are the character U+FFFD, one for each part of a sequence that
/// is as much of a character as it is valid for, which is what the Unicode
/// Standard recommends and the decoder of .NET does.
/// </para>
/// </summary>
public sealed class XMLParser {
    // The namespaces of the reserved prefixes xml and xmlns.
    private const string XML_NAMESPACE = "http://www.w3.org/XML/1998/namespace";
    private const string XMLNS_NAMESPACE = "http://www.w3.org/2000/xmlns/";

    /// <summary>How deep the elements of a document may nest.</summary>
    public const int MAX_DEPTH = 256;
    /// <summary>
    /// How many elements a document may have, a million: an invoice of the
    /// 20 MB has fewer than half as many, and an SVG image has its points in
    /// the attributes of its paths, not in elements. It keeps a document of
    /// tiny elements from taking hundreds of megabytes (the review of
    /// 9 October 2026).
    /// </summary>
    public const int MAX_ELEMENTS = 1000000;
    /// <summary>How many bytes a document may be, 20 MB.</summary>
    public const int MAX_SIZE = 20 << 20;
    /// <summary>The message of a document of more than 20 MB.</summary>
    public const string TOO_LARGE = "The document is more than 20 MB.";
    // The namespace of the prefix xml, which every document has without
    // declaring it.
    private const string NAMESPACE_XML = "http://www.w3.org/XML/1998/namespace";

    // The most characters the references to the entities of a DOCTYPE add to a
    // document, so that a short one does not grow into gigabytes.
    private const int MAX_EXPANDED = 1 << 20;
    // The characters of Windows-1252 from 0x80 to 0x9F, which browsers read in
    // ISO-8859-1 too; 0 is one it does not have.
    private static readonly char[] LATIN = {
        '\u20AC', '\0', '\u201A', '\u0192', '\u201E', '\u2026', '\u2020', '\u2021',
        '\u02C6', '\u2030', '\u0160', '\u2039', '\u0152', '\0', '\u017D', '\0',
        '\0', '\u2018', '\u2019', '\u201C', '\u201D', '\u2022', '\u2013', '\u2014',
        '\u02DC', '\u2122', '\u0161', '\u203A', '\u0153', '\0', '\u017E', '\u0178',
    };

    private readonly string xml;
    // True for a document that says that it is in ISO-8859-1 or in Windows-1252,
    // and may
    private bool latin = false;
    // The texts of the entities the DOCTYPE declares, or null, those read
    // already, and the characters their references have added, MAX_EXPANDED at
    // most
    private Dictionary<string, string> declared = null;
    private Dictionary<string, string> expanded = null;
    private int added = 0;
    // True to skip a DOCTYPE, as SVGImage does, and false to refuse it; true
    // also reads a prefix that no element declares as no namespace, as SVG
    // files copied from web pages have xlink:href without xmlns:xlink.
    private readonly bool skipDoctype;
    // The names read, each kept once, as a document repeats a few names
    // millions of times; 4096 at most.
    private readonly Dictionary<string, string> names = new Dictionary<string, string>(StringComparer.Ordinal);
    // The attributes of the tag being read, the list used again for each.
    private readonly List<KeyValuePair<string, string>> attributes = new List<KeyValuePair<string, string>>();
    // The elements read, MAX_ELEMENTS at most
    private int elements;
    private int index;
    private int line = 1;
    private int column = 1;
    // The namespaces each open element declares, the innermost last, and null
    // where it declares none.
    private readonly List<Dictionary<string, string>> scopes = new List<Dictionary<string, string>>();

    private XMLParser(string xml, bool skipDoctype) {
        this.xml = xml;
        this.skipDoctype = skipDoctype;
    }

    /// <summary>
    /// Reads the document and returns its root element. A document type
    /// declaration is refused.
    /// </summary>
    /// <param name="bytes">the document.</param>
    /// <returns>the root element.</returns>
    /// <exception cref="XMLException">The document is not the XML this reads, or is more
    ///     than 20 MB.</exception>
    public static XMLNode Parse(byte[] bytes) {
        return Parse(bytes, false);
    }

    /// <summary>
    /// Reads the document and returns its root element, as Parse does, but
    /// skips a document type declaration, as the SVG files of the drawing
    /// programs have one, of which it reads the entities of text alone. A
    /// document in ISO-8859-1 or in Windows-1252 is read too. A prefix that no element
    /// declares is read as no namespace, as SVG files copied from web pages
    /// have xlink:href without xmlns:xlink, rather than an error.
    /// </summary>
    /// <param name="bytes">the document.</param>
    /// <returns>the root element.</returns>
    /// <exception cref="XMLException">The document is not the XML this reads, or is more
    ///     than 20 MB.</exception>
    public static XMLNode ParseSkippingDoctype(byte[] bytes) {
        return Parse(bytes, true);
    }

    private static XMLNode Parse(byte[] bytes, bool skipDoctype) {
        if (bytes.Length > MAX_SIZE) {
            throw new XMLException(TOO_LARGE);
        }
        int bad;
        bool latin = skipDoctype && IsLatin(bytes);
        XMLParser parser = new XMLParser(Normalize(latin ? DecodeLatin(bytes) : Decode(bytes), out bad), skipDoctype);
        if (skipDoctype && HasUTF8Mark(bytes)) {
            // It is in UTF-8 whatever it says, as browsers have it
            byte[] rest = new byte[Math.Min(bytes.Length - 3, 200)];
            Array.Copy(bytes, 3, rest, 0, rest.Length);
            latin = IsLatin(rest);
        }
        parser.latin = latin;
        if (bad != -1) {
            parser.Skip(bad);
            throw parser.Error("The character U+" + ((int) parser.xml[bad]).ToString("X4",
                    CultureInfo.InvariantCulture) + " is not a character of XML");
        }
        return parser.Document();
    }

    /// <summary>
    /// Reads the document of the stream and returns its root element. The
    /// stream is read to its end, or to the 20 MB a document may be, and is
    /// not closed.
    /// </summary>
    /// <param name="stream">the stream.</param>
    /// <returns>the root element.</returns>
    /// <exception cref="System.IO.IOException">The stream cannot be read.</exception>
    /// <exception cref="XMLException">The document is not the XML this reads, or is more
    ///     than 20 MB.</exception>
    public static XMLNode Parse(Stream stream) {
        return Parse(ReadAll(stream), false);
    }

    /// <summary>
    /// Reads the document of the stream and returns its root element, as
    /// Parse(Stream) does, but skips a document type declaration, of which it
    /// reads the entities of text alone.
    /// </summary>
    /// <param name="stream">the stream.</param>
    /// <returns>the root element.</returns>
    /// <exception cref="System.IO.IOException">The stream cannot be read.</exception>
    /// <exception cref="XMLException">The document is not the XML this reads, or is more
    ///     than 20 MB.</exception>
    public static XMLNode ParseSkippingDoctype(Stream stream) {
        return Parse(ReadAll(stream), true);
    }

    // The bytes of the stream, to the 20 MB a document may be.
    private static byte[] ReadAll(Stream stream) {
        MemoryStream bytes = new MemoryStream();
        byte[] buffer = new byte[8192];
        int count;
        while (bytes.Length <= MAX_SIZE && (count = stream.Read(buffer, 0, buffer.Length)) > 0) {
            bytes.Write(buffer, 0, count);
        }
        if (bytes.Length > MAX_SIZE) {
            throw new XMLException(TOO_LARGE);
        }
        return bytes.ToArray();
    }

    // Whether the document starts with the byte order mark of UTF-8.
    private static bool HasUTF8Mark(byte[] bytes) {
        return bytes.Length >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF;
    }

    // Whether the declaration of the document says that it is in ISO-8859-1 or
    // in Windows-1252, as those of older drawing programs are.
    private static bool IsLatin(byte[] bytes) {
        char[] first = new char[Math.Min(bytes.Length, 200)];
        for (int i = 0; i < first.Length; i++) {
            first[i] = (char) bytes[i];
        }
        string declaration = new string(first);
        int end = declaration.IndexOf("?>", StringComparison.Ordinal);
        if (!declaration.StartsWith("<?xml", StringComparison.Ordinal) || end == -1) {
            return false;
        }
        declaration = declaration.Substring(0, end);
        int encoding = declaration.IndexOf("encoding", StringComparison.Ordinal);
        if (encoding == -1) {
            return false;
        }
        string name = declaration.Substring(encoding + "encoding".Length).TrimStart(' ', '\t', '\r', '\n', '=');
        if (name.Length == 0 || (name[0] != '"' && name[0] != '\'')) {
            return false;
        }
        int close = name.IndexOf(name[0], 1);
        name = (close == -1) ? name.Substring(1) : name.Substring(1, close - 1);
        switch (name.ToLowerInvariant()) {
        case "iso-8859-1":
        case "latin1":
        case "windows-1252":
        case "us-ascii":
            return true;
        default:
            return false;
        }
    }

    // The characters of the bytes, one of each.
    private static string DecodeLatin(byte[] bytes) {
        char[] characters = new char[bytes.Length];
        for (int i = 0; i < bytes.Length; i++) {
            byte b = bytes[i];
            characters[i] = (b >= 0x80 && b < 0xA0 && LATIN[b - 0x80] != '\0') ? LATIN[b - 0x80] : (char) b;
        }
        return new string(characters);
    }

    // The characters of the document: UTF-8, or the UTF-16 of a byte order
    // mark, without the mark. A half of a character that has no other half,
    // and a last byte with no pair, is the replacement character, and what
    // follows is read as it stands, which is what the decoder of .NET does
    // and what the four ports agree on. The Java decodes UTF-16 itself, as
    // its decoder swallows the code unit after a lone half.
    private static string Decode(byte[] bytes) {
        if (bytes.Length >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF) {
            return Encoding.BigEndianUnicode.GetString(bytes, 2, bytes.Length - 2);
        }
        if (bytes.Length >= 2 && bytes[0] == 0xFF && bytes[1] == 0xFE) {
            return Encoding.Unicode.GetString(bytes, 2, bytes.Length - 2);
        }
        if (HasUTF8Mark(bytes)) {
            return Encoding.UTF8.GetString(bytes, 3, bytes.Length - 3);
        }
        return Encoding.UTF8.GetString(bytes);
    }

    // Makes each line break of the document a line feed, as XML reads a
    // carriage return and the line feed after it, and a carriage return on
    // its own, and returns the characters and, in bad, where the first of them
    // is that is not a character of XML, or -1: the control characters other
    // than the tab and the line breaks, and U+FFFE and U+FFFF. A half of a
    // character outside the basic plane is always one of a pair here, as the
    // decoder makes the one without the other U+FFFD.
    private static string Normalize(string xml, out int bad) {
        bad = -1;
        StringBuilder buf = null;
        for (int i = 0; i < xml.Length; i++) {
            char ch = xml[i];
            if (ch == '\r') {
                if (buf == null) {
                    buf = new StringBuilder(xml.Length);
                    buf.Append(xml, 0, i);
                }
                buf.Append('\n');
                if (i + 1 < xml.Length && xml[i + 1] == '\n') {
                    i++;
                }
                continue;
            }
            if (bad == -1 && !IsXMLCharacter(ch)) {
                bad = (buf == null) ? i : buf.Length;
            }
            if (buf != null) {
                buf.Append(ch);
            }
        }
        return (buf == null) ? xml : buf.ToString();
    }

    // Whether the code unit is of a character XML has: all but the control
    // characters other than the tab and the line breaks, and U+FFFE and U+FFFF.
    private static bool IsXMLCharacter(char ch) {
        return ch == '\t' || ch == '\n' || ch == '\r'
                || (ch >= 0x20 && ch != '\uFFFE' && ch != '\uFFFF');
    }

    // --- The document -------------------------------------------------------

    private XMLNode Document() {
        Prolog();
        XMLNode root = Element();
        while (index < xml.Length) {
            if (IsWhitespace(Peek())) {
                Next();
            } else if (Ahead("<!--")) {
                Comment();
            } else if (Ahead("<?")) {
                ProcessingInstruction();
            } else {
                throw Error("There is more than the one element of the document");
            }
        }
        return root;
    }

    // The declaration, the comments, the processing instructions and the
    // DOCTYPE before the root element; a DOCTYPE is refused unless it is
    // skipped.
    private void Prolog() {
        while (index < xml.Length) {
            if (IsWhitespace(Peek())) {
                Next();
            } else if (index == 0 && Ahead("<?xml") && index + 5 < xml.Length && IsWhitespace(xml[index + 5])) {
                // The declaration, and not a processing instruction whose name
                // starts with xml, as xml-stylesheet (the review of 9 October 2026)
                Declaration();
            } else if (Ahead("<!--")) {
                Comment();
            } else if (Ahead("<?")) {
                ProcessingInstruction();
            } else if (Ahead("<!DOCTYPE")) {
                if (!skipDoctype) {
                    throw Error("A document type declaration is not read, as its entities are not");
                }
                Doctype();
            } else if (Peek() == '<') {
                return;
            } else {
                throw Error("The document starts with text");
            }
        }
        throw Error("The document has no element");
    }

    // <!DOCTYPE svg PUBLIC "..." "..." [ ... ]>: skipped to its end, its
    // internal subset too, past the > of its declarations, of its comments and
    // of its quoted strings. Its entities of text are kept.
    private void Doctype() {
        Skip("<!DOCTYPE".Length);
        int depth = 0;
        while (index < xml.Length) {
            char ch = Peek();
            if (Ahead("<!ENTITY")) {
                DeclareEntity();
            } else if (Ahead("<!--")) {
                int end = xml.IndexOf("-->", index + 4, StringComparison.Ordinal);
                if (end == -1) {
                    throw Error("A comment of the document type declaration does not end");
                }
                Skip(end + 3 - index);
                continue;
            } else if (Ahead("<?")) {
                // A processing instruction, whose text can hold a quote, as
                // <?pi don't ?> (the review of 9 October 2026)
                int end = xml.IndexOf("?>", index + 2, StringComparison.Ordinal);
                if (end == -1) {
                    throw Error("A processing instruction of the document type declaration does not end");
                }
                Skip(end + 2 - index);
                continue;
            } else if (ch == '"' || ch == '\'') {
                char quote = Next();
                while (index < xml.Length && Peek() != quote) {
                    Next();
                }
                if (index >= xml.Length) {
                    throw Error("A string of the document type declaration does not end");
                }
            } else if (ch == '[') {
                depth++;
            } else if (ch == ']') {
                depth--;
            } else if (ch == '>' && depth <= 0) {
                Next();
                return;
            }
            Next();
        }
        throw Error("The document type declaration does not end");
    }

    // <?xml version="1.0" encoding="UTF-8"?>: the encoding is UTF-8 or the
    // UTF-16 of the byte order mark.
    private void Declaration() {
        int end = xml.IndexOf("?>", index, StringComparison.Ordinal);
        if (end == -1) {
            throw Error("The declaration does not end");
        }
        string declaration = xml.Substring(index, end - index);
        int encoding = declaration.IndexOf("encoding", StringComparison.Ordinal);
        if (encoding != -1) {
            int quote = -1;
            for (int i = encoding + "encoding".Length; i < declaration.Length; i++) {
                char ch = declaration[i];
                if (ch == '"' || ch == '\'') {
                    quote = i;
                    break;
                }
            }
            int close = (quote == -1) ? -1 : declaration.IndexOf(declaration[quote], quote + 1);
            string name = (close == -1) ? "" : declaration.Substring(quote + 1, close - quote - 1);
            if (!latin && !string.Equals(name, "UTF-8", StringComparison.OrdinalIgnoreCase)
                    && !string.Equals(name, "UTF-16", StringComparison.OrdinalIgnoreCase)
                    && !string.Equals(name, "UTF-16BE", StringComparison.OrdinalIgnoreCase)
                    && !string.Equals(name, "UTF-16LE", StringComparison.OrdinalIgnoreCase)) {
                throw Error("The encoding " + name + " is not read, only UTF-8 and UTF-16");
            }
        }
        Skip(end + 2 - index);
    }

    private void Comment() {
        // The end is after the <!-- the comment starts with, which <!--> and
        // <!---> are not the end of.
        int end = xml.IndexOf("-->", index + 4, StringComparison.Ordinal);
        if (end == -1) {
            throw Error("The comment does not end");
        }
        // A comment has no -- in it, and does not end with -, as XML has it
        // (review of 12 October 2026, R31)
        int dashes = xml.IndexOf("--", index + 4, StringComparison.Ordinal);
        if ((dashes != -1 && dashes < end) || (end > index + 4 && xml[end - 1] == '-')) {
            throw Error("A comment has -- in it");
        }
        Skip(end + 3 - index);
    }

    private void ProcessingInstruction() {
        int end = xml.IndexOf("?>", index + 2, StringComparison.Ordinal);
        if (end == -1) {
            throw Error("The processing instruction does not end");
        }
        // Its name is not xml, in any case, which is the declaration's alone:
        // a declaration after a space was read as a processing instruction,
        // and the encoding it named was not looked at (review of 12 October
        // 2026, R30)
        int target = index + 2;
        while (target < end && !IsWhitespace(xml[target])) {
            target++;
        }
        if (String.Equals(xml.Substring(index + 2, target - index - 2), "xml", StringComparison.OrdinalIgnoreCase)) {
            throw Error("The XML declaration is not at the start of the document");
        }
        // It starts with its target, a name, which <?> and <? pi?> have not.
        if (!IsName(xml.Substring(index + 2, target - index - 2))) {
            throw Error("The processing instruction has no target");
        }
        Skip(end + 2 - index);
    }

    // --- The elements -------------------------------------------------------

    // The root element and the elements in it, which are read one after
    // another with a stack and not by recursion, so that a document of any
    // depth is read in the stack of this call alone.
    private XMLNode Element() {
        XMLNode root = null;
        List<XMLNode> open = new List<XMLNode>();
        while (true) {
            if (index >= xml.Length) {
                throw Error("The element " + open[open.Count - 1].GetName() + " does not end");
            }
            if (Ahead("<!--")) {
                Comment();
            } else if (Ahead("<![CDATA[")) {
                CharacterData(open);
            } else if (Ahead("<?")) {
                ProcessingInstruction();
            } else if (Ahead("</")) {
                CloseTag(open);
                if (open.Count == 0) {
                    return root;
                }
            } else if (Peek() == '<') {
                if (open.Count >= MAX_DEPTH) {
                    throw Error("The elements nest more than "
                            + MAX_DEPTH.ToString(CultureInfo.InvariantCulture) + " deep");
                }
                if (root != null && open.Count == 0) {
                    throw Error("There is more than the one element of the document");
                }
                if (elements == MAX_ELEMENTS) {
                    throw Error("The document has more than "
                            + MAX_ELEMENTS.ToString(CultureInfo.InvariantCulture) + " elements");
                }
                elements++;
                XMLNode node = OpenTag(open);
                if (root == null) {
                    root = node;
                }
                if (open.Count == 0) {
                    return root;     // An empty root element, <svg/>
                }
            } else {
                Text(open);
            }
        }
    }

    // <name attribute="value"> or <name/>: the element, added to the one it is
    // in, and open until its closing tag unless it closes itself.
    private XMLNode OpenTag(List<XMLNode> open) {
        Next();     // The <
        string name = Name();
        if (name.Length == 0) {
            throw Error("A tag has no name");
        }
        if (!IsName(name)) {
            throw Error("The name of the tag " + name + " is not a name of XML");
        }
        Dictionary<string, string> declared = null;
        attributes.Clear();
        HashSet<string> written = null;     // Past a few attributes, which are compared one by one
        for (bool first = true; ; first = false) {
            bool spaced = index < xml.Length && IsWhitespace(Peek());
            SkipWhitespace();
            char ch = Peek();
            if (ch == '>' || ch == '/') {
                break;
            }
            // An attribute is after a space: XML has no name="1"other="2".
            if (!spaced) {
                if (first) {
                    throw Error("The name of the tag " + name + " is not followed by a space");
                }
                throw Error("The attributes of " + name + " are not separated by a space");
            }
            string attributeName = Name();
            if (attributeName.Length == 0) {
                throw Error("The attributes of " + name + " are not a name and a value");
            }
            // xmlns: is refused below, for its empty prefix
            if (!IsName(attributeName) && attributeName != "xmlns:") {
                throw Error("The name of the attribute " + attributeName + " of " + name
                        + " is not a name of XML");
            }
            SkipWhitespace();
            if (Peek() != '=') {
                throw Error("The attribute " + attributeName + " of " + name + " has no value");
            }
            Next();
            SkipWhitespace();
            string value = AttributeValue();
            bool twice = false;
            if (written != null) {
                twice = written.Contains(attributeName);
            } else {
                foreach (KeyValuePair<string, string> attribute in attributes) {
                    twice = twice || attribute.Key == attributeName;
                }
                if (attributes.Count >= 16) {
                    written = new HashSet<string>(StringComparer.Ordinal);
                    foreach (KeyValuePair<string, string> attribute in attributes) {
                        written.Add(attribute.Key);
                    }
                }
            }
            if (twice) {
                throw Error("The attribute " + attributeName + " of " + name + " is written twice");
            }
            if (written != null) {
                written.Add(attributeName);
            }
            if (attributeName == "xmlns" || attributeName.StartsWith("xmlns:", StringComparison.Ordinal)) {
                if (declared == null) {
                    declared = new Dictionary<string, string>(StringComparer.Ordinal);
                }
                string prefix = "";
                if (attributeName != "xmlns") {
                    prefix = attributeName.Substring(6);
                    if (prefix.Length == 0) {
                        throw Error("A namespace of " + name + " is declared for an empty prefix");
                    }
                    // A prefix stands for a namespace, and the default
                    // namespace is the only one that may be none.
                    if (value.Length == 0) {
                        throw Error("The prefix " + prefix + " of " + name
                                + " is declared as no namespace");
                    }
                }
                // The prefixes xml and xmlns are reserved: xml stands for its
                // namespace alone, and xmlns and its namespace are never
                // declared (review of 12 October 2026, C9).
                if (prefix == "xmlns" || (prefix == "xml") != (value == XML_NAMESPACE)
                        || value == XMLNS_NAMESPACE) {
                    throw Error("The attribute " + attributeName + " of " + name
                            + " declares a reserved prefix or namespace");
                }
                declared[prefix] = value;
            }
            attributes.Add(new KeyValuePair<string, string>(attributeName, value));
        }
        // The namespace of the element is the one its prefix stands for in the
        // element itself or in the nearest element it is in that declares it.
        string ns = NamespaceOf(PrefixOf(name), declared);
        if (ns == null) {
            if (!skipDoctype) {
                throw Error("The prefix " + PrefixOf(name) + " of " + name + " is not declared");
            }
            ns = "";
        }
        int colon = name.IndexOf(':');
        XMLNode node = new XMLNode(name, (colon == -1) ? name : Kept(name.Substring(colon + 1)), ns);
        if (!skipDoctype) {
            // Two attributes of the same namespace and local name are one
            // attribute written twice, as a:x and b:x of one namespace (review
            // of 12 October 2026, R31)
            Dictionary<string, string> expanded = null;
            foreach (KeyValuePair<string, string> attribute in attributes) {
                string prefix = PrefixOf(attribute.Key);
                if (prefix.Length != 0 && prefix != "xmlns") {
                    string attributeNamespace = NamespaceOf(prefix, declared);
                    if (attributeNamespace == null) {
                        throw Error("The prefix " + prefix + " of the attribute " + attribute.Key
                                + " of " + name + " is not declared");
                    }
                    if (expanded == null) {
                        expanded = new Dictionary<string, string>();
                    }
                    string key = attributeNamespace + " " + attribute.Key.Substring(prefix.Length + 1);
                    if (expanded.TryGetValue(key, out string other)) {
                        throw Error("The attributes " + other + " and " + attribute.Key + " of " + name
                                + " are the same attribute");
                    }
                    expanded[key] = attribute.Key;
                }
            }
        }
        if (attributes.Count != 0) {
            node.SetAttributes(attributes.ToArray());
        }
        if (open.Count != 0) {
            open[open.Count - 1].AddChild(node);
        }
        bool empty = Peek() == '/';
        if (empty) {
            Next();
        }
        if (Peek() != '>') {
            throw Error("The tag " + name + " does not end with >");
        }
        Next();
        if (!empty) {
            open.Add(node);
            scopes.Add(declared);
        }
        return node;
    }

    // The prefix of the name, the part before its colon, or an empty string
    // when it has none.
    private static string PrefixOf(string name) {
        int colon = name.IndexOf(':');
        return (colon == -1) ? "" : name.Substring(0, colon);
    }

    // The namespace the prefix stands for, in the namespaces the element
    // declares and then in the ones of the elements it is in, from the
    // innermost out, or null when it stands for none. No prefix is the default
    // namespace, which is none where no element declares one, and xml is the
    // namespace of XML itself.
    private string NamespaceOf(string prefix, Dictionary<string, string> declared) {
        string ns;
        if (declared != null && declared.TryGetValue(prefix, out ns)) {
            return ns;
        }
        for (int i = scopes.Count - 1; i >= 0; i--) {
            if (scopes[i] != null && scopes[i].TryGetValue(prefix, out ns)) {
                return ns;
            }
        }
        if (prefix.Length == 0) {
            return "";
        }
        return (prefix == "xml") ? NAMESPACE_XML : null;
    }

    // </name>, which ends the element that is open.
    private void CloseTag(List<XMLNode> open) {
        Skip(2);    // The </
        string name = Name();
        SkipWhitespace();
        if (Peek() != '>') {
            throw Error("The closing tag of " + name + " does not end with >");
        }
        Next();
        if (open.Count == 0) {
            throw Error("The closing tag of " + name + " closes no element");
        }
        XMLNode node = open[open.Count - 1];
        open.RemoveAt(open.Count - 1);
        scopes.RemoveAt(scopes.Count - 1);
        if (node.GetName() != name) {
            throw Error("The element " + node.GetName() + " is closed by the tag of " + name);
        }
    }

    // <![CDATA[ the text as it is ]]>
    private void CharacterData(List<XMLNode> open) {
        int end = xml.IndexOf("]]>", index, StringComparison.Ordinal);
        if (end == -1) {
            throw Error("The character data does not end");
        }
        if (open.Count == 0) {
            throw Error("There is text outside the element of the document");
        }
        int start = index + "<![CDATA[".Length;
        open[open.Count - 1].AddText(xml.Substring(start, end - start));
        Skip(end + 3 - index);
    }

    // The text up to the next <, with its entities read. It has no ]]>, which
    // ends character data alone (review of 12 October 2026, R31).
    private void Text(List<XMLNode> open) {
        StringBuilder buf = new StringBuilder();
        while (index < xml.Length && Peek() != '<') {
            if (Peek() == ']' && String.CompareOrdinal(xml, index, "]]>", 0, 3) == 0) {
                throw Error("The text has ]]> in it");
            }
            char ch = Next();
            if (ch == '&') {
                buf.Append(Entity());
            } else {
                buf.Append(ch);
            }
        }
        if (open.Count == 0) {
            if (Trim(buf.ToString()).Length == 0) {
                return;
            }
            throw Error("There is text outside the element of the document");
        }
        open[open.Count - 1].AddText(buf.ToString());
    }

    // Keeps the text of the entity whose declaration is next, as
    // <!ENTITY ns_svg "http://www.w3.org/2000/svg">, the first of its name, as
    // XML has it. An entity of a file or an address, and one of the DOCTYPE
    // itself, with a %, are left out. The declaration is not skipped.
    private void DeclareEntity() {
        int start = SpacesEnd(index + "<!ENTITY".Length);
        if (start == index + "<!ENTITY".Length) {
            return;
        }
        int i = start;
        while (i < xml.Length) {
            int ch = xml[i];
            int count = 1;
            if (Char.IsHighSurrogate(xml[i]) && i + 1 < xml.Length && Char.IsLowSurrogate(xml[i + 1])) {
                ch = Char.ConvertToUtf32(xml[i], xml[i + 1]);
                count = 2;
            }
            if (!IsNameStart(ch) && !IsNameRest(ch)) {
                break;
            }
            i += count;
        }
        string name = xml.Substring(start, i - start);
        start = SpacesEnd(i);
        if (name.Length == 0 || start == i || start >= xml.Length || (xml[start] != '"' && xml[start] != '\'')) {
            return;
        }
        if (declared != null && declared.ContainsKey(name)) {
            return;
        }
        int end = xml.IndexOf(xml[start], start + 1);
        if (end != -1) {
            if (declared == null) {
                declared = new Dictionary<string, string>(StringComparer.Ordinal);
                expanded = new Dictionary<string, string>(StringComparer.Ordinal);
            }
            declared[name] = xml.Substring(start + 1, end - start - 1);
        }
    }

    // Where the spaces at i end.
    private int SpacesEnd(int i) {
        while (i < xml.Length && (xml[i] == ' ' || xml[i] == '\t' || xml[i] == '\n')) {
            i++;
        }
        return i;
    }

    // Returns the text of an entity of the DOCTYPE, in which the characters of
    // XML and the numeric ones are read; markup and another entity of the
    // DOCTYPE are not.
    private string DeclaredEntity(string name) {
        string text;
        if (!expanded.TryGetValue(name, out text)) {
            XMLParser value = new XMLParser(declared[name], false);
            StringBuilder buf = new StringBuilder();
            while (value.index < value.xml.Length) {
                char ch = value.Next();
                if (ch == '<') {
                    throw Error("The entity &" + name + "; has markup in it, which is not read");
                } else if (ch == '&') {
                    string characters;
                    try {
                        characters = value.Entity();
                    } catch (XMLException) {
                        throw Error("The entity &" + name + "; has an & in it that is not read");
                    }
                    buf.Append(characters);
                } else {
                    buf.Append((ch == '\t' || ch == '\n') ? ' ' : ch);
                }
            }
            text = buf.ToString();
            expanded[name] = text;
        }
        foreach (char ch in text) {
            if (!Char.IsLowSurrogate(ch)) {
                added++;
            }
        }
        if (added > MAX_EXPANDED) {
            throw Error("The entities of the document type declaration add too much to the document");
        }
        return text;
    }

    // The &lt;, &gt;, &amp;, &quot; and &apos; of XML, and the numeric ones,
    // such as &#160; and &#xA0;. The & is read.
    private string Entity() {
        int end = xml.IndexOf(';', index);
        if (end == -1 || end - index > 64) {
            throw Error("An & that is not an entity, such as &amp;");
        }
        string name = xml.Substring(index, end - index);
        Skip(end + 1 - index);
        if (name == "lt") {
            return "<";
        } else if (name == "gt") {
            return ">";
        } else if (name == "amp") {
            return "&";
        } else if (name == "quot") {
            return "\"";
        } else if (name == "apos") {
            return "'";
        } else if (name.StartsWith("#", StringComparison.Ordinal)) {
            bool hex = name.Length > 1 && (name[1] == 'x' || name[1] == 'X');
            string digits = name.Substring(hex ? 2 : 1);
            // The digits of XML and no others: int.Parse takes a sign, so it
            // reads &#+65;, which is not a number of XML. The number is read as
            // a long, since a hexadecimal one of eight digits is more than an
            // int holds, and such a number is no number of XML either.
            long code = -1;
            long number;
            if (IsNumber(digits, hex) && long.TryParse(digits,
                    hex ? NumberStyles.AllowHexSpecifier : NumberStyles.None,
                    CultureInfo.InvariantCulture, out number)
                    && number >= 0 && number <= int.MaxValue) {
                code = number;
            }
            if (code == -1) {
                throw Error("The character &" + name + "; is not a number");
            }
            if (code > 0x10FFFF || (code >= 0xD800 && code <= 0xDFFF)
                    || (code <= 0xFFFF && !IsXMLCharacter((char) code))) {
                throw Error("The character &" + name + "; is not a character of XML");
            }
            return char.ConvertFromUtf32((int) code);
        }
        if (declared != null && declared.ContainsKey(name)) {
            return DeclaredEntity(name);
        }
        throw Error("The entity &" + name + "; is not one of XML, and this reads no others");
    }

    // --- The characters -----------------------------------------------------

    // A name of an element or of an attribute: what stands before the
    // whitespace, the =, the / or the > after it.
    private string Name() {
        int start = index;
        while (index < xml.Length) {
            char ch = Peek();
            if (IsWhitespace(ch) || ch == '=' || ch == '/' || ch == '>' || ch == '<') {
                break;
            }
            Next();
        }
        return Kept(xml.Substring(start, index - start));
    }

    // The name, the one read before when there is one, so that a name written
    // millions of times is kept once.
    private string Kept(string name) {
        string kept;
        if (names.TryGetValue(name, out kept)) {
            return kept;
        }
        if (names.Count < 4096) {
            names[name] = name;
        }
        return name;
    }

    // "value" or 'value', with its entities read.
    private string AttributeValue() {
        char quote = Peek();
        if (quote != '"' && quote != '\'') {
            throw Error("The value of an attribute is not in quotes");
        }
        Next();
        StringBuilder buf = new StringBuilder();
        while (true) {
            if (index >= xml.Length) {
                throw Error("The value of an attribute does not end");
            }
            char ch = Next();
            if (ch == quote) {
                return buf.ToString();
            } else if (ch == '<') {
                throw Error("The value of an attribute holds a <");
            } else if (ch == '&') {
                buf.Append(Entity());
            } else if (ch == '\t' || ch == '\n') {
                // XML makes each tab and line break of a value a space, and
                // keeps the ones written as entities, such as &#10;.
                buf.Append(' ');
            } else {
                buf.Append(ch);
            }
        }
    }

    // Whether the characters at the index are the text, compared ordinally.
    private bool Ahead(string text) {
        return index + text.Length <= xml.Length
                && string.CompareOrdinal(xml, index, text, 0, text.Length) == 0;
    }

    private char Peek() {
        return (index < xml.Length) ? xml[index] : '\0';
    }

    private char Next() {
        char ch = xml[index++];
        if (ch == '\n') {
            line++;
            column = 1;
        } else {
            column++;
        }
        return ch;
    }

    private void Skip(int count) {
        for (int i = 0; i < count && index < xml.Length; i++) {
            Next();
        }
    }

    private void SkipWhitespace() {
        while (index < xml.Length && IsWhitespace(Peek())) {
            Next();
        }
    }

    // A number of a numeric entity: the digits 0 to 9, and a to f as well when
    // the entity is hexadecimal, in ASCII and in no other script.
    private static bool IsNumber(string digits, bool hex) {
        if (digits.Length == 0) {
            return false;
        }
        for (int i = 0; i < digits.Length; i++) {
            char ch = digits[i];
            if (ch >= '0' && ch <= '9') {
                continue;
            }
            if (hex && ((ch >= 'a' && ch <= 'f') || (ch >= 'A' && ch <= 'F'))) {
                continue;
            }
            return false;
        }
        return true;
    }

    // Returns true when the name is one of XML with namespaces: a letter, _ or
    // another start character of a name of XML 1.0, then its name characters,
    // with no more than one colon, between a prefix and a local name. The name
    // of a tag was anything up to a space, = / > or <, as <a"b/>, <1/> and
    // <!x/> (review of 12 October 2026, R31).
    private static bool IsName(string name) {
        int colons = 0;
        bool start = true;
        for (int i = 0; i < name.Length; ) {
            int ch = name[i];
            if (Char.IsHighSurrogate(name[i]) && i + 1 < name.Length && Char.IsLowSurrogate(name[i + 1])) {
                ch = Char.ConvertToUtf32(name[i], name[i + 1]);
                i += 2;
            } else {
                i++;
            }
            if (ch == ':') {
                colons++;
                if (start || colons > 1) {
                    return false;
                }
                start = true;
            } else if (start) {
                if (!IsNameStart(ch)) {
                    return false;
                }
                start = false;
            } else if (!IsNameStart(ch) && !IsNameRest(ch)) {
                return false;
            }
        }
        return !start;
    }

    // Returns true when the character may start a name of XML 1.0, a colon
    // aside.
    private static bool IsNameStart(int ch) {
        return (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z') || ch == '_'
                || (ch >= 0xC0 && ch <= 0xD6) || (ch >= 0xD8 && ch <= 0xF6) || (ch >= 0xF8 && ch <= 0x2FF)
                || (ch >= 0x370 && ch <= 0x37D) || (ch >= 0x37F && ch <= 0x1FFF) || (ch >= 0x200C && ch <= 0x200D)
                || (ch >= 0x2070 && ch <= 0x218F) || (ch >= 0x2C00 && ch <= 0x2FEF) || (ch >= 0x3001 && ch <= 0xD7FF)
                || (ch >= 0xF900 && ch <= 0xFDCF) || (ch >= 0xFDF0 && ch <= 0xFFFD) || (ch >= 0x10000 && ch <= 0xEFFFF);
    }

    // Returns true when the character may be in a name of XML 1.0, after its
    // first, besides those that may start it.
    private static bool IsNameRest(int ch) {
        return ch == '-' || ch == '.' || (ch >= '0' && ch <= '9') || ch == 0xB7
                || (ch >= 0x300 && ch <= 0x36F) || (ch >= 0x203F && ch <= 0x2040);
    }

    private static bool IsWhitespace(char ch) {
        return ch == ' ' || ch == '\t' || ch == '\n' || ch == '\r';
    }

    /// <summary>
    /// Returns the text without the characters up to and including the space
    /// at its two ends, as the trim of Java does, and not the characters that
    /// Unicode calls whitespace, as the Trim of C# does.
    /// </summary>
    /// <param name="text">the text.</param>
    /// <returns>the text trimmed.</returns>
    public static string Trim(string text) {
        int start = 0;
        int end = text.Length;
        while (start < end && text[start] <= ' ') {
            start++;
        }
        while (start < end && text[end - 1] <= ' ') {
            end--;
        }
        return text.Substring(start, end - start);
    }

    private XMLException Error(string message) {
        return new XMLException(message
                + ", at line " + line.ToString(CultureInfo.InvariantCulture)
                + " column " + column.ToString(CultureInfo.InvariantCulture));
    }
}
}   // End of namespace PDFjet.NET
