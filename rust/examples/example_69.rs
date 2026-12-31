//! An expense report, Example_69 of PDFjet for Java. Run from the repository's folder:
//!   cargo run --manifest-path rust/Cargo.toml --example example_69
mod office;
use office::*;

const EMPLOYEE: &str = "Jordan Ellis";
/// The date, the category, what it was, and the amount in cents
const EXPENSES: [(&str, &str, &str, i64); 9] = [
    ("Nov 2", "Travel", "Bus, Port Elgin to Kitchener, return", 6400),
    ("Nov 2", "Travel", "Train, Kitchener to Toronto Union, return", 8640),
    ("Nov 2", "Lodging", "Hotel, two nights, taxes included", 41230),
    ("Nov 2", "Meals", "Dinner", 3875),
    ("Nov 3", "Meals", "Lunch with the shop's team, four people", 12620),
    ("Nov 3", "Supplies", "Sticky notes and markers for the workshop", 2345),
    ("Nov 3", "Meals", "Dinner", 4110),
    ("Nov 4", "Travel", "Subway fares, three days", 1980),
    ("Nov 4", "Meals", "Lunch at the station", 1685),
];

fn main() {
    let mut d = Office::new(&format!("Expense report, {EMPLOYEE}, 2026-11-02"), EMPLOYEE, LETTER);
    let (left, right, width) = (d.left, d.right, d.width());
    let (regular, semi_bold) = (d.regular, d.semi_bold);
    d.text(semi_bold, 20.0, "Expense report", left, 64.0, BLUE, "H1");
    d.text_right(semi_bold, 11.0, SELLER, right, 64.0, BLACK, "P");
    d.rule(left, right, 80.0, RULE, 0.5);

    // A label and its value beside it
    let detail = |d: &mut Office, label: &str, value: &str, y: f64| {
        d.text(semi_bold, 11.0, label, left, y, BLACK, "P");
        d.text(regular, 11.0, value, left + 90.0, y, INK, "P");
    };
    detail(&mut d, "Employee", EMPLOYEE, 106.0);
    detail(&mut d, "Purpose", "Discovery interviews at Contoso Books, Toronto", 123.0);
    detail(&mut d, "Dates", "November 2, 2026 to November 4, 2026", 140.0);

    let mut rows = vec![row(["Date", "Category", "What it was", "Amount"])];
    rows.extend(EXPENSES.iter().map(|e| row([e.0, e.1, e.2, &money(e.3)])));
    let end = d.table(&rows, &[12.0, 16.0, 56.0, 16.0], &[3], 172.0, MARGIN);

    // The total of each category, in the order they first come
    let mut categories: Vec<(&str, i64)> = Vec::new();
    for (_, category, _, amount) in EXPENSES {
        match categories.iter_mut().find(|c| c.0 == category) {
            Some(c) => c.1 += amount,
            None => categories.push((category, amount)),
        }
    }
    let total = categories.iter().map(|c| c.1).sum();
    let mut y = d.room(end + 24.0, 17.0 * categories.len() as f64 + 190.0);
    for (category, amount) in categories {
        d.text_right(regular, 11.0, &format!("{category}: {}", money(amount)), right, y, BLACK, "P");
        y += 17.0;
    }
    d.text_right(semi_bold, 14.0, &format!("To pay back: {} CAD", money(total)), right, y + 12.0, BLACK, "P");
    detail(&mut d, "Pay back by", "Bank transfer", y + 12.0);

    // What the signatures confirm, and the lines to sign on
    let confirm = "I confirm these expenses were for the business and sign below.";
    d.text(regular, 11.0, confirm, left, y + 46.0, BLACK, "P");
    for (who, y) in [(format!("Employee, {EMPLOYEE}"), y + 98.0), ("Approved by the manager".into(), y + 150.0)] {
        for (caption, x, width) in [(who.as_str(), left, 0.6 * width - 24.0), ("Date", left + 0.6 * width, 0.4 * width)]
        {
            d.rule(x, x + width, y, INK, 0.75);
            d.text(regular, 9.0, caption, x, y + 13.0, DIM_GRAY, "P");
        }
    }

    d.page_numbers(52.0);
    d.save("Example_69.pdf");
}
