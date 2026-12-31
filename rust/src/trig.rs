//! Sine, cosine, tangent and arc tangent, by the libm crate: the same bits
//! on every machine and in WebAssembly, where the system's own functions
//! may differ in the last bit, and an SVG's arc then lands a hundredth of a
//! point away in one PDF and not in another.

pub fn sin(x: f64) -> f64 {
    libm::sin(x)
}

pub fn cos(x: f64) -> f64 {
    libm::cos(x)
}

pub fn tan(x: f64) -> f64 {
    libm::tan(x)
}

pub fn atan(x: f64) -> f64 {
    libm::atan(x)
}

pub fn atan2(y: f64, x: f64) -> f64 {
    libm::atan2(y, x)
}
