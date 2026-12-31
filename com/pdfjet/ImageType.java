/*
 * ImageType.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

/**
 * Used to specify the image type of an image.
 * Supported types: ImageType.JPG, ImageType.PNG, ImageType.BMP and ImageType.WEBP
 * See the Image class for more information.
 */
enum ImageType {
    /** JPEG image */
    JPG,
    /** PNG image */
    PNG,
    /** Bitmap image */
    BMP,
    /** WebP image */
    WEBP
}
