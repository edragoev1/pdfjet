/*
 * Addresses.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.List;

/**
 * The web and email addresses in a text, see Paragraph.linkAddresses.
 */
final class Addresses {
    // The marks an address in a text can stand between, which are not part of it.
    private static final String BEFORE = "([{<\"'«„“‘‚（「『【《";
    private static final String AFTER = ".,;:!?)]}>\"'»”’“…。，、；：！？）」』】》";

    /** Where an address starts and ends in the text, and the URI it opens. */
    static final class Address {
        final int start;
        final int end;
        final String uri;

        Address(int start, int end, String uri) {
            this.start = start;
            this.end = end;
            this.uri = uri;
        }
    }

    private Addresses() {
    }

    // Returns the web and email addresses of the text, in order.
    static List<Address> in(String text) {
        List<Address> addresses = new ArrayList<Address>();
        int i = 0;
        while (i < text.length()) {
            if (Character.isWhitespace(text.charAt(i))) {
                i++;
                continue;
            }
            int end = i;
            while (end < text.length() && !Character.isWhitespace(text.charAt(end))) {
                end++;
            }
            Address address = addressOf(text, i, end);
            if (address != null) {
                addresses.add(address);
            }
            i = end;
        }
        return addresses;
    }

    // Returns the address of the word without the marks around it, or null. A
    // closing parenthesis that closes one in the word is part of it, as in the
    // addresses of Wikipedia.
    private static Address addressOf(String text, int start, int end) {
        while (start < end && BEFORE.indexOf(text.charAt(start)) != -1) {
            start++;
        }
        int open = 0;   // The parentheses that are opened less those that are closed
        for (int i = start; i < end; i++) {
            if (text.charAt(i) == '(') {
                open++;
            } else if (text.charAt(i) == ')') {
                open--;
            }
        }
        while (end > start && AFTER.indexOf(text.charAt(end - 1)) != -1) {
            if (text.charAt(end - 1) == ')') {
                if (open >= 0) {
                    break;
                }
                open++;
            }
            end--;
        }
        String uri = uriOf(text.substring(start, end));
        return (uri == null) ? null : new Address(start, end, uri);
    }

    // Returns the URI the word opens, or null for a word that is no web or
    // email address.
    private static String uriOf(String word) {
        if (startsWith(word, "https://")) {
            return (hostEnd(word, 8) == -1) ? null : percentEncoded(word);
        }
        if (startsWith(word, "http://")) {
            return (hostEnd(word, 7) == -1) ? null : percentEncoded(word);
        }
        if (startsWith(word, "www.")) {
            return (hostEnd(word, 0) == -1) ? null : percentEncoded("https://" + word);
        }
        return isEmailAddress(word) ? "mailto:" + word : null;
    }

    // Returns true if the word starts with the prefix, which is in lower case,
    // in capitals or not.
    private static boolean startsWith(String word, String prefix) {
        if (word.length() < prefix.length()) {
            return false;
        }
        for (int i = 0; i < prefix.length(); i++) {
            char ch = word.charAt(i);
            if (ch >= 'A' && ch <= 'Z') {
                ch += 'a' - 'A';
            }
            if (ch != prefix.charAt(i)) {
                return false;
            }
        }
        return true;
    }

    // Returns where the host that starts at the index ends: at the end of the
    // word or at a / ? # or :. It returns -1 when it is no host, which is two
    // labels or more of ASCII letters, digits and hyphens with a dot between
    // them.
    private static int hostEnd(String word, int start) {
        int label = 0;  // The length of the label the index is in
        int dots = 0;
        int i = start;
        for (; i < word.length(); i++) {
            char ch = word.charAt(i);
            if (ch == '/' || ch == '?' || ch == '#' || ch == ':') {
                break;
            }
            if (ch == '.') {
                if (label == 0) {
                    return -1;
                }
                dots++;
                label = 0;
            } else if (isLetter(ch) || isDigit(ch) || ch == '-') {
                label++;
            } else {
                return -1;
            }
        }
        return (label == 0 || dots == 0) ? -1 : i;
    }

    // Returns true for a name of ASCII letters, digits and . _ % + -, an @, and
    // a host whose last label is two letters or more.
    private static boolean isEmailAddress(String word) {
        int at = word.indexOf('@');
        if (at < 1) {
            return false;
        }
        for (int i = 0; i < at; i++) {
            char ch = word.charAt(i);
            if (!isLetter(ch) && !isDigit(ch) && "._%+-".indexOf(ch) == -1) {
                return false;
            }
        }
        if (hostEnd(word, at + 1) != word.length()) {
            return false;
        }
        int last = word.lastIndexOf('.') + 1;
        for (int i = last; i < word.length(); i++) {
            if (!isLetter(word.charAt(i))) {
                return false;
            }
        }
        return word.length() - last >= 2;
    }

    private static boolean isLetter(char ch) {
        return (ch >= 'a' && ch <= 'z') || (ch >= 'A' && ch <= 'Z');
    }

    private static boolean isDigit(char ch) {
        return ch >= '0' && ch <= '9';
    }

    // Returns the URI in ASCII, as a PDF has it: each byte in UTF-8 of another
    // character as %XX. Half of a surrogate pair is U+FFFD.
    private static String percentEncoded(String uri) {
        StringBuilder buf = new StringBuilder();
        for (int i = 0; i < uri.length(); ) {
            int cp = uri.codePointAt(i);
            i += Character.charCount(cp);
            if (cp < 0x80) {
                buf.append((char) cp);
                continue;
            }
            if (cp >= 0xD800 && cp <= 0xDFFF) {
                cp = 0xFFFD;
            }
            for (byte b : new String(Character.toChars(cp)).getBytes(StandardCharsets.UTF_8)) {
                buf.append('%');
                buf.append(Character.toUpperCase(Character.forDigit((b >> 4) & 0x0F, 16)));
                buf.append(Character.toUpperCase(Character.forDigit(b & 0x0F, 16)));
            }
        }
        return buf.toString();
    }
}
