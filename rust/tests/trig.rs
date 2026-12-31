use pdfjet::trig;

#[test]
fn as_the_reference() {
    // Each line: x, and its sine, cosine, tangent, arc tangent and arc
    // tangent of (x, 0.7), as bits
    let text = include_str!("../testdata/trig.txt");
    for line in text.lines() {
        let v: Vec<u64> = line.split(' ').map(|h| u64::from_str_radix(h, 16).unwrap()).collect();
        let x = f64::from_bits(v[0]);
        let got = [trig::sin(x), trig::cos(x), trig::tan(x), trig::atan(x), trig::atan2(x, 0.7)];
        for (i, g) in got.iter().enumerate() {
            let want = f64::from_bits(v[i + 1]);
            // To 2 units of the last place, or near 0 to 2^-52 of 1
            let near = 2.0 * f64::EPSILON * want.abs().max(1.0);
            assert!(g.to_bits() == want.to_bits() || (g - want).abs() <= near, "fn {i} of {x}: {g} not {want}");
        }
    }
}

#[test]
fn fastfloat() {
    use pdfjet::fastfloat::format_float32 as f;
    assert_eq!(f(0.0), "0");
    assert_eq!(f(-0.001), "0");
    assert_eq!(f(1.5), "1.5");
    assert_eq!(f(12.345), "12.35");
    assert_eq!(f(-3.10), "-3.1");
    assert_eq!(f(841.89), "841.89");
    assert_eq!(f(1e7), "10000000");
    assert_eq!(f(f64::NAN), "0");
}
