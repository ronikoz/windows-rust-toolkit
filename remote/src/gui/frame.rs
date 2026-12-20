//! A tightly packed BGRA update within the negotiated desktop.
use ironrdp_pdu::geometry::InclusiveRectangle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub h: usize,
}
impl Region {
    pub fn full(w: u16, h: u16) -> Self {
        Self {
            x: 0,
            y: 0,
            w: w.into(),
            h: h.into(),
        }
    }
    pub fn bounded(r: &InclusiveRectangle, w: u16, h: u16) -> Self {
        if r.left > r.right || r.top > r.bottom || r.right >= w || r.bottom >= h {
            return Self::full(w, h);
        }
        Self {
            x: r.left.into(),
            y: r.top.into(),
            w: usize::from(r.right - r.left) + 1,
            h: usize::from(r.bottom - r.top) + 1,
        }
    }
    pub fn union(self, b: Self) -> Self {
        let x = self.x.min(b.x);
        let y = self.y.min(b.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(b.x + b.w) - x,
            h: (self.y + self.h).max(b.y + b.h) - y,
        }
    }
    pub fn offset(self, pitch: usize) -> usize {
        self.y * pitch + self.x * 4
    }
    pub fn pack(self, src: &[u8], width: u16) -> Vec<u8> {
        let pitch = usize::from(width) * 4;
        let src = &src[self.offset(pitch)..];
        if self.w * 4 == pitch {
            return src[..pitch * self.h].to_vec();
        }
        let mut bytes = Vec::with_capacity(self.w * self.h * 4);
        for row in src.chunks(pitch).take(self.h) {
            bytes.extend_from_slice(&row[..self.w * 4]);
        }
        bytes
    }
    pub fn apply(
        self,
        frame: &mut Option<(u16, u16, Vec<u8>)>,
        width: u16,
        height: u16,
        bytes: Vec<u8>,
    ) -> Result<(), &'static str> {
        let full = Self::full(width, height);
        if !(1..=3840).contains(&width)
            || !(1..=2160).contains(&height)
            || self.w == 0
            || self.h == 0
            || self.x.checked_add(self.w).is_none_or(|x| x > full.w)
            || self.y.checked_add(self.h).is_none_or(|y| y > full.h)
            || bytes.len() != self.w * self.h * 4
        {
            return Err("Invalid desktop frame");
        }
        if self == full {
            *frame = Some((width, height, bytes));
            return Ok(());
        }
        let (_, _, buffer) = frame
            .as_mut()
            .filter(|(w, h, _)| (*w, *h) == (width, height))
            .ok_or("Missing desktop baseline")?;
        let pitch = full.w * 4;
        for (dst, src) in buffer[self.offset(pitch)..]
            .chunks_mut(pitch)
            .zip(bytes.chunks_exact(self.w * 4))
        {
            dst[..src.len()].copy_from_slice(src);
        }
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn updates_preserve_neighbours_and_last_pixel() {
        let src: Vec<u8> = (0..80).collect();
        for y in 0..4 {
            for x in 0..5 {
                for w in 1..=5 - x {
                    for h in 1..=4 - y {
                        let r = Region { x, y, w, h };
                        let mut f = Some((5, 4, vec![0; 80]));
                        r.apply(&mut f, 5, 4, r.pack(&src, 5)).unwrap();
                        for (i, &v) in f.unwrap().2.iter().enumerate() {
                            let inside =
                                (x..x + w).contains(&(i / 4 % 5)) && (y..y + h).contains(&(i / 20));
                            assert_eq!(v, if inside { src[i] } else { 0 });
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn resize_requires_new_baseline() {
        let r = Region::full(1, 1);
        let mut f = None;
        assert!(r.apply(&mut f, 4, 4, vec![0; 4]).is_err());
        r.apply(&mut f, 1, 1, vec![0; 4]).unwrap();
        assert!(r.apply(&mut f, 4, 4, vec![0; 4]).is_err());
        assert!(Region { x: usize::MAX, ..r }
            .apply(&mut f, 1, 1, vec![0; 4])
            .is_err());
        assert_eq!(r.union(Region { x: 3, y: 3, ..r }), Region::full(4, 4));
    }
}
