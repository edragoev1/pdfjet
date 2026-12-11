// optionalcontentgroup.go
//
// Copyright (c) 2026 PDFjet Software
// Licensed under the MIT License. See LICENSE file in the project root.
//
// Original author: Mark Paxton
// Modified and adapted for use in PDFjet by Evgeni Dragoev

package pdfjet

import (
	"encoding/hex"
	"strconv"
	"unicode/utf16"

	"github.com/edragoev1/pdfjet/v9/src/internal/token"
)

// OptionalContentGroup is container for drawable objects that can be drawn on a page as part of Optional Content Group.
// Please see the PDF specification and Example_47 for more details.
//
// @author Mark Paxton
type OptionalContentGroup struct {
	objNumber  int
	pdf        *PDF
	name       string
	ocgNumber  int
	visible    bool
	printable  bool
	exportable bool
	components []Drawable
	// On pages that were read: the number of its name, past those a page
	// holds, and its copy in the objects of the last of them it was added to
	readNumber int
	readCopy   *PDFobj
}

// NewOptionalContentGroup constructs optional content group.
func NewOptionalContentGroup(pdf *PDF, name string) *OptionalContentGroup {
	ocg := new(OptionalContentGroup)
	ocg.pdf = pdf
	ocg.name = name
	ocg.ocgNumber = -1
	ocg.components = make([]Drawable, 0)
	return ocg
}

// GetName returns the name of this optional content group.
func (ocg *OptionalContentGroup) GetName() string {
	return ocg.name
}

// Add appends drawable component to this optional content group.
func (ocg *OptionalContentGroup) Add(drawable Drawable) *OptionalContentGroup {
	ocg.components = append(ocg.components, drawable)
	return ocg
}

// Clear removes all drawable components from this optional content group.
func (ocg *OptionalContentGroup) Clear() *OptionalContentGroup {
	ocg.components = make([]Drawable, 0)
	return ocg
}

// GetComponents returns a copy of the list of drawable components in this
// optional content group.
func (ocg *OptionalContentGroup) GetComponents() []Drawable {
	return append([]Drawable(nil), ocg.components...)
}

// SetVisible sets the visibility of the group.
func (ocg *OptionalContentGroup) SetVisible(visible bool) *OptionalContentGroup {
	ocg.visible = visible
	return ocg
}

// SetPrintable sets whether this group is printed. In a PDF/UA or PDF/A
// document every group that is shown is printed: they have no setting for a
// group that is not, and the viewers print what they show.
func (ocg *OptionalContentGroup) SetPrintable(printable bool) *OptionalContentGroup {
	ocg.printable = printable
	return ocg
}

// SetExportable sets the exportable components.
func (ocg *OptionalContentGroup) SetExportable(exportable bool) *OptionalContentGroup {
	ocg.exportable = exportable
	return ocg
}

// DrawOn draws the components in the optional content group on the page and
// returns the largest x and y coordinates of their bottom right corners.
func (ocg *OptionalContentGroup) DrawOn(page *Page) [2]float32 {
	xy := [2]float32{0.0, 0.0}
	if page.pdf != ocg.pdf {
		page.pdf.fail("The optional content group belongs to another PDF.")
		return xy
	}
	// veraPDF refused the document (review of 12 October 2026, R10)
	if page.pdf.isPDFA1() {
		page.pdf.fail("A document of " + page.pdf.compliance.String() +
			" cannot have optional content: PDF/A-1 has none; PDF/A-2 and PDF/A-3 have it.")
		return xy
	}
	if page.pageObj == nil && ocg.ocgNumber == -1 {
		ocg.write()
	}

	if len(ocg.components) > 0 {
		page.appendString("/OC ")
		page.appendString(ocg.nameOn(page))
		page.appendString(" BDC\n")
		for _, component := range ocg.components {
			corner := component.DrawOn(page)
			xy[0] = max(xy[0], corner[0])
			xy[1] = max(xy[1], corner[1])
		}
		page.appendString("\nEMC\n")
	}
	return xy
}

// write writes this group to the document, which lists it in its
// /OCProperties.
func (ocg *OptionalContentGroup) write() {
	ocg.pdf.newObj()
	ocg.pdf.appendByteArray(token.BeginDictionary)
	ocg.pdf.appendString("/Type /OCG\n")

	ocg.pdf.appendString("/Name ")
	ocg.pdf.appendTextString(ocg.name)
	ocg.pdf.appendString("\n")

	ocg.pdf.appendString("/Usage <<\n")
	if ocg.visible {
		ocg.pdf.appendString("/View << /ViewState /ON >>\n")
	} else {
		ocg.pdf.appendString("/View << /ViewState /OFF >>\n")
	}
	if ocg.printable {
		ocg.pdf.appendString("/Print << /PrintState /ON >>\n")
	} else {
		ocg.pdf.appendString("/Print << /PrintState /OFF >>\n")
	}
	if ocg.exportable {
		ocg.pdf.appendString("/Export << /ExportState /ON >>\n")
	} else {
		ocg.pdf.appendString("/Export << /ExportState /OFF >>\n")
	}
	ocg.pdf.appendString(">>\n")
	ocg.pdf.appendByteArray(token.EndDictionary)
	ocg.pdf.endObj()

	ocg.objNumber = ocg.pdf.getObjNumber()

	ocg.pdf.groups = append(ocg.pdf.groups, ocg)
	ocg.ocgNumber = len(ocg.pdf.groups)
}

// nameOn returns the name of this group in the resources of the page: on a
// page that was read that of its copy in the objects, which Page.Complete
// adds, as the objects of an existing PDF are added before the document's.
func (ocg *OptionalContentGroup) nameOn(page *Page) string {
	if page.pageObj != nil {
		if ocg.readNumber == 0 {
			page.pdf.readGroupNames++
			ocg.readNumber = page.pdf.readGroupNames
		}
		return page.readResourceName(readResource{category: "/Properties", group: ocg}, "/OC", ocg.readNumber)
	}
	return page.resourceName("/Properties", "/OC", ocg.ocgNumber, nil, ocg.objNumber)
}

// addToObjects adds this group to the objects of a PDF that was read, once
// for all the pages of the same objects, and returns a reference to it.
// AddObjects lists it in the /OCProperties of the document; Merge takes the
// document's own group for it.
func (ocg *OptionalContentGroup) addToObjects(objects *[]*PDFobj) []string {
	if !inObjects(ocg.readCopy, *objects) {
		state := func(on bool) string {
			if on {
				return "/ON"
			}
			return "/OFF"
		}
		name := []byte{0xFE, 0xFF}
		for _, unit := range utf16.Encode([]rune(ocg.name)) {
			name = append(name, byte(unit>>8), byte(unit))
		}
		obj := newPDFobj().setNumber(len(*objects) + 1)
		obj.dict = []string{"<<", "/Type", "/OCG", "/Name", "<" + hex.EncodeToString(name) + ">",
			"/Usage", "<<", "/View", "<<", "/ViewState", state(ocg.visible), ">>",
			"/Print", "<<", "/PrintState", state(ocg.printable), ">>",
			"/Export", "<<", "/ExportState", state(ocg.exportable), ">>", ">>", ">>"}
		obj.group = ocg
		*objects = append(*objects, obj)
		ocg.readCopy = obj
	}
	return []string{strconv.Itoa(ocg.readCopy.number), "0", "R"}
}
