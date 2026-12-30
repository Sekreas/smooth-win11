//! Batteries of what has a receiver of its own instead of Bluetooth: what to ask, and how to read the answer. All of it only
//! asks, nothing is set. How LAMZU, Compx and Audeze do it comes from Wireless Device Battery Monitor (GPL-3.0-or-later,
//! https://github.com/krisgfx9/Wireless-Device-Battery-Monitor), which has it for Audeze from HaloBattery (MIT).

use crate::bluetooth::DeviceKind;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// A feature report of 64 bytes.
    Lamzu,
    /// Reports of 17 bytes with a sum at the end.
    Compx,
    Audeze,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Model {
    pub name: &'static str,
    pub kind: DeviceKind,
    pub way: Way,
}

/// The maker and the product, from the path Windows has for a device.
pub fn ids(path: &str) -> Option<(u16, u16)> {
    let path = path.to_lowercase();
    let number = |key: &str| {
        let at = path.find(key)? + key.len();
        u16::from_str_radix(path.get(at..at + 4)?, 16).ok()
    };
    Some((number("vid_")?, number("pid_")?))
}

/// What is known by these numbers. Anything else is left alone.
pub fn model(maker: u16, product: u16) -> Option<Model> {
    let mouse = |name, way| Some(Model { name, kind: DeviceKind::Mouse, way });
    let headphones = |name| Some(Model { name, kind: DeviceKind::Headphones, way: Way::Audeze });
    match (maker, product) {
        // These are other makers' at the same number.
        (0x373E, 0x0009 | 0x000A | 0x0038 | 0x0039 | 0x0066 | 0x0067) => None,
        (0x373E, 0x0016 | 0x001C..=0x001E) | (0x37B0, 0x001F | 0x003A | 0x003B | 0x0044) => mouse("LAMZU Maya X", Way::Lamzu),
        (0x37B0, 0x0005 | 0x000B | 0x000C | 0x001C | 0x001E) => mouse("LAMZU Tachi", Way::Lamzu),
        (0x37B0, 0x0009 | 0x000F | 0x0010) => mouse("LAMZU Inca", Way::Lamzu),
        (0x37B0, 0x0011 | 0x0013 | 0x0015 | 0x003C | 0x0050) => mouse("LAMZU Maya", Way::Lamzu),
        (0x37B0, 0x002C | 0x0052) => mouse("LAMZU Maya M", Way::Lamzu),
        (0x37B0, 0x0007 | 0x000D | 0x000E) => mouse("LAMZU Paro", Way::Lamzu),
        (0x37B0, 0x0003 | 0x0017 | 0x0019 | 0x001B | 0x0021 | 0x0023 | 0x0030 | 0x0032 | 0x0040) => mouse("LAMZU Thorn", Way::Lamzu),
        (0x37B0, 0x0025 | 0x0027 | 0x0028 | 0x002A | 0x002B | 0x003E | 0x003F) => mouse("LAMZU Atlantis", Way::Lamzu),
        (0x37B0, 0x0042 | 0x0056) => mouse("LAMZU Orcus", Way::Lamzu),
        (0x373E | 0x37B0, _) => mouse("LAMZU", Way::Lamzu),
        // The older Atlantis, Thorn and Maya.
        (0x3554, 0xF50D | 0xF50F | 0xF510) => mouse("LAMZU", Way::Compx),
        (0x3329, 0x4B18 | 0x4B19 | 0x4B1A | 0x4B1E) => headphones("Audeze Maxwell"),
        (0x3329, 0x4B28 | 0x4B29 | 0x4BA8 | 0x4BA9) => headphones("Audeze Maxwell 2"),
        _ => None,
    }
}

pub fn lamzu_ask() -> [u8; 65] {
    let mut b = [0; 65];
    (b[3], b[4], b[6]) = (2, 2, 0x83);
    b
}
/// How full it is. 0 means that the mouse does not answer its receiver: it sleeps or is switched off.
pub fn lamzu(b: &[u8]) -> Option<u8> {
    // With the number of the report before it, or without.
    let b = if b.first() == Some(&0xA1) { b } else { b.get(1..)? };
    (b.len() > 7 && b[0] == 0xA1 && b[3] == 2 && b[5] == 0x83 && b[7] <= 100).then(|| b[7])
}

fn sum(b: &[u8]) -> u8 {
    b.iter().take(16).fold(0x55u8, |s, x| s.wrapping_sub(*x))
}
pub fn compx_ask() -> [u8; 17] {
    let mut b = [0; 17];
    (b[0], b[1]) = (8, 4);
    b[16] = sum(&b);
    b
}
pub fn compx(b: &[u8]) -> Option<u8> {
    (b.len() >= 17 && b[..2] == [8, 4] && b[16] == sum(b) && b[6] <= 100).then(|| b[6])
}

pub fn audeze_ask() -> [u8; 62] {
    let mut b = [0; 62];
    b[..9].copy_from_slice(&[0x06, 0x07, 0x80, 0x05, 0x5A, 0x03, 0x00, 0xD6, 0x0C]);
    b
}
pub fn audeze(b: &[u8]) -> Option<u8> {
    // That the question has arrived looks the same, with nothing in it.
    let only_heard = |i: usize| i >= 3 && b[i - 3..i] == [0x5B, 3, 0];
    (0..b.len().saturating_sub(4)).find(|&i| b[i..i + 4] == [0xD6, 0x0C, 0, 0] && b[i + 4] <= 100 && !only_heard(i)).map(|i| b[i + 4])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_path_says_what_it_is() {
        assert_eq!(ids(r"\\?\hid#vid_373e&pid_001E&mi_01&col05#8&2a#{4d1e55b2}"), Some((0x373E, 0x001E)));
        assert_eq!([ids(r"\\?\hid#{00001812-0000}_dev_vid&02046d"), ids("vid_37"), ids("")], [None; 3]);
    }
    #[test]
    fn only_what_is_known_is_asked() {
        assert_eq!(model(0x373E, 0x001E).map(|m| (m.name, m.kind)), Some(("LAMZU Maya X", DeviceKind::Mouse)));
        assert_eq!(model(0x3329, 0x4B19).map(|m| (m.way, m.kind)), Some((Way::Audeze, DeviceKind::Headphones)));
        assert_eq!([model(0x373E, 0x000A), model(0x3554, 0xFA09), model(0x046D, 0xC547)], [None; 3]);
    }
    #[test]
    fn a_lamzu_answers_with_or_without_the_number_of_the_report() {
        let mut b = [0; 65];
        (b[1], b[4], b[6], b[7], b[8]) = (0xA1, 2, 0x83, 1, 76);
        assert_eq!([lamzu(&b), lamzu(&b[1..])], [Some(76); 2]);
        b[1] = 0xA0;
        assert_eq!([lamzu(&b), lamzu(&b[..3]), lamzu(&[])], [None; 3], "it sleeps");
    }
    #[test]
    fn a_wrong_sum_is_no_answer() {
        assert_eq!(compx_ask()[16], 0x49);
        let mut b = compx_ask();
        b[6] = 64;
        assert_eq!(compx(&b), None);
        b[16] = sum(&b);
        assert_eq!(compx(&b), Some(64));
    }
    #[test]
    fn an_audeze_says_first_that_it_has_heard() {
        let heard = [7, 9, 0x80, 0x05, 0x5B, 3, 0, 0xD6, 0x0C, 0, 0, 0, 0];
        assert_eq!(audeze(&heard), None);
        let full = [&heard[..], &[0x05, 0x5D, 5, 0, 0xD6, 0x0C, 0, 0, 80]].concat();
        assert_eq!(audeze(&full), Some(80));
        assert_eq!(audeze(&[0xD6, 0x0C]), None);
    }
}
