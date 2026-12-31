/*
 * Addresses.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;
using System.Collections.Generic;
using System.Text;

namespace PDFjet.NET {
/// <summary>
/// The web and email addresses in a text, see Paragraph.LinkAddresses.
/// </summary>
internal static class Addresses {
    // The marks an address in a text can stand between, which are not part of it.
    private const string BEFORE = "([{<\"'«„“‘‚（「『【《";
    private const string AFTER = ".,;:!?)]}>\"'»”’“…。，、；：！？）」』】》";

    /// <summary>Where an address starts and ends in the text, and the URI it opens.</summary>
    internal sealed class Address {
        internal readonly int start;
        internal readonly int end;
        internal readonly string uri;

        internal Address(int start, int end, string uri) {
            this.start = start;
            this.end = end;
            this.uri = uri;
        }
    }

    // Returns the web and email addresses of the text, in order.
    internal static List<Address> In(string text) {
        List<Address> addresses = new List<Address>();
        int i = 0;
        while (i < text.Length) {
            if (Util.IsJavaWhitespace(text[i])) {
                i++;
                continue;
            }
            int end = i;
            while (end < text.Length && !Util.IsJavaWhitespace(text[end])) {
                end++;
            }
            Address address = AddressOf(text, i, end);
            if (address != null) {
                addresses.Add(address);
            }
            i = end;
        }
        return addresses;
    }

    // Returns the address of the word without the marks around it, or null. A
    // closing parenthesis that closes one in the word is part of it, as in the
    // addresses of Wikipedia.
    private static Address AddressOf(string text, int start, int end) {
        while (start < end && BEFORE.IndexOf(text[start]) != -1) {
            start++;
        }
        int open = 0;   // The parentheses that are opened less those that are closed
        for (int i = start; i < end; i++) {
            if (text[i] == '(') {
                open++;
            } else if (text[i] == ')') {
                open--;
            }
        }
        while (end > start && AFTER.IndexOf(text[end - 1]) != -1) {
            if (text[end - 1] == ')') {
                if (open >= 0) {
                    break;
                }
                open++;
            }
            end--;
        }
        string uri = UriOf(text.Substring(start, end - start));
        return (uri == null) ? null : new Address(start, end, uri);
    }

    // Returns the URI the word opens, or null for a word that is no web or
    // email address.
    private static string UriOf(string word) {
        if (StartsWith(word, "https://")) {
            return (HostEnd(word, 8) == -1) ? null : PercentEncoded(word);
        }
        if (StartsWith(word, "http://")) {
            return (HostEnd(word, 7) == -1) ? null : PercentEncoded(word);
        }
        if (StartsWith(word, "www.")) {
            return (HostEnd(word, 0) == -1) ? null : PercentEncoded("https://" + word);
        }
        return IsEmailAddress(word) ? "mailto:" + word : null;
    }

    // Returns true if the word starts with the prefix, which is in lower case,
    // in capitals or not.
    private static bool StartsWith(string word, string prefix) {
        if (word.Length < prefix.Length) {
            return false;
        }
        for (int i = 0; i < prefix.Length; i++) {
            char ch = word[i];
            if (ch >= 'A' && ch <= 'Z') {
                ch = (char) (ch + 'a' - 'A');
            }
            if (ch != prefix[i]) {
                return false;
            }
        }
        return true;
    }

    // Returns where the host that starts at the index ends: at the end of the
    // word or at a / ? # or :. It returns -1 when it is no host, which is two
    // labels or more of ASCII letters, digits and hyphens with a dot between
    // them.
    private static int HostEnd(string word, int start) {
        int label = 0;  // The length of the label the index is in
        int dots = 0;
        int i = start;
        for (; i < word.Length; i++) {
            char ch = word[i];
            if (ch == '/' || ch == '?' || ch == '#' || ch == ':') {
                break;
            }
            if (ch == '.') {
                if (label == 0) {
                    return -1;
                }
                dots++;
                label = 0;
            } else if (IsLetter(ch) || IsDigit(ch) || ch == '-') {
                label++;
            } else {
                return -1;
            }
        }
        return (label == 0 || dots == 0) ? -1 : i;
    }

    // Returns true for a name of ASCII letters, digits and . _ % + -, an @, and
    // a host whose last label is two letters or more.
    private static bool IsEmailAddress(string word) {
        int at = word.IndexOf('@');
        if (at < 1) {
            return false;
        }
        for (int i = 0; i < at; i++) {
            char ch = word[i];
            if (!IsLetter(ch) && !IsDigit(ch) && "._%+-".IndexOf(ch) == -1) {
                return false;
            }
        }
        if (HostEnd(word, at + 1) != word.Length) {
            return false;
        }
        int last = word.LastIndexOf('.') + 1;
        for (int i = last; i < word.Length; i++) {
            if (!IsLetter(word[i])) {
                return false;
            }
        }
        return word.Length - last >= 2;
    }

    private static bool IsLetter(char ch) {
        return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z');
    }

    private static bool IsDigit(char ch) {
        return ch >= '0' && ch <= '9';
    }

    // Returns the URI in ASCII, as a PDF has it: each byte in UTF-8 of another
    // character as %XX. Half of a surrogate pair is U+FFFD.
    private static string PercentEncoded(string uri) {
        StringBuilder buf = new StringBuilder();
        foreach (byte b in Encoding.UTF8.GetBytes(uri)) {
            if (b < 0x80) {
                buf.Append((char) b);
            } else {
                buf.Append('%').Append("0123456789ABCDEF"[b >> 4]).Append("0123456789ABCDEF"[b & 0x0F]);
            }
        }
        return buf.ToString();
    }
}
}   // End of namespace PDFjet.NET
