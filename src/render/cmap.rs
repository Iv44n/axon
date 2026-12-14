pub fn ui_char(c: u32) -> bool {
    matches!(c,
        0x20..=0x7e
        | 0xa0..=0x17f
        | 0x370..=0x3ff
        | 0x400..=0x4ff
        | 0x2000..=0x206f
        | 0x20a0..=0x20cf
        | 0x2100..=0x214f
        | 0x2190..=0x21ff
        | 0x2200..=0x22ff
        | 0x2300..=0x23ff
        | 0x25a0..=0x25ff
        | 0x2700..=0x27bf)
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

pub fn narrow(bytes: &[u8], keep: impl Fn(u32) -> bool) -> Option<Vec<u8>> {
    let tag = u32_at(bytes, 0)?;
    if !matches!(tag, 0x0001_0000 | 0x4f54_544f | 0x7472_7565) {
        return None;
    }
    let tables = u16_at(bytes, 4)? as usize;
    let rec = (0..tables).map(|i| 12 + 16 * i).find(|&r| bytes.get(r..r + 4) == Some(b"cmap"))?;
    let (off, len) = (u32_at(bytes, rec + 8)? as usize, u32_at(bytes, rec + 12)? as usize);
    let cmap = bytes.get(off..off.checked_add(len)?)?;
    let pairs = mappings(cmap, &keep)?;

    let mut groups: Vec<(u32, u32, u32)> = Vec::new();
    for (c, g) in pairs {
        match groups.last_mut() {
            Some((start, end, g0)) if c == *end + 1 && g == *g0 + (c - *start) => *end = c,
            _ => groups.push((c, c, g)),
        }
    }
    let sub_len = 16 + 12 * groups.len();
    let mut table = Vec::with_capacity(12 + sub_len);
    table.extend_from_slice(&[0, 0, 0, 1, 0, 3, 0, 10]);
    table.extend_from_slice(&12u32.to_be_bytes());
    table.extend_from_slice(&[0, 12, 0, 0]);
    table.extend_from_slice(&(sub_len as u32).to_be_bytes());
    table.extend_from_slice(&0u32.to_be_bytes());
    table.extend_from_slice(&(groups.len() as u32).to_be_bytes());
    for (start, end, g) in groups {
        for v in [start, end, g] {
            table.extend_from_slice(&v.to_be_bytes());
        }
    }

    let mut out = Vec::with_capacity(bytes.len() + table.len() + 4);
    out.extend_from_slice(bytes);
    out.resize(out.len().next_multiple_of(4), 0);
    let at = out.len() as u32;
    out.extend_from_slice(&table);
    out[rec + 8..rec + 12].copy_from_slice(&at.to_be_bytes());
    out[rec + 12..rec + 16].copy_from_slice(&(table.len() as u32).to_be_bytes());
    Some(out)
}

fn mappings(cmap: &[u8], keep: &impl Fn(u32) -> bool) -> Option<Vec<(u32, u32)>> {
    let n = u16_at(cmap, 2)? as usize;
    let mut best: Option<(u8, usize)> = None;
    for i in 0..n {
        let r = 4 + 8 * i;
        let (platform, encoding, off) = (u16_at(cmap, r)?, u16_at(cmap, r + 2)?, u32_at(cmap, r + 4)? as usize);
        let unicode = platform == 0 || (platform == 3 && matches!(encoding, 1 | 10));
        let rank = match u16_at(cmap, off) {
            Some(12) if unicode => 2,
            Some(4) if unicode => 1,
            _ => 0,
        };
        if rank > 0 && best.is_none_or(|(b, _)| rank > b) {
            best = Some((rank, off));
        }
    }
    let (rank, off) = best?;
    let sub = cmap.get(off..)?;
    let mut out = Vec::new();
    if rank == 2 {
        let groups = u32_at(sub, 12)? as usize;
        for i in 0..groups {
            let r = 16 + 12 * i;
            let (start, end, g0) = (u32_at(sub, r)?, u32_at(sub, r + 4)?, u32_at(sub, r + 8)?);
            for c in start..=end.min(0x10ffff) {
                if keep(c) {
                    out.push((c, g0 + (c - start)));
                }
            }
        }
    } else {
        let segs = u16_at(sub, 6)? as usize / 2;
        let (ends, starts, deltas, ranges) = (14, 16 + 2 * segs, 16 + 4 * segs, 16 + 6 * segs);
        for s in 0..segs {
            let (end, start) = (u16_at(sub, ends + 2 * s)? as u32, u16_at(sub, starts + 2 * s)? as u32);
            let (delta, range) = (u16_at(sub, deltas + 2 * s)? as u32, u16_at(sub, ranges + 2 * s)? as usize);
            for c in start..=end {
                if c == 0xffff || !keep(c) {
                    continue;
                }
                let g = if range == 0 {
                    (c + delta) & 0xffff
                } else {
                    match u16_at(sub, ranges + 2 * s + range + 2 * (c - start) as usize)? as u32 {
                        0 => 0,
                        g => (g + delta) & 0xffff,
                    }
                };
                out.push((c, g));
            }
        }
    }
    out.retain(|&(_, g)| g != 0);
    out.sort_unstable();
    out.dedup_by_key(|p| p.0);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn font(segs: &[(u16, u16, u16)]) -> Vec<u8> {
        let mut sub: Vec<u16> = Vec::new();
        let n = segs.len() + 2;
        let mut ends: Vec<u16> = segs.iter().map(|s| s.1).collect();
        let mut starts: Vec<u16> = segs.iter().map(|s| s.0).collect();
        let mut deltas: Vec<u16> = segs.iter().map(|s| s.2.wrapping_sub(s.0)).collect();
        let mut ranges: Vec<u16> = vec![0; segs.len()];
        ends.extend([b'y' as u16, 0xffff]);
        starts.extend([b'x' as u16, 0xffff]);
        deltas.extend([0, 1]);
        ranges.extend([4, 0]);
        sub.extend([4, 0, 0, 2 * n as u16, 0, 0, 0]);
        sub.extend(&ends);
        sub.push(0);
        sub.extend(&starts);
        sub.extend(&deltas);
        sub.extend(&ranges);
        sub.extend([90, 0]);
        let sub: Vec<u8> = sub.iter().flat_map(|v| v.to_be_bytes()).collect();
        let mut cmap = vec![0, 0, 0, 1, 0, 3, 0, 1, 0, 0, 0, 12];
        cmap.extend(sub);
        let mut f = vec![0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
        f.extend(b"cmap");
        f.extend([0; 4]);
        f.extend(28u32.to_be_bytes());
        f.extend((cmap.len() as u32).to_be_bytes());
        f.extend(cmap);
        f
    }

    fn read(f: &[u8]) -> Vec<(u32, u32)> {
        let off = u32_at(f, 12 + 8).unwrap() as usize;
        mappings(&f[off..], &|_| true).unwrap()
    }

    #[test]
    fn only_the_kept_characters_stay_and_keep_their_glyphs() {
        let f = font(&[(b'a' as u16, b'f' as u16, 10), (0x2190, 0x2193, 50), (0x4e00, 0x4e02, 70)]);
        let all = mappings(&f[28..], &|_| true).unwrap();
        assert_eq!(all.len(), 6 + 4 + 3 + 1, "'y' maps to no glyph");
        let narrowed = narrow(&f, ui_char).unwrap();
        let kept = read(&narrowed);
        assert_eq!(kept, all.iter().copied().filter(|&(c, _)| ui_char(c)).collect::<Vec<_>>());
        assert!(kept.contains(&('c' as u32, 12)) && kept.contains(&('x' as u32, 90)) && kept.contains(&(0x2192, 52)));
        assert!(!kept.iter().any(|&(c, _)| c >= 0x4e00), "CJK is not the interface's");
        assert_eq!(&narrowed[28..f.len()], &f[28..]);
        assert_eq!(u32_at(&narrowed, 20).unwrap() % 4, 0);
    }

    #[test]
    fn runs_of_consecutive_glyphs_become_one_group() {
        let f = font(&[(b'A' as u16, b'Z' as u16, 100), (b'0' as u16, b'9' as u16, 300)]);
        let n = narrow(&f, |c| c < 0x80).unwrap();
        let off = u32_at(&n, 20).unwrap() as usize;
        assert_eq!(read(&n).len(), 26 + 10 + 1);
        assert_eq!(u32_at(&n, off + 12 + 12), Some(3), "0-9, A-Z and x");
    }

    #[test]
    fn what_is_not_a_single_font_is_left_alone() {
        assert!(narrow(b"ttcf\0\0\0\0", ui_char).is_none());
        assert!(narrow(&[0, 1, 0, 0, 0, 0], ui_char).is_none(), "no cmap");
        assert!(narrow(&[], ui_char).is_none());
        let mut f = font(&[(b'a' as u16, b'c' as u16, 1)]);
        f.truncate(40);
        assert!(narrow(&f, ui_char).is_none(), "a cut file is refused, not read past its end");
    }
}
