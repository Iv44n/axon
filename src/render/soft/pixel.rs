use super::*;

pub(super) fn unpack(c: u32) -> [u32; 4] {
    [c & 255, (c >> 8) & 255, (c >> 16) & 255, c >> 24]
}

pub(super) fn argb(p: [u32; 4]) -> u32 {
    p[3] << 24 | p[0] << 16 | p[1] << 8 | p[2]
}

pub(super) fn from_argb(c: u32) -> [u32; 4] {
    [(c >> 16) & 255, (c >> 8) & 255, c & 255, c >> 24]
}

pub(super) fn div255(x: u32) -> u32 {
    (x + 127) / 255
}

#[cfg(test)]
pub(super) fn text_px(fg: [u32; 4], bg: [u32; 4], c: u32) -> [u32; 4] {
    let a = bg[3] + div255((255 - bg[3]) * c);
    let m = |i: usize| (fg[i] * c * 255 + bg[i] * bg[3] * (255 - c) + 32512) / 65025;
    [m(0), m(1), m(2), a]
}

pub(super) fn text_px3(fg: [u32; 4], bg: [u32; 4], c: [u32; 3]) -> [u32; 4] {
    let a = bg[3] + div255((255 - bg[3]) * c[0].max(c[1]).max(c[2]));
    let m = |i: usize| (fg[i] * c[i] * 255 + bg[i] * bg[3] * (255 - c[i]) + 32512) / 65025;
    [m(0), m(1), m(2), a]
}

pub(super) fn overlay(dst: [u32; 4], color: [u32; 4], c: u32) -> [u32; 4] {
    if c == 0 {
        return dst;
    }
    let m = |i: usize| (div255(color[i] * c) + div255(dst[i] * (255 - c))).min(255);
    [m(0), m(1), m(2), (c + div255(dst[3] * (255 - c))).min(255)]
}

pub(super) fn dimmed(px: [u32; 4], dim: u32) -> [u32; 4] {
    if dim >= 255 {
        return px;
    }
    px.map(|c| div255(c * dim))
}

pub(super) fn over(src: [u32; 4], dst: u32) -> u32 {
    if src[3] == 255 {
        return argb(src);
    }
    let d = from_argb(dst);
    let m = |i: usize| (src[i] + div255(d[i] * (255 - src[3]))).min(255);
    argb([m(0), m(1), m(2), m(3)])
}

impl Soft {
    pub(super) fn paint_bg(&self, fb: &mut [u32], y0: usize, y1: usize, x0: usize, x1: usize) {
        if x0 >= x1 {
            return;
        }
        let (w, h) = (self.w, self.h);
        for y in y0..y1.min(h) {
            let row = &mut fb[y * w..][..w];
            let (b0, b1) = match chrome::flat_from(y, h, self.ui.maximized) {
                Some(band) => (band.clamp(x0, x1), w.saturating_sub(band).clamp(x0, x1)),
                None => (x1, x1),
            };
            for x in (x0..b0).chain(b1.max(b0)..x1) {
                row[x] = self.bg_px(x, y);
            }
            if b1 > b0 {
                row[b0..b1].fill(self.bg_px(w / 2, y));
            }
        }
    }

    pub(super) fn bg_px(&self, x: usize, y: usize) -> u32 {
        chrome::pixel(x, y, self.w, self.h, self.opacity, &self.ui)
    }
}
