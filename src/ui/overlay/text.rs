use super::*;

pub struct Text {
    pub(super) prop: Option<Rc<UiFont>>,
    pub(super) mono: Option<Fonts>,
    pub(super) scratch: RefCell<Vec<u8>>,
}

pub(super) const MONO_PX: f32 = 13.0;

#[derive(Clone, Copy, Debug)]
pub struct Ink {
    pub px: f32,
    pub c: [f32; 3],
    pub a: f32,
    pub weight: u16,
    pub clip: (i32, i32),
}

impl Ink {
    pub fn new(px: f32, c: [f32; 3]) -> Ink {
        Ink { px, c, a: 1.0, weight: 400, clip: (i32::MIN, i32::MAX) }
    }

    pub fn alpha(mut self, a: f32) -> Ink {
        self.a = a;
        self
    }

    pub fn bold(mut self) -> Ink {
        self.weight = crate::render::font::BOLD;
        self
    }

    pub fn medium(mut self) -> Ink {
        self.weight = crate::render::font::MEDIUM;
        self
    }

    pub fn clip(mut self, x0: i32, x1: i32) -> Ink {
        self.clip = (x0, x1);
        self
    }
}

impl Text {
    pub fn load() -> Text {
        let prop = UiFont::shared();
        let mono = prop.is_none().then(|| Fonts::new(&FontCfg::sized(MONO_PX)));
        Text { prop, mono, scratch: RefCell::default() }
    }

    pub fn width(&self, s: &str, px: f32) -> i32 {
        match (&self.prop, &self.mono) {
            (Some(f), _) => f.width(s, px),
            (None, Some(m)) => s.chars().count() as i32 * m.small(px / MONO_PX).cell_w as i32,
            _ => 0,
        }
    }

    pub fn fit<'a>(&self, s: &'a str, px: f32, max: i32) -> Cow<'a, str> {
        fit(s, max, |t| self.width(t, px))
    }

    pub fn draw(&self, p: &mut Paint, x: i32, cy: i32, s: &str, k: Ink) {
        let (x0, x1) = k.clip;
        if let Some(f) = &self.prop {
            let base = cy + (f.cap_height(k.px) / 2.0).round() as i32;
            f.draw(s, k.px, x, base, k.weight, |gx, gy, cov| {
                if gx >= x0 && gx < x1 {
                    p.put(gx, gy, k.c, k.a * cov as f32 / 255.0);
                }
            });
            return;
        }
        let Some(fonts) = &self.mono else { return };
        let m = fonts.small(k.px / MONO_PX);
        let (cw, ch) = (m.cell_w as i32, m.cell_h as i32);
        let mut buf = self.scratch.borrow_mut();
        for (n, c) in s.chars().enumerate() {
            if c == ' ' {
                continue;
            }
            fonts.raster_into(&mut buf, &m, c, k.weight > crate::render::font::MEDIUM, false);
            let (gx, gy) = (x + n as i32 * cw, cy - ch / 2);
            for yy in 0..ch {
                for xx in 0..cw {
                    let i = ((yy * cw + xx) * 3) as usize;
                    let cov = (buf[i] as u32 + buf[i + 1] as u32 + buf[i + 2] as u32) / 3;
                    if cov != 0 && gx + xx >= x0 && gx + xx < x1 {
                        p.put(gx + xx, gy + yy, k.c, k.a * cov as f32 / 255.0);
                    }
                }
            }
        }
    }

}

pub fn fit<'a>(s: &'a str, max: i32, width: impl Fn(&str) -> i32) -> Cow<'a, str> {
    if width(s) <= max {
        return Cow::Borrowed(s);
    }
    let ell = width("…");
    let prefix = |k: usize| s.char_indices().nth(k).map_or(s, |(b, _)| &s[..b]);
    let (mut lo, mut hi) = (0, s.chars().count());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if width(prefix(mid)) + ell <= max {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let kept = prefix(lo);
    let mut out = String::with_capacity(kept.len() + '…'.len_utf8());
    out.push_str(kept);
    out.push('…');
    Cow::Owned(out)
}

pub fn dec(n: usize, buf: &mut [u8; 20]) -> &str {
    let (mut at, mut n) = (buf.len(), n);
    loop {
        at -= 1;
        buf[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            break;
        }
    }
    std::str::from_utf8(&buf[at..]).unwrap_or_default()
}
