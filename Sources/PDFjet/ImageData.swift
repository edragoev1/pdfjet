/**
 * ImageData.swift
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
import Foundation

///
/// A PNG, JPEG, BMP or WebP file read once, for the images of many PDFs: its pixels
/// decoded and compressed as a PDF holds them, its alpha, and its size. An
/// Image made of it with `Image(pdf, imageData)` writes it into its PDF
/// without reading the file again, so a batch of documents with the same logo
/// reads the logo once.
///
/// It does not change once made, so threads that make PDFs at the same time
/// can share it.
///
public struct ImageData: Sendable {
    let imageType: ImageType
    // The pixels of the image across and down
    let pixelWidth: Int
    let pixelHeight: Int
    // The size the file asks for the image to be drawn at, or 0 by 0
    let physicalWidth: Float
    let physicalHeight: Float
    // The Exif orientation of a JPEG, 2 to 8, or 0
    let orientation: Int
    // The stream of the image object: a JPEG's bytes, or the pixels compressed
    var data: [UInt8]
    // The alpha of a PNG, a BMP or a WebP, compressed, or empty
    var alpha: [UInt8]
    // The color space, or nil for a JPEG of no color space, which is not drawn
    var colorSpace: String?
    var bitsPerComponent: Int
    // The /Mask of the transparent color of a grayscale or truecolor PNG, or
    // nil
    var colorKeyMask: [Int]?
    // The colors of a pixel of a PNG whose stream is its IDAT data, for the
    // /DecodeParms that undo the PNG filters of its rows, or 0
    var decodeColors: Int
    // The colors of the /Indexed color space of a palette PNG, or nil
    var palette: [UInt8]?
    // True for a CMYK JPEG that Adobe software wrote, with its inks inverted
    let invertedInks: Bool
    // The picture of an SVG, which is smooth however large it is drawn
    var interpolated = false
    // The samples, compressed, of the function that gives an RGB JPEG of an SVG
    // other colors, SVGRecoloring.GRID of each of its three, or nil
    var recolor: [UInt8]?

    ///
    /// Reads the image from the bytes of a PNG, JPEG, BMP or WebP file.
    ///
    /// - Parameter bytes: the bytes of the image file.
    ///
    public init(_ bytes: [UInt8]) throws {
        imageType = try Image.typeOf(bytes)
        var space: String? = "DeviceRGB"
        var bits = 8
        var mask: [Int]?
        var colors = 0
        var indexed: [UInt8]?
        var inverted = false
        var turned = 0
        var a = [UInt8]()
        if imageType == ImageType.JPG {
            let jpg = try JPGImage(bytes)
            data = jpg.getData()
            pixelWidth = Int(jpg.getWidth())
            pixelHeight = Int(jpg.getHeight())
            if jpg.getColorComponents() == 1 {
                space = "DeviceGray"
            } else if jpg.getColorComponents() == 4 {
                space = "DeviceCMYK"
                inverted = jpg.isAdobe()
            } else if jpg.getColorComponents() != 3 {
                space = nil
            }
            physicalWidth = jpg.getPhysicalWidth()
            physicalHeight = jpg.getPhysicalHeight()
            turned = jpg.orientation
        } else if imageType == ImageType.PNG {
            let png = try PNGImage(InputStream(data: Data(bytes)))
            data = png.stream
            pixelWidth = png.getWidth()
            pixelHeight = png.getHeight()
            mask = png.getColorKeyMask()
            colors = png.decodeColors
            indexed = png.palette
            a = png.getAlpha() ?? [UInt8]()
            let (pngSpace, pngBits) = png.getColorSpace()
            space = pngSpace
            bits = pngBits
            physicalWidth = png.getPhysicalWidth()
            physicalHeight = png.getPhysicalHeight()
        } else if imageType == ImageType.WEBP {
            let webp = try WebPImage(bytes)
            data = webp.getData()
            pixelWidth = webp.getWidth()
            pixelHeight = webp.getHeight()
            a = webp.getAlpha()
            physicalWidth = 0.0
            physicalHeight = 0.0
        } else {
            let bmp = try BMPImage(InputStream(data: Data(bytes)))
            data = bmp.getData()
            pixelWidth = bmp.getWidth()
            pixelHeight = bmp.getHeight()
            a = bmp.getAlpha() ?? [UInt8]()
            physicalWidth = bmp.getPhysicalWidth()
            physicalHeight = bmp.getPhysicalHeight()
        }
        colorSpace = space
        bitsPerComponent = bits
        colorKeyMask = mask
        decodeColors = colors
        palette = indexed
        invertedInks = inverted
        orientation = turned
        alpha = a
    }

    // An image of pixels in DeviceRGB, or of a palette, compressed, and of their
    // alpha, compressed too.
    init(_ width: Int, _ height: Int, bits: Int, data: [UInt8], alpha: [UInt8], palette: [UInt8]?) {
        imageType = ImageType.PNG
        pixelWidth = width
        pixelHeight = height
        physicalWidth = 0.0
        physicalHeight = 0.0
        orientation = 0
        self.data = data
        self.alpha = alpha
        colorSpace = "DeviceRGB"
        bitsPerComponent = bits
        colorKeyMask = nil
        decodeColors = 0
        self.palette = palette
        invertedInks = false
    }

    ///
    /// Reads the image from a stream of a PNG, JPEG, BMP or WebP file.
    ///
    /// - Parameter stream: the stream to read the image from.
    ///
    public init(_ stream: InputStream) throws {
        try self.init(try Content.getFromStream(stream))
    }

    ///
    /// Reads the image from a PNG, JPEG, BMP or WebP file.
    ///
    /// - Parameter filePath: the path of the image file.
    ///
    public init(_ filePath: String) throws {
        guard let stream = InputStream(fileAtPath: filePath),
                FileManager.default.fileExists(atPath: filePath) else {
            throw PDFjetError(message: "File not found: " + filePath)
        }
        try self.init(stream)
    }

    ///
    /// Returns the width of the image in pixels.
    ///
    public func getPixelWidth() -> Int {
        return pixelWidth
    }

    ///
    /// Returns the height of the image in pixels.
    ///
    public func getPixelHeight() -> Int {
        return pixelHeight
    }
}
