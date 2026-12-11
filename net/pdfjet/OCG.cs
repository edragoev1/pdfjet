/*
 * OCG.cs
 *
 * Copyright (c) 2026 PDFjet Software
 * Licensed under the MIT License. See LICENSE file in the project root.
 */
using System;

namespace PDFjet.NET {
/// <summary>Holds the object number and the name of an optional content group.</summary>
internal class OCG {
    // Fields to hold object number and name
    internal int objNumber;
    internal String name;
    internal bool visible;

    // Constructor to initialize the OCG object with objNumber, name and visibility
    internal OCG(int objNumber, String name, bool visible) {
        this.objNumber = objNumber;
        this.name = name;
        this.visible = visible;
    }
}
}
