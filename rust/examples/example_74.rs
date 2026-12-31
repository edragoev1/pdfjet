//! The minutes of a meeting, Example_74 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_74
mod office;
use office::*;
use pdfjet::text_block::TextBlock;

/// What was said, by topic of the agenda
const NOTES: [(&str, &str); 3] = [
    (
        "Contoso Books website",
        "Jordan wrote up the interviews at the shop, and the site map and the wireframes for computers and phones \
         are done. Contoso Books reviews them with us tomorrow; the design phase starts after that.",
    ),
    (
        "New clients",
        "Two new clients this month, both from the website. A third has asked for a quote for a catalog of 32 \
         pages. Lee was away, so Dana calls the two new clients in his place.",
    ),
    (
        "Holidays",
        "The studio is closed from December 24 to January 2. Work due in that week is moved to the week before; Sam \
         tells the clients.",
    ),
];
const TOP: f64 = 62.0;

/// A heading in blue; where the text under it starts. With no room for a
/// line under it, it goes on to a new page rather than alone at the bottom
fn heading(d: &mut Office, text: &str, tag: &str, size: f64, y: f64) -> f64 {
    let mut y = y;
    if y + 40.0 > d.size.1 - FOOTER_ROOM {
        d.add_page();
        y = TOP;
    }
    d.text(d.semi_bold, size, text, d.left, y, BLUE, tag);
    y + 8.0
}

/// The text, on a new page when it does not fit; where it ends
fn paragraph(d: &mut Office, text: &str, y: f64) -> f64 {
    let mut y = y;
    let mut block = TextBlock::new(d.regular, 11.0, text);
    block.set_line_spacing(1.15);
    block.set_size(d.width(), 0.0);
    if y + block.get_height(&d.pdf.fonts) > d.size.1 - FOOTER_ROOM {
        d.add_page();
        y = TOP;
    }
    block.set_location(d.left, y);
    block.draw_on(&mut d.page()).1
}

fn main() {
    let mut d = Office::new("Team meeting, 2026-11-12: minutes", SELLER, LETTER);
    let (left, right) = (d.left, d.right);
    let y = heading(&mut d, "Team meeting: minutes", "H1", 18.0, TOP);
    let when = "Thursday, November 12, 2026 · 10:00 to 11:00\nMeeting room 2, and by video call";
    let y = paragraph(&mut d, when, y) + 12.0;
    d.rule(left, right, y, RULE, 0.5);
    let y = paragraph(&mut d, "Present: Dana, Sam, Jordan · Absent: Lee · Notes: Sam", y + 12.0);

    let mut y = heading(&mut d, "What was said", "H2", 14.0, y + 30.0);
    for (topic, note) in NOTES {
        y = heading(&mut d, topic, "H3", 11.0, y + 18.0);
        y = paragraph(&mut d, note, y);
    }

    let y = heading(&mut d, "Actions", "H2", 14.0, y + 30.0);
    let actions = [
        row(["Action", "Who", "By"]),
        row(["Send the notes of the review to the team", "Jordan", "2026-11-16"]),
        row(["Send the quote for the catalog", "Dana", "2026-11-14"]),
        row(["Call the two new clients", "Dana", "2026-11-19"]),
        row(["Tell clients of the holiday closing", "Sam", "2026-12-01"]),
    ];
    let y = d.table(&actions, &[60.0, 20.0, 20.0], &[], y, TOP);
    paragraph(&mut d, "Next meeting: Thursday, November 26, 2026, at 10:00.", y + 18.0);

    d.page_numbers(52.0);
    d.save("Example_74.pdf");
}
