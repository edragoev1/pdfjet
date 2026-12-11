/*
 * OCG.java
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
package com.pdfjet;

class OCG {
    // Fields to hold object number and name
    int objNumber;
    String name;
    boolean visible;

    // Constructor to initialize the OCG object with objNumber, name and visibility
    OCG(int objNumber, String name, boolean visible) {
        this.objNumber = objNumber;
        this.name = name;
        this.visible = visible;
    }
}
