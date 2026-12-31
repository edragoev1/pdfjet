//! The agenda of a meeting, Example_73 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_73
mod office;
use office::*;

/// The topic, who leads it, and how many minutes it takes
const TOPICS: [(&str, &str, i64); 5] = [
    ("Welcome and the notes of the last meeting", "Dana", 5),
    ("Contoso Books website: the wireframes", "Jordan", 20),
    ("New clients this month", "Lee", 20),
    ("Holiday schedule", "Sam", 10),
    ("Anything else, and the next meeting", "All", 5),
];
/// Ten o'clock, in minutes
const START: i64 = 600;

fn main() {
    let mut d = Office::new("Team meeting, 2026-11-12", SELLER, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let time = |minutes: i64| format!("{}:{:02}", minutes / 60, minutes % 60);

    // The topics, each starting when the one before it ends
    let mut rows = vec![row(["Time", "Topic", "Who"])];
    let mut end = START;
    for (topic, who, minutes) in TOPICS {
        rows.push(row([&time(end), topic, who]));
        end += minutes;
    }

    d.text(d.semi_bold, 18.0, "Team meeting", left, 62.0, BLUE, "H1");
    let when =
        format!("Thursday, November 12, 2026 · {} to {}\nMeeting room 2, or by video call", time(START), time(end));
    let y = d.paragraph(&when, left, 72.0, width) + 12.0;
    d.rule(left, right, y, RULE, 0.5);
    let y = d.paragraph("Attending: Dana, Sam, Jordan, Lee · Notes: Sam", left, y + 12.0, width);

    d.text(d.semi_bold, 14.0, "Agenda", left, y + 30.0, BLUE, "H2");
    let y = d.table(&rows, &[15.0, 60.0, 25.0], &[], y + 40.0, MARGIN);

    // The actions of the last meeting, checked at its start
    let actions = [
        row(["Action", "Who", "By"]),
        row(["Write up the interviews at Contoso Books", "Jordan", "2026-11-09"]),
        row(["Call the two new clients", "Lee", "2026-11-19"]),
        row(["Post the holiday schedule", "Sam", "2026-11-13"]),
    ];
    d.text(d.semi_bold, 14.0, "Actions from the last meeting", left, y + 30.0, BLUE, "H2");
    d.table(&actions, &[60.0, 20.0, 20.0], &[], y + 40.0, MARGIN);
    d.save("Example_73.pdf");
}
