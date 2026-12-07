/**
 * PNGImageTests.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation
import Testing
@testable import PDFjet

/// PNG decoding against the PngSuite images. The samples are compared as the
/// CRC-32 of the decompressed data. MuPDF and Pillow decode the 8-bit, filtered
/// and palette images, and the alpha of BASN6A08, BASN4A08 and TP1N3P08, to the
/// same samples, and Pillow the colors of BASN6A08 and the gray of BASN4A08; the
/// 1, 2, 4 and 16 bit grayscale and 16 bit RGB samples keep their bit depth here.
@Suite struct PNGImageTests {
    // name, width, height, color type, bit depth, sample bytes, sample CRC, alpha bytes, alpha CRC
    private static let suite: [(String, Int, Int, Int, Int, Int, String, Int, String)] = [
        ("BASN0G01", 32, 32, 0, 1, 128, "b71a0667", 0, ""),
        ("BASN0G02", 32, 32, 0, 2, 256, "c429db1d", 0, ""),
        ("BASN0G04", 32, 32, 0, 4, 512, "8089a6e9", 0, ""),
        ("BASN0G08", 32, 32, 0, 8, 1024, "784b4a4e", 0, ""),
        ("BASN0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""),
        ("BASN2C08", 32, 32, 2, 8, 3072, "7855b9bf", 0, ""),
        ("BASN2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""),
        ("BASN4A16", 32, 32, 4, 16, 2048, "992bd988", 1024, "8ce873a2"),
        ("BASN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"),
        ("BGAN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"),
        ("BGGN4A16", 32, 32, 4, 16, 2048, "992bd988", 1024, "8ce873a2"),
        ("BGYN6A16", 32, 32, 6, 16, 6144, "cd7d40ad", 1024, "8ce873a2"),
        ("BASN3P01", 32, 32, 3, 1, 3072, "31ec284b", 0, ""),
        ("BASN3P02", 32, 32, 3, 2, 3072, "279a463a", 0, ""),
        ("BASN3P04", 32, 32, 3, 4, 3072, "3a9e038e", 0, ""),
        ("BASN3P08", 32, 32, 3, 8, 3072, "ff6e2940", 0, ""),
        ("BASN6A08", 32, 32, 6, 8, 3072, "a9b0c6b5", 1024, "fa6029ad"),
        ("TP1N3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"),
        ("F00N2C08", 32, 32, 2, 8, 3072, "3f1d66ad", 0, ""),
        ("F01N2C08", 32, 32, 2, 8, 3072, "11c1b27e", 0, ""),
        ("F02N2C08", 32, 32, 2, 8, 3072, "7f1ca785", 0, ""),
        ("F03N2C08", 32, 32, 2, 8, 3072, "31645d89", 0, ""),
        ("F04N2C08", 32, 32, 2, 8, 3072, "77056a6f", 0, ""),
        ("F00N0G08", 32, 32, 0, 8, 1024, "1f18265f", 0, ""),
        ("F04N0G08", 32, 32, 0, 8, 1024, "b8006228", 0, ""),
        ("S01N3P01", 1, 1, 3, 1, 3, "d243369f", 0, ""),
        ("S05N3P02", 5, 5, 3, 2, 75, "1242b6fb", 0, ""),
        ("BGAN6A08", 32, 32, 6, 8, 3072, "a9b0c6b5", 1024, "fa6029ad"),
        ("F01N0G08", 32, 32, 0, 8, 1024, "1868217f", 0, ""),
        ("F02N0G08", 32, 32, 0, 8, 1024, "79b9c9de", 0, ""),
        ("F03N0G08", 32, 32, 0, 8, 1024, "a373c644", 0, ""),
        ("OI1N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""),
        ("OI1N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""),
        ("OI2N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""),
        ("OI2N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""),
        ("OI4N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""),
        ("OI4N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""),
        ("OI9N0G16", 32, 32, 0, 16, 2048, "9362f0f0", 0, ""),
        ("OI9N2C16", 32, 32, 2, 16, 6144, "c278125a", 0, ""),
        ("S02N3P01", 2, 2, 3, 1, 12, "9e931d85", 0, ""),
        ("S03N3P01", 3, 3, 3, 1, 27, "6916380e", 0, ""),
        ("S04N3P01", 4, 4, 3, 1, 48, "c2e0d49b", 0, ""),
        ("S06N3P02", 6, 6, 3, 2, 108, "d7589540", 0, ""),
        ("S07N3P02", 7, 7, 3, 2, 147, "d2ccf489", 0, ""),
        ("S08N3P02", 8, 8, 3, 2, 192, "2ba1b03e", 0, ""),
        ("S09N3P02", 9, 9, 3, 2, 243, "9762d2ed", 0, ""),
        ("S32N3P04", 32, 32, 3, 4, 3072, "ad01f44d", 0, ""),
        ("S33N3P04", 33, 33, 3, 4, 3267, "d2f4ae68", 0, ""),
        ("S34N3P04", 34, 34, 3, 4, 3468, "bbeda3f7", 0, ""),
        ("S35N3P04", 35, 35, 3, 4, 3675, "99293acf", 0, ""),
        ("S36N3P04", 36, 36, 3, 4, 3888, "f51a96e0", 0, ""),
        ("S37N3P04", 37, 37, 3, 4, 4107, "920758a4", 0, ""),
        ("S38N3P04", 38, 38, 3, 4, 4332, "eb3bf324", 0, ""),
        ("S39N3P04", 39, 39, 3, 4, 4563, "c06d7da1", 0, ""),
        ("S40N3P04", 40, 40, 3, 4, 4800, "0d4658a0", 0, ""),
        ("TBBN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"),
        ("TBGN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"),
        ("TBWN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"),
        ("TBYN3P08", 32, 32, 3, 8, 3072, "8b0a6c2c", 1024, "f83b2838"),
        ("Z00N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""),
        ("Z03N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""),
        ("Z06N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""),
        ("Z09N2C08", 32, 32, 2, 8, 3072, "f8f7d651", 0, ""),
    ]

    private func decode(_ name: String) throws -> PNGImage {
        return try PNGImage(TestSupport.open("tests/data/PngSuite/\(name).PNG"))
    }

    @Test func decodesThePngSuiteImages() throws {
        for row in PNGImageTests.suite {
            let name = row.0
            let png = try decode(name)
            #expect(png.getWidth() == row.1, "\(name)")
            #expect(png.getHeight() == row.2, "\(name)")
            #expect(png.getColorType() == row.3, "\(name)")
            #expect(png.getBitDepth() == row.4, "\(name)")
            let samples = try TestSupport.inflate(png.getData())
            #expect(samples.count == row.5, "\(name)")
            #expect(TestSupport.crc32(samples) == row.6, "\(name)")
            if row.7 == 0 {
                #expect(png.getAlpha() == nil, "\(name)")
            } else {
                let alpha = try TestSupport.inflate(try #require(png.getAlpha()))
                #expect(alpha.count == row.7, "\(name)")
                #expect(TestSupport.crc32(alpha) == row.8, "\(name)")
            }
        }
    }

    @Test func theTransparentColorOfAGrayscaleOrTruecolorPngIsItsColorKeyMask() throws {
        // The samples are as they were, with no soft mask: TBRN2C08 has the
        // samples of TP1N3P08.
        let png = try decode("TBRN2C08")
        #expect(TestSupport.crc32(try TestSupport.inflate(png.getData())) == "8b0a6c2c")
        #expect(png.getAlpha() == nil)
        #expect(png.getColorKeyMask() == [127, 127, 127, 127, 127, 127])
        // In the bits of the samples: 4 and 16 bits of gray, 16 bits of RGB.
        #expect(try decode("TBBN1G04").getColorKeyMask() == [7, 7])
        #expect(try decode("TBWN1G16").getColorKeyMask() == [32639, 32639])
        #expect(try decode("TBBN2C16").getColorKeyMask() == [32639, 32639, 32639, 32639, 32639, 32639])
        #expect(try decode("BASN2C08").getColorKeyMask() == nil)
    }

    // A PNG of one pixel, a sample of the bit depth, of the color type, with
    // the tRNS chunk.
    private func pngWithTrns(_ bitDepth: UInt8, _ colorType: UInt8, _ trns: [UInt8]) -> [UInt8] {
        let samples = (colorType == 2) ? 3 * Int(bitDepth) / 8 : 1
        var bytes: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        var ihdr = [UInt8]()
        PNGImageTests.bigEndian32(1, &ihdr)
        PNGImageTests.bigEndian32(1, &ihdr)
        ihdr.append(contentsOf: [bitDepth, colorType, 0, 0, 0])
        chunk(&bytes, "IHDR", ihdr)
        chunk(&bytes, "tRNS", trns)
        chunk(&bytes, "IDAT", TestSupport.deflate([UInt8](repeating: 0, count: 1 + samples)))
        chunk(&bytes, "IEND", [])
        return bytes
    }

    @Test func theBitsOfTheImageAreReadOfATrnsSampleAndAChunkOfAnotherLengthIsIgnored() throws {
        #expect(try PNGImage(InputStream(data: Data(pngWithTrns(8, 0, [0, 200])))).getColorKeyMask() == [200, 200])
        // The bits of the image, as libpng reads them: 255 in 1 bit is white.
        #expect(try PNGImage(InputStream(data: Data(pngWithTrns(1, 0, [0, 255])))).getColorKeyMask() == [1, 1])
        #expect(try PNGImage(InputStream(data: Data(pngWithTrns(4, 0, [0, 16])))).getColorKeyMask() == [0, 0])
        // Chunks of another length than the samples of a pixel.
        for png in [pngWithTrns(8, 0, [0, 1, 0, 2, 0, 3]),
                pngWithTrns(8, 2, [0, 1, 0, 2])] {
            #expect(try PNGImage(InputStream(data: Data(png))).getColorKeyMask() == nil)
        }
    }

    @Test(.enabled(if: TestSupport.exists("tests/data/PngSuite/TBRN2C08.PNG"), "the PngSuite is not here"))
    func theImageOfAPngWithATransparentColorHasItsMask() throws {
        let memory = MemoryPDF()
        _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/TBRN2C08.PNG"))
        _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/TBWN1G16.PNG"))
        _ = Page(memory.pdf, Letter.PORTRAIT)
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.contains("/Mask [127 127 127 127 127 127]\n"))
        #expect(raw.contains("/Mask [32639 32639]\n"))
        #expect(!raw.contains("/SMask"))
        // And an image added to the objects of a PDF that was read.
        var objects = [PDFobj]()
        _ = try Image(&objects, TestSupport.open("tests/data/PngSuite/TBRN2C08.PNG"))
        let dict = objects[objects.count - 1].dict.joined(separator: " ")
        #expect(dict.contains("/Mask [ 127 127 127 127 127 127 ]"), "\(dict)")
    }

    @Test func rejectsDataThatIsNotAPng() {
        #expect(throws: (any Error).self) { _ = try PNGImage(InputStream(data: Data("not a png file".utf8))) }
    }

    @Test func anImageFromAPngHasItsSize() throws {
        let image = try Image(TestSupport.newPDF(), TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"))
        #expect(image.getWidth() == 32)
        #expect(image.getHeight() == 32)
    }

    private static func bigEndian32(_ value: UInt32, _ bytes: inout [UInt8]) {
        bytes.append(contentsOf: [
            UInt8(value >> 24), UInt8((value >> 16) & 0xFF), UInt8((value >> 8) & 0xFF), UInt8(value & 0xFF)])
    }

    // A PNG file with the IHDR of the size, bit depth and color type, a PLTE
    // chunk when there is a palette, and one IDAT chunk.
    /// A PNG file, with the compression and the filter method of its IHDR
    /// chunk, which are 0 in every PNG file that is defined.
    private func png(
            _ width: Int32, _ height: Int32, _ bitDepth: UInt8, _ colorType: UInt8,
            _ palette: [UInt8]?, _ idat: [UInt8]?,
            compression: UInt8 = 0, filter: UInt8 = 0) -> [UInt8] {
        var bytes: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        var ihdr = [UInt8]()
        PNGImageTests.bigEndian32(UInt32(bitPattern: width), &ihdr)
        PNGImageTests.bigEndian32(UInt32(bitPattern: height), &ihdr)
        ihdr.append(contentsOf: [bitDepth, colorType, compression, filter, 0])
        chunk(&bytes, "IHDR", ihdr)
        if let palette = palette {
            chunk(&bytes, "PLTE", palette)
        }
        if let idat = idat {
            chunk(&bytes, "IDAT", idat)
        }
        chunk(&bytes, "IEND", [])
        return bytes
    }

    private func chunk(_ bytes: inout [UInt8], _ type: String, _ data: [UInt8]) {
        let name = Array(type.utf8)
        PNGImageTests.bigEndian32(UInt32(data.count), &bytes)
        bytes.append(contentsOf: name)
        bytes.append(contentsOf: data)
        PNGImageTests.bigEndian32(UInt32(TestSupport.crc32(name + data), radix: 16)!, &bytes)
    }

    private func decodeError(_ png: [UInt8], sourceLocation: SourceLocation = #_sourceLocation) -> String {
        let error = #expect(throws: (any Error).self, sourceLocation: sourceLocation) {
            _ = try PNGImage(InputStream(data: Data(png)))
        }
        return TestSupport.message(error)
    }

    /// An input stream that returns at most 3 bytes per read. It reads from a
    /// stream of its own: on macOS, InputStream is an abstract class, and a
    /// subclass of it that leaves read or open to it throws.
    private final class SlowStream: InputStream {
        private let bytes: InputStream

        init(_ data: Data) {
            bytes = InputStream(data: data)
            super.init(data: Data())
        }

        override var hasBytesAvailable: Bool { bytes.hasBytesAvailable }
        override var streamStatus: Stream.Status { bytes.streamStatus }
        override var streamError: Error? { bytes.streamError }
        override func open() { bytes.open() }
        override func close() { bytes.close() }

        override func read(_ buffer: UnsafeMutablePointer<UInt8>, maxLength len: Int) -> Int {
            return bytes.read(buffer, maxLength: min(len, 3))
        }
    }

    @Test func decodesTheRowsOfTheImageAndIgnoresDataAfterThem() throws {
        let rgb: [UInt8] = [1, 2, 3, 4, 5, 6]
        let rows: [UInt8] = [0, 1, 2, 3, 4, 5, 6]
        let longer: [UInt8] = [0, 1, 2, 3, 4, 5, 6, 9, 9, 9]
        for data in [rows, longer] {
            let image = try PNGImage(InputStream(data: Data(png(2, 1, 8, 2, nil, TestSupport.deflate(data)))))
            #expect(try TestSupport.inflate(image.getData()) == rgb)
        }
    }

    @Test func rejectsImageDataShorterThanTheImage() {
        let rows: [UInt8] = [0, 1, 2, 3]
        #expect(decodeError(png(2, 1, 8, 2, nil, TestSupport.deflate(rows)))
                == "The PNG image data is shorter than the image.")
    }

    @Test func rejectsAnImageLargerThanTheLimitBeforeDecodingIt() {
        // 20000 x 20000 RGB samples are 1.2 GB.
        #expect(decodeError(png(20000, 20000, 8, 2, nil, TestSupport.deflate([0])))
                == "The PNG image is larger than 268435456 bytes.")
        // 10000 x 10000 palette indexes of 1 bit are 12.5 MB, but 400 MB of RGB and alpha.
        #expect(decodeError(png(10000, 10000, 1, 3, [UInt8](repeating: 0, count: 6), TestSupport.deflate([0])))
                == "The PNG image is larger than 268435456 bytes.")
        // The largest size, where the sizes multiplied overflow a 64-bit integer.
        #expect(decodeError(png(2147483647, 2147483647, 16, 6, nil, TestSupport.deflate([0])))
                == "The PNG image is larger than 268435456 bytes.")
        #expect(decodeError(png(2147483647, 2147483647, 1, 3, [UInt8](repeating: 0, count: 6),
                TestSupport.deflate([0])))
                == "The PNG image is larger than 268435456 bytes.")
        #expect(decodeError(png(2147483647, 1, 16, 6, nil, TestSupport.deflate([0])))
                == "The PNG image is larger than 268435456 bytes.")
    }

    @Test func rejectsAnInvalidSizeBitDepthColorTypeOrPalette() {
        let idat = TestSupport.deflate([0, 0, 0, 0])
        #expect(decodeError(png(0, 1, 8, 2, nil, idat)) == "Invalid PNG image size.")
        #expect(decodeError(png(-1, 1, 8, 2, nil, idat)) == "Invalid PNG image size.")
        #expect(decodeError(png(1, 1, 4, 2, nil, idat)) == "Invalid PNG bit depth 4 for color type 2.")
        #expect(decodeError(png(1, 1, 8, 5, nil, idat)) == "Invalid PNG color type 5.")
        #expect(decodeError(png(1, 1, 8, 200, nil, idat)) == "Invalid PNG color type 200.")
        #expect(decodeError(png(1, 1, 200, 2, nil, idat)) == "Invalid PNG bit depth 200 for color type 2.")
        #expect(decodeError(png(1, 1, 8, 3, nil, idat)) == "The PNG palette image has no PLTE chunk.")
        #expect(decodeError(png(1, 1, 8, 2, nil, nil)) == "The PNG image has no image data.")
    }

    @Test func aPaletteIndexPastThePaletteIsBlack() throws {
        // A palette of 2 colors, and the indexes 1, 2 and 255.
        let palette: [UInt8] = [10, 20, 30, 40, 50, 60]
        let image = try PNGImage(InputStream(data: Data(
                png(3, 1, 8, 3, palette, TestSupport.deflate([0, 1, 2, 255])))))
        #expect(try TestSupport.inflate(image.getData()) == [40, 50, 60, 0, 0, 0, 0, 0, 0])
    }

    @Test func rejectsAPaletteOfNoColorsOrMoreThan256() {
        let idat = TestSupport.deflate([0, 0])
        #expect(decodeError(png(1, 1, 8, 3, [], idat)) == "Incorrect palette length.")
        #expect(decodeError(png(1, 1, 8, 3, [UInt8](repeating: 0, count: 3*257), idat)) == "Incorrect palette length.")
        #expect(decodeError(png(1, 1, 8, 3, [0, 0, 0, 0], idat)) == "Incorrect palette length.")
    }

    @Test func rejectsAnUnknownCompressionOrFilterMethod() throws {
        // Only the deflate compression method and the adaptive filter method
        // are defined. libpng refuses a file of another one, and so does
        // Pillow for the filter method, where the rows of this one would be
        // read as if it were 0.
        let idat = TestSupport.deflate([0, 0])
        #expect(decodeError(png(1, 1, 8, 0, nil, idat, compression: 1))
                == "Unknown PNG compression method.")
        #expect(decodeError(png(1, 1, 8, 0, nil, idat, filter: 1))
                == "Unknown PNG filter method.")
        _ = try PNGImage(InputStream(data: Data(png(1, 1, 8, 0, nil, idat))))
    }

    /// A 1 x 1 gray PNG of the interlace method, with a chunk of the type and
    /// data after its IHDR chunk when the type is not nil.
    private func pngWithChunk(_ interlace: UInt8, _ type: String?, _ data: [UInt8]) -> [UInt8] {
        var bytes: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        chunk(&bytes, "IHDR", [0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, interlace])
        if let type = type {
            chunk(&bytes, type, data)
        }
        chunk(&bytes, "IDAT", TestSupport.deflate([0, 0]))
        chunk(&bytes, "IEND", [])
        return bytes
    }

    private func sizeError(_ png: [UInt8], sourceLocation: SourceLocation = #_sourceLocation) -> String {
        let error = #expect(throws: (any Error).self, sourceLocation: sourceLocation) {
            _ = try ImageSize.read(InputStream(data: Data(png)))
        }
        return TestSupport.message(error)
    }

    @Test func rejectsAnUnknownInterlaceMethodOrCriticalChunk() throws {
        // Only the interlace methods 0 and 1 are defined, and a critical chunk
        // that is not known cannot be passed over (ISO/IEC 15948, 11.2.2 and
        // 5.4). The rows of the image were read as if the method were 0, and
        // the chunk was passed over.
        for interlace: UInt8 in [2, 255] {
            #expect(decodeError(pngWithChunk(interlace, nil, [])) == "Unknown PNG interlace method.")
            #expect(sizeError(pngWithChunk(interlace, nil, [])) == "Unknown PNG interlace method.")
        }
        let critical = pngWithChunk(0, "CgBI", [0, 0, 0, 0])
        #expect(decodeError(critical) == "Unknown critical PNG chunk CgBI.")
        #expect(sizeError(critical) == "Unknown critical PNG chunk CgBI.")
        // An unknown ancillary chunk, of a lowercase first letter, is passed over.
        let ancillary = pngWithChunk(0, "cgBI", [0, 0, 0, 0])
        _ = try PNGImage(InputStream(data: Data(ancillary)))
        _ = try ImageSize.read(InputStream(data: Data(ancillary)))
    }

    @Test func rejectsAChunkLengthThatTheFileDoesNotHave() {
        let valid = png(1, 1, 8, 2, nil, TestSupport.deflate([0, 0, 0, 0]))
        // The IDAT chunk starts after the signature and the 25 bytes of the IHDR chunk.
        var lying = Array(valid.prefix(33 + 18))
        lying[33] = 0x7F
        lying[34] = 0xFF
        lying[35] = 0xFF
        lying[36] = 0xF0
        #expect(decodeError(lying) == "Unexpected end of the PNG stream.")
    }

    @Test func readsAStreamThatReturnsFewBytesAtATime() throws {
        let data = try Data(contentsOf: URL(fileURLWithPath: TestSupport.path("tests/data/PngSuite/BASN2C08.PNG")))
        let image = try PNGImage(SlowStream(data))
        #expect(TestSupport.crc32(try TestSupport.inflate(image.getData())) == "7855b9bf")
    }

    @Test func aTruecolorImageWithASuggestedPaletteIsDecodedAsTruecolor() throws {
        let image = try decode("PS1N2C16")
        #expect(image.getColorType() == 2)
        #expect(try TestSupport.inflate(image.getData()).count == 6144)
    }

    @Test func decodesGrayscaleWithAlpha() throws {
        let png = try decode("BASN4A08")
        #expect(png.getWidth() == 32)
        #expect(png.getHeight() == 32)
        #expect(png.getColorType() == 4)
        #expect(png.getBitDepth() == 8)
        let gray = try TestSupport.inflate(png.getData())
        #expect(gray.count == 1024)
        #expect(TestSupport.crc32(gray) == "bfc7e22b")
        let alpha = try TestSupport.inflate(try #require(png.getAlpha()))
        #expect(alpha.count == 1024)
        #expect(TestSupport.crc32(alpha) == "fa6029ad")
    }

    @Test func anImageFromAGrayscalePngWithAlphaIsGrayWithASoftMask() throws {
        let memory = MemoryPDF()
        let image = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/BASN4A08.PNG"))
        _ = image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.contains("DeviceGray"), "gray color space")
        #expect(raw.contains("/SMask"), "soft mask")
        #expect(!raw.contains("DeviceRGB"), "no RGB color space")
    }

    @Test func anImageFromA16BitPngWithAlphaKeeps16BitsWithASoftMask() throws {
        for name in ["BASN4A16", "BASN6A16"] {
            let memory = MemoryPDF()
            let image = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/\(name).PNG"))
            _ = image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
            try memory.pdf.complete()
            let raw = TestSupport.latin1(memory.bytes)
            #expect(raw.contains("/BitsPerComponent 16"), "\(name)")
            #expect(raw.contains("/SMask"), "\(name)")
        }
    }

    @Test func rejectsInterlacedImagesWithAClearError() {
        let error = #expect(throws: (any Error).self) { _ = try decode("BASI0G08") }
        #expect(TestSupport.message(error) ==
                "Interlaced PNG images are not supported.\nConvert the image using OptiPNG:\noptipng -i0 -o7 myimage.png")
    }
    // A truecolor PNG with a pHYs chunk of the given pixels per unit and unit:
    // 1 is the metre and 0 is a ratio of the axes with no size.
    private func pngWithPhys(
            _ width: Int32, _ height: Int32, _ x: UInt32, _ y: UInt32, _ unit: UInt8) -> [UInt8] {
        var bytes: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
        var ihdr = [UInt8]()
        PNGImageTests.bigEndian32(UInt32(bitPattern: width), &ihdr)
        PNGImageTests.bigEndian32(UInt32(bitPattern: height), &ihdr)
        ihdr.append(contentsOf: [8, 2, 0, 0, 0])
        chunk(&bytes, "IHDR", ihdr)
        var phys = [UInt8]()
        PNGImageTests.bigEndian32(x, &phys)
        PNGImageTests.bigEndian32(y, &phys)
        phys.append(unit)
        chunk(&bytes, "pHYs", phys)
        chunk(&bytes, "IDAT", TestSupport.deflate(
                [UInt8](repeating: 0, count: Int(height)*(1 + 3*Int(width)))))
        chunk(&bytes, "IEND", [])
        return bytes
    }

    @Test func thePhysicalSizeChunkGivesTheSizeTheImageIsDrawnAt() throws {
        // A pHYs chunk whose unit is the metre says how large the image is
        // meant to be, so it is drawn that size rather than one point for each
        // of its pixels. 11811 pixels per metre is 300 dots per inch, and 1520
        // by 400 of them are 364.8 by 96 points.
        let png = try PNGImage(TestSupport.open("resources/images/rgba-8bit-chunks.png"))
        #expect(png.getWidth() == 1520)
        #expect(png.getHeight() == 400)
        #expect(abs(png.getPhysicalWidth() - 364.8) < 0.01)
        #expect(abs(png.getPhysicalHeight() - 96.0) < 0.01)

        let image = try Image(TestSupport.newPDF(), TestSupport.open("resources/images/rgba-8bit-chunks.png"))
        #expect(abs(image.getWidth() - 364.8) < 0.01, "the image is not drawn at the size it asks for")
        #expect(abs(image.getHeight() - 96.0) < 0.01, "the image is not drawn at the size it asks for")
    }

    @Test func thePhysicalSizeLeavesThePixelsOfTheImageObjectAlone() throws {
        // The size the image is drawn at is not the size of its samples: the
        // image object of the PDF holds the pixels, whatever the chunk says.
        let memory = MemoryPDF()
        let image = try Image(memory.pdf, TestSupport.open("resources/images/rgba-8bit-chunks.png"))
        image.setLocation(0.0, 0.0)
        image.drawOn(Page(memory.pdf, Letter.PORTRAIT))
        try memory.pdf.complete()
        let raw = TestSupport.latin1(memory.bytes)
        #expect(raw.contains("/Width 1520\n"), "the image object lost the pixels of the image")
        #expect(raw.contains("/Height 400\n"), "the image object lost the pixels of the image")
    }

    @Test func anImageWithNoPhysicalSizeIsDrawnAtOnePointForEachPixel() throws {
        // Most PNG files carry no pHYs chunk, and are drawn as they were.
        let png = try PNGImage(TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"))
        #expect(png.getPhysicalWidth() == 0.0)
        #expect(png.getPhysicalHeight() == 0.0)
        let image = try Image(TestSupport.newPDF(), TestSupport.open("tests/data/PngSuite/BASN2C08.PNG"))
        #expect(abs(image.getWidth() - 32.0) < 0.01)
        #expect(abs(image.getHeight() - 32.0) < 0.01)
    }

    @Test func aPhysicalSizeChunkThatGivesNoSizeIsPassedOver() throws {
        // Unit 0 is the ratio of the two axes and says nothing about how large
        // the image is, and a count of zero pixels gives no size either.
        for (what, x, y, unit) in [("a ratio is not a size", UInt32(1), UInt32(4), UInt8(0)),
                                   ("no pixels per metre across", 0, 4724, 1),
                                   ("no pixels per metre down", 4724, 0, 1)] {
            let png = try PNGImage(InputStream(data: Data(pngWithPhys(8, 8, x, y, unit))))
            #expect(png.getPhysicalWidth() == 0.0, "\(what)")
            #expect(png.getPhysicalHeight() == 0.0, "\(what)")
        }
    }

    @Test func anImageOfPixelsThatAreNotSquareIsDrawnWithEachAxisOfItsOwnSize() throws {
        // The chunk gives the pixels per metre of each axis on its own, so an
        // image of 4724 across and 2362 down is twice as tall as it is wide
        // for the same count of pixels.
        let png = try PNGImage(InputStream(data: Data(pngWithPhys(20, 20, 4724, 2362, 1))))
        #expect(abs(png.getPhysicalWidth() - 12.0) < 0.01)
        #expect(abs(png.getPhysicalHeight() - 24.0) < 0.01)
    }
    // The files whose samples must be those of the first of the group, and
    // why: the PngSuite images of these groups are one image written in
    // several ways, so a decoder that reads them all gets the same pixels.
    private let same = [
        ["BASN0G16", "OI1N0G16", "OI2N0G16", "OI4N0G16", "OI9N0G16"],
        ["BASN2C16", "OI1N2C16", "OI2N2C16", "OI4N2C16", "OI9N2C16"],
        ["Z00N2C08", "Z03N2C08", "Z06N2C08", "Z09N2C08"],
        ["TP1N3P08", "TBBN3P08", "TBGN3P08", "TBWN3P08", "TBYN3P08"],
        ["BASN6A08", "BGAN6A08"],
    ]

    @Test func theImagesThatAreOneImageWrittenSeveralWaysDecodeAlike() throws {
        // The IDAT chunks of an image may be split any way the writer likes,
        // its data deflated at any level, and a background color or a
        // background with alpha carried beside it; none of that is the image.
        // These are the groups of PngSuite that say so, and each of them is
        // one image: a decoder that reads the four OI files differently, or
        // the four Z files, has read the chunks and not the image.
        for group in same {
            let first = TestSupport.crc32(try TestSupport.inflate(try decode(group[0]).getData()))
            for name in group.dropFirst() {
                let got = TestSupport.crc32(try TestSupport.inflate(try decode(name).getData()))
                #expect(got == first, "\(name) does not have the samples of \(group[0])")
            }
        }
    }

    @Test func anImageOfEverySizeFromOneToFortyPixelsIsDecodedWhole() throws {
        // The rows of a palette image of 1, 2 or 4 bits end in the bits that
        // pad them to a byte, and a width that is not a whole number of bytes
        // is where a decoder reads the padding as pixels or loses the last
        // ones. PngSuite has a file of every such width.
        let names = ["S01N3P01", "S02N3P01", "S03N3P01", "S04N3P01",
                "S05N3P02", "S06N3P02", "S07N3P02", "S08N3P02", "S09N3P02",
                "S32N3P04", "S33N3P04", "S34N3P04", "S35N3P04", "S36N3P04",
                "S37N3P04", "S38N3P04", "S39N3P04", "S40N3P04"]
        for name in names {
            let png = try decode(name)
            // The number in the name is the width and the height of the file.
            let size = Int(name.dropFirst().prefix(2))!
            #expect(png.getWidth() == size, "\(name)")
            #expect(png.getHeight() == size, "\(name)")
            // A palette image is three bytes a pixel, whatever its bit depth.
            #expect(try TestSupport.inflate(png.getData()).count == 3*size*size, "\(name)")
        }
    }

    /// A PNG of the palette with the alpha of its colors.
    private func palettePNG(
            _ width: Int32, _ height: Int32, _ bitDepth: UInt8,
            _ palette: [UInt8], _ alpha: [UInt8], _ idat: [UInt8]) -> [UInt8] {
        let bytes = png(width, height, bitDepth, 3, palette, idat)
        // The tRNS chunk goes after the signature, the IHDR and the PLTE chunks.
        let at = 8 + 25 + 12 + palette.count
        var result = Array(bytes[0..<at])
        chunk(&result, "tRNS", alpha)
        return result + bytes[at...]
    }

    /// The PDF of a page with the image of the PNG, and the dictionary of the
    /// image added to the objects of a PDF that was read.
    private func dictionaries(_ png: [UInt8]) throws -> (String, String) {
        let memory = MemoryPDF()
        _ = try Image(memory.pdf, InputStream(data: Data(png)))
        _ = Page(memory.pdf, Letter.PORTRAIT)
        try memory.pdf.complete()
        var objects = [PDFobj]()
        _ = try Image(&objects, InputStream(data: Data(png)))
        return (TestSupport.latin1(memory.bytes), objects[objects.count - 1].dict.joined(separator: " "))
    }

    @Test func theIDATDataOfAGrayscaleTruecolorOrPaletteImageIsEmbeddedAsItIs() throws {
        let gray = TestSupport.deflate([0, 0xA5, 0x80, 2, 0xFF, 0x00])
        let rgb = TestSupport.deflate([1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6])
        let rgb16 = TestSupport.deflate([3] + [UInt8](repeating: 7, count: 12) + [2] + [UInt8](repeating: 9, count: 12))
        let indexes = TestSupport.deflate([0, 0x1B, 1, 0xE4])
        // name, PNG, IDAT data, the dictionary of the image object of the PDF
        // and that of the image added to the objects
        let cases: [(String, [UInt8], [UInt8], String, String)] = [
            ("gray of 1 bit", png(9, 2, 1, 0, nil, gray), gray,
                "/ColorSpace /DeviceGray\n/BitsPerComponent 1\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9>>\n",
                "/ColorSpace /DeviceGray /BitsPerComponent 1 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 1 /Columns 9 >>"),
            ("RGB of 8 bits", png(2, 2, 8, 2, nil, rgb), rgb,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 8 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 8 /Columns 2 >>"),
            ("RGB of 16 bits", png(2, 2, 16, 2, nil, rgb16), rgb16,
                "/ColorSpace /DeviceRGB\n/BitsPerComponent 16\n" +
                    "/DecodeParms <</Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2>>\n",
                "/ColorSpace /DeviceRGB /BitsPerComponent 16 " +
                    "/DecodeParms << /Predictor 15 /Colors 3 /BitsPerComponent 16 /Columns 2 >>"),
            // Two colors, and the four indexes of 2 bits: the ones past the
            // palette are black.
            ("palette of 2 bits", png(4, 2, 2, 3, [10, 20, 30, 40, 50, 60], indexes), indexes,
                "/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n",
                "/ColorSpace [ /Indexed /DeviceRGB 3 <0a141e28323c000000000000> ] /BitsPerComponent 2 " +
                    "/DecodeParms << /Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4 >>"),
        ]
        for (name, png, idat, want, want2) in cases {
            let (raw, dict) = try dictionaries(png)
            #expect(raw.contains(want + "/Length \(idat.count)\n>>\nstream\n" + TestSupport.latin1(idat)), "\(name)")
            #expect(!raw.contains("/SMask"), "\(name)")
            #expect(dict.contains(want2), "\(name): \(dict)")
        }
    }

    @Test func thePaletteImageWithAlphaHasTheSoftMaskOfItsIndexes() throws {
        // Two rows of 4 indexes of 2 bits, the second one filtered with Up,
        // and the alpha of the first two colors.
        let idat = TestSupport.deflate([0, 0x1B, 2, 0xC9])
        let png = palettePNG(4, 2, 2, [10, 20, 30, 40, 50, 60], [0, 128], idat)
        let (raw, dict) = try dictionaries(png)
        for want in [
                "/ColorSpace /DeviceGray\n/BitsPerComponent 8\n",
                "/SMask ",
                "/ColorSpace [/Indexed /DeviceRGB 3 <0a141e28323c000000000000>]\n/BitsPerComponent 2\n" +
                    "/DecodeParms <</Predictor 15 /Colors 1 /BitsPerComponent 2 /Columns 4>>\n" +
                    "/Length \(idat.count)\n>>\nstream\n" + TestSupport.latin1(idat)] {
            #expect(raw.contains(want), "\(want)")
        }
        #expect(dict.contains("/SMask") && dict.contains("/Indexed"), "\(dict)")
        // The indexes 0 1 2 3 and, with the row above added, 3 2 1 0.
        let image = try PNGImage(InputStream(data: Data(png)))
        #expect(try TestSupport.inflate(image.getAlpha()!) == [0, 128, 255, 255, 255, 255, 128, 0])
        let want: [UInt8] = [10, 20, 30, 40, 50, 60, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 40, 50, 60, 10, 20, 30]
        #expect(try TestSupport.inflate(image.getData()) == want)
    }

    @Test func idatDataThatIsMoreThanTheRowsIsDecodedAndCompressedAgain() throws {
        let rows: [UInt8] = [0, 1, 2, 3, 4, 5, 6]
        let palette: [UInt8] = [10, 20, 30, 40, 50, 60]
        let cases: [(String, [UInt8])] = [
            ("data after the rows", png(2, 1, 8, 2, nil, TestSupport.deflate(rows + [9, 9, 9]))),
            ("bytes after the stream", png(2, 1, 8, 2, nil, TestSupport.deflate(rows) + [0])),
            ("no checksum", png(2, 1, 8, 2, nil, Array(TestSupport.deflate(rows).dropLast(4)))),
            ("a palette image", png(2, 1, 8, 3, palette, TestSupport.deflate([0, 1, 0, 0]))),
        ]
        for (name, png) in cases {
            let (raw, dict) = try dictionaries(png)
            #expect(raw.contains("/ColorSpace /DeviceRGB\n/BitsPerComponent 8\n/Length "), "\(name)")
            #expect(!raw.contains("/DecodeParms") && !dict.contains("/DecodeParms"), "\(name)")
        }
        let image = try PNGImage(InputStream(data: Data(png(2, 1, 8, 2, nil, TestSupport.deflate(rows + [9])))))
        #expect(try image.stream == image.getData() && image.decodeColors == 0)
    }

    @Test func anUnknownFilterTypeOfARowOfIDATDataEmbeddedAsItIsIsRefused() {
        let palette: [UInt8] = [10, 20, 30]
        #expect(decodeError(png(8, 2, 1, 0, nil, TestSupport.deflate([0, 0xFF, 5, 0x00])))
                == "Invalid PNG filter type 5.")
        #expect(decodeError(png(2, 2, 8, 2, nil, TestSupport.deflate([1, 1, 2, 3, 4, 5, 6, 7, 1, 2, 3, 4, 5, 6])))
                == "Invalid PNG filter type 7.")
        #expect(decodeError(png(4, 1, 2, 3, palette, TestSupport.deflate([255, 0])))
                == "Invalid PNG filter type 255.")
        #expect(decodeError(palettePNG(4, 1, 2, palette, [0], TestSupport.deflate([5, 0])))
                == "Invalid PNG filter type 5.")
    }

    @Test func anImageWhoseAlphaIsOpaqueInEveryPixelHasNoSoftMask() throws {
        // The second row of each image is filtered with Up, so that its alpha
        // is only 255 once the filter is undone.
        var rgba = TestSupport.deflate([0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 0])
        var grayAlpha = TestSupport.deflate([0, 7, 255, 8, 255, 2, 1, 0, 1, 0])
        let palette: [UInt8] = [10, 20, 30, 40, 50, 60]
        // Three indexes 0 of 2 bits, and the index 1 in the bits after them.
        let indexes = TestSupport.deflate([0, 0x01, 0, 0x01])
        let sixColors: [UInt8] = [10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30, 10, 20, 30]
        let cases: [(String, [UInt8], [UInt8])] = [
            ("RGBA", png(2, 2, 8, 6, nil, rgba), [1, 2, 3, 4, 5, 6, 2, 3, 4, 5, 6, 7]),
            ("gray with alpha", png(2, 2, 8, 4, nil, grayAlpha), [7, 8, 8, 9]),
            ("a palette of opaque colors", palettePNG(3, 2, 2, palette, [255, 255], indexes), sixColors),
            ("a transparent color that no pixel is", palettePNG(3, 2, 2, palette, [255, 0], indexes), sixColors),
        ]
        for (name, png, samples) in cases {
            let (raw, dict) = try dictionaries(png)
            #expect(!raw.contains("/SMask") && !dict.contains("/SMask"), "\(name)")
            let image = try PNGImage(InputStream(data: Data(png)))
            #expect(image.getAlpha() == nil, "\(name)")
            #expect(try TestSupport.inflate(image.getData()) == samples, "\(name)")
        }
        // One pixel that is not quite opaque keeps the alpha of all four.
        rgba = TestSupport.deflate([0, 1, 2, 3, 255, 4, 5, 6, 255, 2, 1, 1, 1, 0, 1, 1, 1, 255])
        var image = try PNGImage(InputStream(data: Data(png(2, 2, 8, 6, nil, rgba))))
        #expect(try TestSupport.inflate(image.getAlpha()!) == [255, 255, 255, 254])
        // An image of alpha 0 in every pixel is transparent, and keeps its alpha.
        grayAlpha = TestSupport.deflate([0, 7, 0, 8, 0])
        image = try PNGImage(InputStream(data: Data(png(2, 1, 8, 4, nil, grayAlpha))))
        #expect(try TestSupport.inflate(image.getAlpha()!) == [0, 0])
    }

    @Test
    func aPDFA1DocumentHoldsAPngWithAlphaWhenEveryPixelIsOpaque() throws {
        // PDF/A-1 has no soft masks, and an image whose pixels are all opaque
        // needs none; one pixel that is not refuses the image.
        let opaque = TestSupport.deflate([0, 1, 2, 3, 255, 4, 5, 6, 255])
        #expect(try ReviewMediaTests.pdfAImageError(Compliance.PDF_A_1B,
                InputStream(data: Data(png(2, 1, 8, 6, nil, opaque)))) == "")
        let translucent = TestSupport.deflate([0, 1, 2, 3, 255, 4, 5, 6, 128])
        #expect(try ReviewMediaTests.pdfAImageError(Compliance.PDF_A_1B,
                InputStream(data: Data(png(2, 1, 8, 6, nil, translucent))))
                == "The PDF was not completed because of an earlier error: "
                + "A document of PDF_A_1B cannot hold an image with transparency: "
                + "PDF/A-1 has no soft masks, so its images are opaque.")
    }

    /// PNG files whose IDAT data is embedded as it is, each with the samples
    /// of its rows, the filters of the rows undone.
    private func sampleCases() -> [(String, [UInt8], [UInt8])] {
        return [
            // Two rows of 9 pixels of 1 bit, the second filtered with Up.
            ("gray of 1 bit", png(9, 2, 1, 0, nil, TestSupport.deflate([0, 0xA5, 0x80, 2, 0xFF, 0x00])),
                [0xA5, 0x80, 0xA4, 0x80]),
            // Sub, then Paeth.
            ("RGB of 8 bits", png(2, 2, 8, 2, nil, TestSupport.deflate([1, 1, 2, 3, 4, 5, 6, 4, 1, 2, 3, 4, 5, 6])),
                [1, 2, 3, 5, 7, 9, 2, 4, 6, 9, 12, 15]),
            // The indexes of 2 bits, not the colors, as the stream is /Indexed; Up.
            ("palette of 2 bits", png(4, 2, 2, 3, [10, 20, 30, 40, 50, 60], TestSupport.deflate([0, 0x1B, 2, 0xE4])),
                [0x1B, 0xFF]),
        ]
    }

    /// The image objects, in the order of their numbers.
    private func imageObjects(_ objects: [PDFobj]) -> [PDFobj] {
        return objects.filter { $0.getValue("/Subtype") == "/Image" }
    }

    /// A PDF with a page that draws each PNG.
    private func pngSamplesDocument() throws -> [UInt8] {
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        for (_, png, _) in sampleCases() {
            _ = try Image(memory.pdf, InputStream(data: Data(png))).drawOn(page)
        }
        try memory.pdf.complete()
        return memory.bytes
    }

    @Test func theDataOfAnImageEmbeddedAsItIsIsItsSamplesWhenRead() throws {
        let images = imageObjects(try TestSupport.read(try pngSamplesDocument()))
        let cases = sampleCases()
        try #require(images.count == cases.count)
        for (i, (name, _, samples)) in cases.enumerated() {
            #expect(images[i].getValue("/DecodeParms") != "", "\(name)")
            #expect(images[i].getData() == samples, "\(name)")
        }
    }

    @Test func anImageCopiedFromAPDFThatWasReadKeepsItsStream() throws {
        let read = imageObjects(try TestSupport.read(try pngSamplesDocument()))
        // An image made from the object, and the page merged whole.
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        for obj in read {
            _ = try Image(memory.pdf, obj).drawOn(page)
        }
        try memory.pdf.complete()
        let merged = MemoryPDF()
        try merged.pdf.merge(try TestSupport.read(try pngSamplesDocument()))
        try merged.pdf.complete()
        let cases = sampleCases()
        for copy in [memory.bytes, merged.bytes] {
            let copies = imageObjects(try TestSupport.read(copy))
            try #require(copies.count == read.count)
            for (i, (name, _, samples)) in cases.enumerated() {
                #expect(copies[i].stream == read[i].stream, "\(name)")
                #expect(copies[i].getValue("/DecodeParms") == read[i].getValue("/DecodeParms"), "\(name)")
                #expect(copies[i].getValue("/ColorSpace") == read[i].getValue("/ColorSpace"), "\(name)")
                #expect(copies[i].getData() == samples, "\(name)")
            }
        }
    }

    // An image copied from a PDF that was read keeps its soft mask, the alpha
    // of a PNG, an image of its own copied with it, and its color key mask:
    // both were left out, and a logo on a transparent background was drawn
    // on a solid box (22 October 2026).
    @Test func anImageCopiedFromAPDFThatWasReadKeepsItsMasks() throws {
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        for name in ["BASN6A08", "TBRN2C08"] {
            _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/\(name).PNG")).drawOn(page)
        }
        try memory.pdf.complete()
        let read = try TestSupport.read(memory.bytes)
        let drawn = drawnImages(read)
        try #require(drawn.count == 2)
        #expect(drawn[0].getValue("/SMask") != "")
        #expect(drawn[1].getValue("/Mask") != "")
        var numbered = [Int: PDFobj]()
        for obj in read {
            numbered[obj.number] = obj
        }
        for encrypted in [false, true] {
            let copied = MemoryPDF()
            if encrypted {
                _ = copied.pdf.setEncryption(Encryption(copied.pdf, Passwords(), Permissions()))
            }
            let copiedPage = Page(copied.pdf, Letter.PORTRAIT)
            for obj in drawn {
                _ = try Image(copied.pdf, obj).drawOn(copiedPage)
            }
            try copied.pdf.complete()
            let objects = try TestSupport.read(copied.bytes, "")
            var copies = [Int: PDFobj]()
            for obj in objects {
                copies[obj.number] = obj
            }
            let images = drawnImages(objects)
            try #require(images.count == 2, "encrypted \(encrypted)")
            let softMask = try #require(copies[images[0].getObjectNumbers("/SMask")[0]])
            let alpha = try #require(numbered[drawn[0].getObjectNumbers("/SMask")[0]])
            #expect(softMask.getData() == alpha.getData(), "the soft mask, encrypted \(encrypted)")
            #expect(images[1].getValue("/Mask") == drawn[1].getValue("/Mask"), "encrypted \(encrypted)")
        }
    }

    // Copied after the list read() returned was let go, the image keeps its
    // masks, which were held weakly and lost (the review of 28 October 2026).
    @Test func anImageCopiedAfterTheObjectsReadAreLetGoKeepsItsMasks() throws {
        func readImages() throws -> [PDFobj] {
            let memory = MemoryPDF()
            let page = Page(memory.pdf, Letter.PORTRAIT)
            for name in ["BASN6A08", "TBRN2C08"] {
                _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/\(name).PNG")).drawOn(page)
            }
            try memory.pdf.complete()
            return drawnImages(try TestSupport.read(memory.bytes))
        }
        let drawn = try readImages()
        try #require(drawn.count == 2)
        let copied = MemoryPDF()
        let page = Page(copied.pdf, Letter.PORTRAIT)
        for obj in drawn {
            _ = try Image(copied.pdf, obj).drawOn(page)
        }
        try copied.pdf.complete()
        let images = drawnImages(try TestSupport.read(copied.bytes))
        try #require(images.count == 2)
        #expect(images[0].getValue("/SMask") != "")
        #expect(images[1].getValue("/Mask") == drawn[1].getValue("/Mask"))
    }

    // The images drawn, not their soft masks.
    private func drawnImages(_ objects: [PDFobj]) -> [PDFobj] {
        return imageObjects(objects).filter { $0.getValue("/ColorSpace") != "/DeviceGray" }
    }

    // The mask of an image that was not read from a PDF, which has no other
    // objects to copy it from, is refused, as a color space that refers to
    // one is.
    @Test func aMaskThatCannotBeCopiedIsRefused() {
        let obj = PDFobj()
        obj.dict = ["<<", "/Width", "1", "/Height", "1", "/SMask", "5", "0", "R", ">>"]
        do {
            _ = try Image(MemoryPDF().pdf, obj)
            Issue.record("a mask that cannot be copied was left out")
        } catch let error as PDFjetError {
            #expect(error.message.contains("/SMask 5 0 R"), "\(error.message)")
        } catch {
            Issue.record("\(error)")
        }
    }

    /// The PDF of a page that draws the PngSuite images of the names.
    private func pngSuiteDocument(_ names: String...) throws -> [UInt8] {
        let memory = MemoryPDF()
        let page = Page(memory.pdf, Letter.PORTRAIT)
        for name in names {
            _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/\(name).PNG")).drawOn(page)
        }
        try memory.pdf.complete()
        return memory.bytes
    }

    // An image copied from a PDF that was read keeps its stencil mask, a /Mask
    // that refers to an image of one bit with /ImageMask true, copied with it
    // as its soft mask is: only the soft mask and the color key mask were
    // tested (the review of 28 October 2026). PDFjet draws no image with a
    // stencil mask, so the PDF read is one of two PNGs of 32 by 32 pixels, its
    // objects edited after they were read: the gray image of one bit made the
    // stencil mask of the color one.
    @Test func anImageCopiedFromAPDFThatWasReadKeepsItsStencilMask() throws {
        let read = imageObjects(try TestSupport.read(try pngSuiteDocument("BASN2C08", "BASN0G01")))
        try #require(read.count == 2)
        let drawn = read[0]
        let stencil = read[1]
        let i = try #require(stencil.dict.firstIndex(of: "/ColorSpace"))
        try #require(stencil.dict[i + 1] == "/DeviceGray", "\(stencil.dict.joined(separator: " "))")
        try #require(stencil.getValue("/BitsPerComponent") == "1")
        stencil.dict[i] = "/ImageMask"
        stencil.dict[i + 1] = "true"
        let open = try #require(drawn.dict.firstIndex(of: "<<"))
        drawn.dict.insert(contentsOf: ["/Mask", String(stencil.number), "0", "R"], at: open + 1)

        for encrypted in [false, true] {
            let copied = MemoryPDF()
            if encrypted {
                _ = copied.pdf.setEncryption(Encryption(copied.pdf, Passwords(), Permissions()))
            }
            _ = try Image(copied.pdf, drawn).drawOn(Page(copied.pdf, Letter.PORTRAIT))
            try copied.pdf.complete()
            let objects = try TestSupport.read(copied.bytes, "")
            var copies = [Int: PDFobj]()
            for obj in objects {
                copies[obj.number] = obj
            }
            let image = try #require(imageObjects(objects).last { $0.getValue("/ImageMask") == "" },
                    "encrypted \(encrypted)")
            let tokens = image.valueTokens("/Mask")
            try #require(tokens.count == 3 && tokens[2] == "R",
                    "encrypted \(encrypted): /Mask \(tokens.joined(separator: " "))")
            let mask = try #require(copies[image.getObjectNumbers("/Mask")[0]], "encrypted \(encrypted)")
            #expect(mask.getValue("/Subtype") == "/Image", "encrypted \(encrypted)")
            #expect(mask.getValue("/ImageMask") == "true", "encrypted \(encrypted)")
            #expect(mask.getValue("/ColorSpace") == "", "encrypted \(encrypted)")
            #expect(mask.getValue("/Width") == "32", "encrypted \(encrypted)")
            #expect(mask.stream == stencil.stream, "encrypted \(encrypted)")
            #expect(mask.getValue("/DecodeParms") == stencil.getValue("/DecodeParms"), "encrypted \(encrypted)")
        }
    }

    // The soft mask of an image copied from a PDF that was read keeps its
    // /Matte, the color the image was blended with (the review of 28 October
    // 2026). PDFjet writes no /Matte, so the soft mask of a PNG with alpha has
    // one added after it was read.
    @Test func theSoftMaskOfACopiedImageKeepsItsMatte() throws {
        let read = try TestSupport.read(try pngSuiteDocument("BASN6A08"))
        let drawn = try #require(imageObjects(read).last { $0.getValue("/SMask") != "" },
                "the PNG is not drawn with an /SMask")
        let number = drawn.getObjectNumbers("/SMask")[0]
        let softMask = try #require(read.first { $0.number == number })
        let open = try #require(softMask.dict.firstIndex(of: "<<"))
        softMask.dict.insert(contentsOf: ["/Matte", "[", "1", "1", "1", "]"], at: open + 1)

        let copied = MemoryPDF()
        _ = try Image(copied.pdf, drawn).drawOn(Page(copied.pdf, Letter.PORTRAIT))
        try copied.pdf.complete()
        let objects = try TestSupport.read(copied.bytes)
        var copies = [Int: PDFobj]()
        for obj in objects {
            copies[obj.number] = obj
        }
        let image = try #require(imageObjects(objects).last { $0.getValue("/SMask") != "" },
                "the copy has no /SMask")
        let mask = try #require(copies[image.getObjectNumbers("/SMask")[0]])
        #expect(mask.getValue("/Matte") == "[ 1 1 1 ]")
        #expect(mask.stream == softMask.stream)
    }

    @Test func theDataOfEveryPngSuiteImageEmbeddedAsItIsHasNoFilterTypes() throws {
        var embedded = 0
        for (name, width, height, colorType, bitDepth, _, _, _, _) in PNGImageTests.suite {
            let memory = MemoryPDF()
            _ = try Image(memory.pdf, TestSupport.open("tests/data/PngSuite/\(name).PNG"))
                    .drawOn(Page(memory.pdf, Letter.PORTRAIT))
            try memory.pdf.complete()
            for obj in imageObjects(try TestSupport.read(memory.bytes)) where obj.getValue("/DecodeParms") != "" {
                embedded += 1
                let colors = colorType == 2 ? 3 : 1
                let rowLength = (width * colors * bitDepth + 7) / 8
                #expect(obj.getData().count == height * rowLength, "\(name)")
            }
        }
        #expect(embedded > 0)
    }

    // An image copied from a PDF into an encrypted one is encrypted with it, its
    // stream and the palette of its color space, which a reader decrypts back
    // to what they were: they were copied as they were, and a viewer found no
    // image (review of 11 October 2026, #11).
    @Test func anImageCopiedIntoAnEncryptedPDFIsEncrypted() throws {
        let read = imageObjects(try TestSupport.read(try pngSamplesDocument()))
        let memory = MemoryPDF()
        _ = memory.pdf.setEncryption(Encryption(memory.pdf, Passwords(), Permissions()))
        let page = Page(memory.pdf, Letter.PORTRAIT)
        for obj in read {
            _ = try Image(memory.pdf, obj).drawOn(page)
        }
        try memory.pdf.complete()
        let pdf = TestSupport.latin1(memory.bytes)
        let copies = imageObjects(try TestSupport.read(memory.bytes, ""))
        try #require(copies.count == read.count)
        var palettes = 0
        for (i, (name, _, _)) in sampleCases().enumerated() {
            #expect(copies[i].stream == read[i].stream, "\(name): the stream is not the one copied")
            let colorSpace = read[i].getValue("/ColorSpace")
            #expect(copies[i].getValue("/ColorSpace") == colorSpace, "\(name)")
            if colorSpace.contains("/Indexed") {
                palettes += 1
                let open = colorSpace.firstIndex(of: "<")!
                let close = colorSpace.firstIndex(of: ">")!
                let palette = String(colorSpace[colorSpace.index(after: open)..<close])
                #expect(!pdf.contains(palette), "\(name): the palette is in the PDF as it was")
            }
        }
        #expect(palettes > 0, "no image of a palette was copied")
    }

    // An image whose color space refers to another object of the PDF it was
    // read from is refused, as the object is not copied with it.
    @Test func anImageThatRefersToAnotherObjectIsRefused() {
        let obj = PDFobj()
        obj.dict = ["<<", "/Type", "/XObject", "/Subtype", "/Image", "/Width", "1", "/Height", "1",
                "/ColorSpace", "[", "/ICCBased", "5", "0", "R", "]", "/BitsPerComponent", "8", ">>"]
        do {
            _ = try Image(TestSupport.newPDF(), obj)
            Issue.record("an image that refers to another object is copied")
        } catch {
            #expect(TestSupport.message(error).contains("/ICCBased 5 0 R"))
        }
        obj.dict = ["<<", "/Width", "1", "/Height", "1", "/ColorSpace", "5", "0", "R", ">>"]
        #expect(throws: (any Error).self, "a color space of a reference is copied") {
            _ = try Image(TestSupport.newPDF(), obj)
        }
    }

    // IHDR is the first chunk, and the only IHDR: a tRNS before it was read
    // for a gray image, and an RGB image was written with the /Mask of a gray
    // one (review of 11 October 2026, #38).
    @Test func theIHDRChunkIsFirstAndOnce() throws {
        var ihdr = [UInt8]()
        PNGImageTests.bigEndian32(1, &ihdr)
        PNGImageTests.bigEndian32(1, &ihdr)
        ihdr.append(contentsOf: [8, 2, 0, 0, 0])    // RGB of 8 bits
        let idat = TestSupport.deflate([0, 7, 7, 7])
        func file(_ chunks: [(String, [UInt8])]) -> [UInt8] {
            var bytes: [UInt8] = [0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]
            for (type, data) in chunks {
                chunk(&bytes, type, data)
            }
            return bytes
        }
        let want = "Invalid PNG: the IHDR chunk must be the first chunk, and only the first."
        #expect(decodeError(file([("tRNS", [0, 7]), ("IHDR", ihdr), ("IDAT", idat), ("IEND", [])])) == want,
                "tRNS first")
        #expect(decodeError(file([("IHDR", ihdr), ("IHDR", ihdr), ("IDAT", idat), ("IEND", [])])) == want,
                "two IHDR")
        // And ImageSize refuses what reading the image refuses (review of
        // 12 October 2026, R28)
        for bad in [file([("tRNS", [0, 7]), ("IHDR", ihdr), ("IDAT", idat), ("IEND", [])]),
                    file([("IHDR", ihdr), ("IHDR", ihdr), ("IDAT", idat), ("IEND", [])])] {
            let error = #expect(throws: PDFjetError.self) { _ = try ImageSize.read(InputStream(data: Data(bad))) }
            #expect(error?.message == want)
        }
        // In its place, the tRNS of an RGB image is its three samples.
        let png = file([("IHDR", ihdr), ("tRNS", [0, 7, 0, 7, 0, 7]), ("IDAT", idat), ("IEND", [])])
        _ = try PNGImage(InputStream(data: Data(png)))
    }
}
