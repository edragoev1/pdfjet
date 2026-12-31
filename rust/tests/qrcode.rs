use pdfjet::qrcode::qr_modules;

// Each line of testdata/qr.txt: the text as JSON, the level, and the rows of
// the modules, or ERR and the words of the refusal, from a reference encoder
#[test]
fn modules_match_typescript() {
    for line in include_str!("../testdata/qr.txt").lines() {
        if let Some(at) = line.find(" ERR ") {
            let (text, level) = line[..at].rsplit_once(' ').unwrap();
            let text: String = serde_json::from_str(text).unwrap();
            assert_eq!(qr_modules(&text, level.parse().unwrap()).unwrap_err(), &line[at + 5..]);
            continue;
        }
        let (head, expected) = line.rsplit_once(' ').unwrap();
        let (text, level) = head.rsplit_once(' ').unwrap();
        let text: String = serde_json::from_str(text).unwrap();
        let level: u32 = level.parse().unwrap();
        let m = qr_modules(&text, level).unwrap();
        let got: Vec<String> = m.iter().map(|r| r.iter().map(|&d| if d { '1' } else { '0' }).collect()).collect();
        assert_eq!(got.join(","), expected, "{text:?} at {level}");
    }
}
