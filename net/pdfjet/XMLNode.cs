/*
 * XMLNode.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// An element of an XML document that XMLParser read: its name, its
/// attributes, its text and the elements in it.
/// <para>
/// The elements are found by a path of the names without their prefix, such as
/// "SupplyChainTradeTransaction/ApplicableHeaderTradeAgreement/BuyerReference",
/// because the prefixes of an invoice are its own: what one writes as ram:ID
/// another writes as a:ID. A * matches an element of any name.
/// </para>
/// </summary>
public sealed class XMLNode {
    private readonly string name;
    private readonly string localName;
    private readonly string ns;
    // The attributes in the order they are written, each once, as the parser
    // refuses a name written twice; in an array and with no dictionary of
    // them, and the children and the text made when there are some, which
    // made an element of an SVG of millions several times larger (the review
    // of 9 October 2026).
    private KeyValuePair<string, string>[] attributes = NoAttributes;
    private List<XMLNode> children;
    private StringBuilder text;
    // Where the text after a child starts, for an element with both: the
    // number of children before it and its offset in the text, one pair after
    // the other; null for the many elements without, as an SVG's text has.
    private int[] marks;
    private int markCount;

    private static readonly KeyValuePair<string, string>[] NoAttributes = new KeyValuePair<string, string>[0];

    // The name, the name without its prefix and the namespace, which the
    // parser keeps once each.
    internal XMLNode(string name, string localName, string ns) {
        this.name = name;
        this.localName = localName;
        this.ns = ns;
    }

    // The name without its prefix, the part after its colon.
    internal static string LocalNameOf(string name) {
        int colon = name.IndexOf(':');
        return (colon == -1) ? name : name.Substring(colon + 1);
    }

    internal void SetAttributes(KeyValuePair<string, string>[] attributes) {
        this.attributes = attributes;
    }

    // Returns how many attributes it has.
    internal int CountAttributes() {
        return attributes.Length;
    }

    internal void AddChild(XMLNode child) {
        if (children == null) {
            children = new List<XMLNode>();
        }
        children.Add(child);
    }

    internal void AddText(string characters) {
        if (text == null) {
            text = new StringBuilder();
        }
        if (children != null) {
            if (marks == null) {
                marks = new int[4];
            } else if (markCount + 2 > marks.Length) {
                Array.Resize(ref marks, marks.Length*2);
            }
            marks[markCount++] = children.Count;
            marks[markCount++] = text.Length;
        }
        text.Append(characters);
    }

    // Returns the text and the elements in this one in the order of the
    // document: a string for each piece of text, an XMLNode for each element.
    internal List<object> GetContent() {
        List<object> content = new List<object>();
        int childCount = (children == null) ? 0 : children.Count;
        int textLength = (text == null) ? 0 : text.Length;
        int child = 0;
        int from = 0;
        for (int i = 0; i <= markCount; i += 2) {
            // The text up to the next mark, or to the end, then the children
            // before the text after the mark.
            int nextChild = (i < markCount) ? marks[i] : childCount;
            int to = (i < markCount) ? marks[i + 1] : textLength;
            if (to > from) {
                content.Add(text.ToString(from, to - from));
                from = to;
            }
            while (child < nextChild) {
                content.Add(children[child++]);
            }
        }
        return content;
    }

    /// <summary>
    /// Returns the name of the element as the document writes it, with its
    /// prefix when it has one, such as svg:path.
    /// </summary>
    /// <returns>the name.</returns>
    public string GetName() {
        return name;
    }

    /// <summary>Returns the name of the element without its prefix, such as ID.</summary>
    /// <returns>the name without its prefix.</returns>
    public string GetLocalName() {
        return localName;
    }

    /// <summary>
    /// Returns the namespace of the element, the URI its prefix stands for, or
    /// an empty string when it is in no namespace.
    /// </summary>
    /// <returns>the namespace.</returns>
    public string GetNamespace() {
        return ns;
    }

    /// <summary>
    /// Returns the text of the element, the characters in it that are not in
    /// the elements it holds, as they are written.
    /// </summary>
    /// <returns>the text.</returns>
    public string GetText() {
        return (text == null) ? "" : text.ToString();
    }

    /// <summary>Returns the elements in this one, in their order.</summary>
    /// <returns>the elements.</returns>
    public List<XMLNode> GetChildren() {
        return (children == null) ? new List<XMLNode>() : new List<XMLNode>(children);
    }

    /// <summary>
    /// Returns the value of the attribute of that name, by its name with its
    /// prefix, such as unitCode or ram:unitCode, or null when it has none.
    /// </summary>
    /// <param name="attributeName">the name of the attribute.</param>
    /// <returns>the value, or null.</returns>
    public string GetAttribute(string attributeName) {
        foreach (KeyValuePair<string, string> attribute in attributes) {
            if (attribute.Key == attributeName) {
                return attribute.Value;
            }
        }
        // By its name without its prefix; a namespace declaration, xmlns:name,
        // is not an attribute of that name
        foreach (KeyValuePair<string, string> attribute in attributes) {
            string key = attribute.Key;
            int colon = key.IndexOf(':');
            if (colon != -1 && !key.StartsWith("xmlns:", StringComparison.Ordinal)
                    && key.Length - (colon + 1) == attributeName.Length
                    && string.CompareOrdinal(key, colon + 1, attributeName, 0, attributeName.Length) == 0) {
                return attribute.Value;
            }
        }
        return null;
    }

    /// <summary>
    /// Returns the attributes of the element, by their names as the document
    /// writes them.
    /// </summary>
    /// <returns>the attributes.</returns>
    public Dictionary<string, string> GetAttributes() {
        // A Dictionary keeps the order of the keys that are added to it and
        // never removed, as the LinkedHashMap of the Java does.
        Dictionary<string, string> copy = new Dictionary<string, string>(attributes.Length, StringComparer.Ordinal);
        foreach (KeyValuePair<string, string> attribute in attributes) {
            copy[attribute.Key] = attribute.Value;
        }
        return copy;
    }

    /// <summary>
    /// Returns the elements at the path under this one, none when there are
    /// none: the names of the path are the names without their prefix, and a *
    /// matches an element of any name.
    /// </summary>
    /// <param name="path">the path, such as "IncludedSupplyChainTradeLineItem/SpecifiedTradeProduct/Name".</param>
    /// <returns>the elements.</returns>
    public List<XMLNode> FindAll(string path) {
        List<XMLNode> found = new List<XMLNode>();
        found.Add(this);
        foreach (string step in path.Split('/')) {
            if (step.Length == 0) {
                continue;
            }
            List<XMLNode> next = new List<XMLNode>();
            foreach (XMLNode node in found) {
                if (node.children == null) {
                    continue;
                }
                foreach (XMLNode child in node.children) {
                    if (step == "*" || step == child.localName) {
                        next.Add(child);
                    }
                }
            }
            found = next;
        }
        return found;
    }

    /// <summary>Returns the first element at the path under this one, or null.</summary>
    /// <param name="path">the path.</param>
    /// <returns>the element, or null.</returns>
    public XMLNode Find(string path) {
        List<XMLNode> found = FindAll(path);
        return (found.Count == 0) ? null : found[0];
    }

    /// <summary>
    /// Returns the text of the first element at the path under this one,
    /// without the spaces and line breaks at its ends, or null when the path
    /// has no element.
    /// </summary>
    /// <param name="path">the path.</param>
    /// <returns>the text, or null.</returns>
    public string GetValue(string path) {
        XMLNode node = Find(path);
        return (node == null) ? null : XMLParser.Trim(node.GetText());
    }
}
}   // End of namespace PDFjet.NET
