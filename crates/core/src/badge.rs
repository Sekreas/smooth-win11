//! The colour of the badges programs paint, to paint one like it while a program says nothing.
use std::collections::HashMap;

/// The colour most of a picture has, as 0xRRGGBB, if it is a colour at all: neither the number nor a dark line around it.
/// `bgra` is premultiplied.
pub fn colour(bgra: &[u8]) -> Option<u32> {
    let mut all: HashMap<[u8; 3], (u32, [u32; 3])> = HashMap::new();
    let mut solid = 0;
    for p in bgra.as_chunks::<4>().0.iter().filter(|p| p[3] > 240) {
        solid += 1;
        let c = [p[2], p[1], p[0]];
        if c.iter().max()? - c.iter().min()? > 60 {
            let (n, sum) = all.entry(c.map(|v| v >> 5)).or_default();
            *n += 1;
            sum.iter_mut().zip(c).for_each(|(s, v)| *s += v as u32);
        }
    }
    let (n, sum) = all.into_values().max_by_key(|x| (x.0, x.1))?;
    let [r, g, b] = sum.map(|s| s / n);
    (n * 4 >= solid).then_some(r << 16 | g << 8 | b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_counts_and_not_the_number() {
        let paint = |parts: &[(usize, [u8; 4])]| parts.iter().flat_map(|(n, p)| p.repeat(*n)).collect::<Vec<u8>>();
        let (red, white, dark, clear) = ([0x5a, 0x1e, 0xe0, 255], [255; 4], [0x10, 0x04, 0x20, 255], [0x20, 0x04, 0x60, 100]);
        assert_eq!(colour(&paint(&[(60, red), (25, white), (10, dark), (80, clear)])), Some(0xe01e5a));
        assert_eq!(colour(&paint(&[(5, red), (90, white)])), None, "a white picture with a little red");
        assert_eq!(colour(&paint(&[(90, dark), (9, white)])), None);
        assert_eq!(colour(&[]), None);
    }
}
