pub(super) fn png(fb: &[u32], w: usize, h: usize) -> Vec<u8> {
    let stride = w * 4;
    let mut rgba = Vec::with_capacity(stride * h);
    for &px in fb {
        let a = px >> 24;
        let un = |c: u32| (c * 255 + a / 2).checked_div(a).map_or(0, |v| v.min(255) as u8);
        rgba.extend_from_slice(&[un((px >> 16) & 255), un((px >> 8) & 255), un(px & 255), a as u8]);
    }
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let mut row = vec![0u8; stride];
    for y in 0..h {
        let cur = &rgba[y * stride..][..stride];
        let mut best = (u64::MAX, 0u8);
        for f in 0..3u8 {
            filter(f, cur, if y > 0 { Some(&rgba[(y - 1) * stride..][..stride]) } else { None }, &mut row);
            let cost = row.iter().map(|&b| (b as i8).unsigned_abs() as u64).sum();
            if cost < best.0 {
                best = (cost, f);
            }
        }
        filter(best.1, cur, if y > 0 { Some(&rgba[(y - 1) * stride..][..stride]) } else { None }, &mut row);
        raw.push(best.1);
        raw.extend_from_slice(&row);
    }
    let mut z = vec![0x78, 0x01];
    z.extend(deflate(&raw));
    z.extend(adler32(&raw).to_be_bytes());

    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend((w as u32).to_be_bytes());
    ihdr.extend((h as u32).to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

pub(super) fn filter(f: u8, cur: &[u8], prev: Option<&[u8]>, out: &mut [u8]) {
    for i in 0..cur.len() {
        let left = if i >= 4 { cur[i - 4] } else { 0 };
        let up = prev.map_or(0, |p| p[i]);
        out[i] = match f {
            1 => cur[i].wrapping_sub(left),
            2 => cur[i].wrapping_sub(up),
            _ => cur[i],
        };
    }
}

pub(super) fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend((data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend(kind);
    out.extend(data);
    let crc = crc32(&out[start..]);
    out.extend(crc.to_be_bytes());
}

pub(super) fn crc32(data: &[u8]) -> u32 {
    let mut c = !0u32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

pub(super) fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in data {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

pub(super) struct Bits {
    pub(super) out: Vec<u8>,
    pub(super) acc: u32,
    pub(super) n: u32,
}

impl Bits {
    pub(super) fn put(&mut self, v: u32, n: u32) {
        self.acc |= v << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    pub(super) fn code(&mut self, code: u32, len: u32) {
        let rev = (0..len).fold(0, |r, i| r | ((code >> i) & 1) << (len - 1 - i));
        self.put(rev, len);
    }

    pub(super) fn sym(&mut self, v: u32) {
        match v {
            0..=143 => self.code(0x30 + v, 8),
            144..=255 => self.code(0x190 + v - 144, 9),
            256..=279 => self.code(v - 256, 7),
            _ => self.code(0xc0 + v - 280, 8),
        }
    }
}

pub(super) const LEN_BASE: [u16; 29] = [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];

pub(super) const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];

pub(super) fn deflate(data: &[u8]) -> Vec<u8> {
    let mut b = Bits { out: Vec::with_capacity(data.len() / 8), acc: 0, n: 0 };
    b.put(1, 1);
    b.put(1, 2);
    let mut i = 0;
    while i < data.len() {
        let mut run = 0;
        if i > 0 {
            while run < 258 && i + run < data.len() && data[i + run] == data[i - 1] {
                run += 1;
            }
        }
        if run >= 3 {
            let k = LEN_BASE.iter().rposition(|&l| l as usize <= run).unwrap();
            b.sym(257 + k as u32);
            b.put((run - LEN_BASE[k] as usize) as u32, LEN_EXTRA[k] as u32);
            b.code(0, 5);
            i += run;
        } else {
            b.sym(data[i] as u32);
            i += 1;
        }
    }
    b.sym(256);
    if b.n > 0 {
        b.out.push(b.acc as u8);
    }
    b.out
}

#[test]
fn png_header_and_checksums() {
    let fb = [0xff00_0000u32, 0xff00_0000, 0xff00_0000, 0x8080_8080, 0, 0xffff_ffff];
    let p = png(&fb, 3, 2);
    assert_eq!(&p[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&p[12..16], b"IHDR");
    assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
}
