/**
 * Addresses.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

/// The web and email addresses in a text, see Paragraph.linkAddresses.
struct Addresses {
    /// Where an address starts and ends among the scalars of the text, and the
    /// URI it opens.
    struct Address {
        let start: Int
        let end: Int
        let uri: String
    }

    // The marks an address in a text can stand between, which are not part of it.
    private static let before = Set("([{<\"'«„“‘‚（「『【《".unicodeScalars)
    private static let after = Set(".,;:!?)]}>\"'»”’“…。，、；：！？）」』】》".unicodeScalars)

    // Returns the web and email addresses of the text, in order.
    static func of(_ text: [Unicode.Scalar]) -> [Address] {
        var addresses = [Address]()
        var i = 0
        while i < text.count {
            if String.isJavaWhitespace(text[i]) {
                i += 1
                continue
            }
            var end = i
            while end < text.count && !String.isJavaWhitespace(text[end]) {
                end += 1
            }
            if let address = address(text, i, end) {
                addresses.append(address)
            }
            i = end
        }
        return addresses
    }

    // Returns the address of the word without the marks around it, or nil. A
    // closing parenthesis that closes one in the word is part of it, as in the
    // addresses of Wikipedia.
    private static func address(_ text: [Unicode.Scalar], _ from: Int, _ to: Int) -> Address? {
        var start = from
        var end = to
        while start < end && before.contains(text[start]) {
            start += 1
        }
        var open = 0    // The parentheses that are opened less those that are closed
        for scalar in text[start..<end] {
            if scalar == "(" {
                open += 1
            } else if scalar == ")" {
                open -= 1
            }
        }
        while end > start && after.contains(text[end - 1]) {
            if text[end - 1] == ")" {
                if open >= 0 {
                    break
                }
                open += 1
            }
            end -= 1
        }
        var word = [UInt8]()
        for scalar in text[start..<end] {
            word.append(contentsOf: UTF8.encode(scalar)!)
        }
        guard let uri = uri(word) else {
            return nil
        }
        return Address(start: start, end: end, uri: uri)
    }

    // Returns the URI the word opens, or nil for a word that is no web or
    // email address.
    private static func uri(_ word: [UInt8]) -> String? {
        if startsWith(word, "https://") {
            return hostEnd(word, 8) == nil ? nil : percentEncoded(word)
        }
        if startsWith(word, "http://") {
            return hostEnd(word, 7) == nil ? nil : percentEncoded(word)
        }
        if startsWith(word, "www.") {
            return hostEnd(word, 0) == nil ? nil : "https://" + percentEncoded(word)
        }
        return isEmailAddress(word) ? "mailto:" + percentEncoded(word) : nil
    }

    // Returns true if the word starts with the prefix, which is in lower case,
    // in capitals or not.
    private static func startsWith(_ word: [UInt8], _ prefix: String) -> Bool {
        if word.count < prefix.utf8.count {
            return false
        }
        for (ch, want) in zip(word, prefix.utf8) {
            let lower = (ch >= 0x41 && ch <= 0x5A) ? ch + 0x20 : ch
            if lower != want {
                return false
            }
        }
        return true
    }

    // Returns where the host that starts at the index ends: at the end of the
    // word or at a / ? # or :. It returns nil when it is no host, which is two
    // labels or more of ASCII letters, digits and hyphens with a dot between
    // them.
    private static func hostEnd(_ word: [UInt8], _ start: Int) -> Int? {
        var label = 0   // The length of the label the index is in
        var dots = 0
        var i = start
        while i < word.count {
            let ch = word[i]
            if ch == UInt8(ascii: "/") || ch == UInt8(ascii: "?") || ch == UInt8(ascii: "#")
                    || ch == UInt8(ascii: ":") {
                break
            }
            if ch == UInt8(ascii: ".") {
                if label == 0 {
                    return nil
                }
                dots += 1
                label = 0
            } else if isLetter(ch) || isDigit(ch) || ch == UInt8(ascii: "-") {
                label += 1
            } else {
                return nil
            }
            i += 1
        }
        return (label == 0 || dots == 0) ? nil : i
    }

    // Returns true for a name of ASCII letters, digits and . _ % + -, an @, and
    // a host whose last label is two letters or more.
    private static func isEmailAddress(_ word: [UInt8]) -> Bool {
        guard let at = word.firstIndex(of: UInt8(ascii: "@")), at > 0 else {
            return false
        }
        for ch in word[..<at] where !isLetter(ch) && !isDigit(ch) && !"._%+-".utf8.contains(ch) {
            return false
        }
        guard hostEnd(word, at + 1) == word.count,
                let dot = word.lastIndex(of: UInt8(ascii: ".")) else {
            return false
        }
        let last = word[(dot + 1)...]
        return last.count >= 2 && last.allSatisfy(isLetter)
    }

    private static func isLetter(_ ch: UInt8) -> Bool {
        return (ch >= 0x61 && ch <= 0x7A) || (ch >= 0x41 && ch <= 0x5A)
    }

    private static func isDigit(_ ch: UInt8) -> Bool {
        return ch >= 0x30 && ch <= 0x39
    }

    // Returns the URI in ASCII, as a PDF has it: each byte in UTF-8 of another
    // character as %XX.
    private static func percentEncoded(_ uri: [UInt8]) -> String {
        let digits = Array("0123456789ABCDEF".utf8)
        var buf = [UInt8]()
        for byte in uri {
            if byte < 0x80 {
                buf.append(byte)
            } else {
                buf.append(UInt8(ascii: "%"))
                buf.append(digits[Int(byte >> 4)])
                buf.append(digits[Int(byte & 0x0F)])
            }
        }
        return String(decoding: buf, as: UTF8.self)
    }
}
