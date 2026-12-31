//! The classes of characters the fonts measure and choose by. Characters
//! are code points.

/// Default_Ignorable_Code_Point, but those taken on their own: no width
pub fn is_ignorable(ch: u32) -> bool {
    if ch == 0x00ad {
        return true;
    }
    if ch < 0x034f || (ch > 0x034f && ch < 0x061c) || (ch > 0x3164 && ch < 0xfe00) {
        return false;
    }
    ch == 0x034f
        || ch == 0x061c
        || ch == 0x115f
        || ch == 0x1160
        || ch == 0x17b4
        || ch == 0x17b5
        || (0x180b..=0x180f).contains(&ch)
        || ch == 0x200b
        || (0x202a..=0x202e).contains(&ch)
        || (0x2060..=0x206f).contains(&ch)
        || ch == 0x3164
        || (0xfe00..=0xfe0f).contains(&ch)
        || ch == 0xffa0
        || (0xfff0..=0xfff8).contains(&ch)
        || (0x1bca0..=0x1bca3).contains(&ch)
        || (0x1d173..=0x1d17a).contains(&ch)
        || (0xe0000..=0xe0fff).contains(&ch)
}

/// The right-to-left and left-to-right marks and the zero width joiners
pub fn is_joiner_or_rlm(ch: u32) -> bool {
    ch == 0x200f || ch == 0x200e || ch == 0x200c || ch == 0x200d
}

/// The C0 and C1 control characters and DEL, drawn as a space
pub fn is_control(ch: u32) -> bool {
    ch < 0x20 || (0x7f..=0x9f).contains(&ch)
}

pub const KOREAN_FAMILY: &str = "IBMPlexSansKR";
pub const CHINESE_FAMILY: &str = "IBMPlexSansTC";

pub fn is_hangul(c: u32) -> bool {
    (0xac00..=0xd7a3).contains(&c)
        || (0x1100..=0x11ff).contains(&c)
        || (0x3130..=0x318f).contains(&c)
        || (0xa960..=0xa97f).contains(&c)
        || (0xd7b0..=0xd7ff).contains(&c)
}

pub fn is_chinese(c: u32) -> bool {
    (0x4e00..=0x9fff).contains(&c)
        || (0x3400..=0x4dbf).contains(&c)
        || (0x20000..=0x2fa1f).contains(&c)
        || (0xf900..=0xfaff).contains(&c)
        || (0x3000..=0x303f).contains(&c)
        || (0x3100..=0x312f).contains(&c)
        || (0x31a0..=0x31bf).contains(&c)
        || (0xff00..=0xffef).contains(&c)
}

pub fn weight_of(family: &str, name: &str) -> String {
    if name.contains("SemiBold") {
        format!("{family}-SemiBold")
    } else if name.contains("Bold") {
        format!("{family}-Bold")
    } else {
        format!("{family}-Regular")
    }
}

pub fn is_right_to_left(c: u32) -> bool {
    (0x0590..=0x08ff).contains(&c)
        || (0xfb1d..=0xfdff).contains(&c)
        || (0xfe70..=0xfeff).contains(&c)
        || (0x10800..=0x10fff).contains(&c)
        || (0x1e800..=0x1efff).contains(&c)
}
