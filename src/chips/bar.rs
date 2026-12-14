use alacritty_terminal::{Term, event::EventListener, grid::Dimensions};

use crate::{
    base::cell::{Cell, Glyphs, pack},
    base::i18n::{Str, tr},
    render::icons,
    base::palette,
    base::rgb::Rgb,
    config::Chip,
    chips::context::Context,
    chips::history::{self, History, Run},
    render::paint::Paint,
    render::soft::{Soft, Target},
    term::view::{self, View},
};

pub const SCALE: f32 = 0.84;

const ALPHA: f32 = 0.8;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dims {
    pub cw: usize,
    pub k: f32,
    pub icon: usize,
    pub icon_gap: usize,
    pub gap: usize,
}

impl Dims {
    pub fn new(px: f32, cw: usize) -> Dims {
        let at = |v: f32| v.round().max(1.0) as usize;
        let icon = 1.05 * px;
        Dims { cw, k: icon / 14.0, icon: at(icon), icon_gap: at(0.45 * px), gap: at(1.1 * px / SCALE) }
    }

    fn width(&self, chars: usize) -> usize {
        self.icon + self.icon_gap + chars * self.cw
    }
}

fn colors() -> [[f32; 3]; Chip::COUNT] {
    [
        palette::unit(palette::RED),
        palette::unit(palette::GREEN),
        palette::unit(palette::CYAN),
        palette::unit(palette::ACCENT),
        palette::unit(Rgb { r: 0xa1, g: 0xa1, b: 0xaa }),
        palette::unit(palette::MAGENTA),
        palette::unit(palette::YELLOW),
        palette::unit(Rgb { r: 0xff, g: 0x8a, b: 0x4c }),
        palette::unit(palette::BLUE),
    ]
}

pub fn color(chip: Chip) -> [f32; 3] {
    colors()[chip as usize]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    pub chip: Chip,
    pub x: usize,
    pub w: usize,
    pub chars: usize,
}

const MIN_CHARS: usize = 8;

pub fn layout(ctx: &Context, chips: &[Chip], d: &Dims, left: usize, right: usize) -> Vec<Slot> {
    let mut shown: Vec<(Chip, usize, usize)> = chips
        .iter()
        .filter_map(|&c| Some((c, ctx.get(c).chars().count(), 0)).filter(|t| t.1 > 0))
        .map(|(c, n, _)| (c, n, n))
        .collect();
    let width = |shown: &[(Chip, usize, usize)]| {
        shown.iter().map(|&(_, _, n)| d.width(n)).sum::<usize>() + shown.len().saturating_sub(1) * d.gap
    };
    let room = right.saturating_sub(left);
    while width(&shown) > room {
        match shown.iter_mut().filter(|t| t.2 > MIN_CHARS).max_by_key(|t| t.2) {
            Some(t) => t.2 -= 1,
            None => {
                shown.pop();
            }
        }
        if shown.is_empty() {
            break;
        }
    }
    let mut x = left;
    shown
        .into_iter()
        .map(|(chip, _, chars)| {
            let w = d.width(chars);
            let slot = Slot { chip, x, w, chars };
            x += w + d.gap;
            slot
        })
        .collect()
}

pub fn paint(soft: &Soft, fb: &mut [u32], ctx: &Context, chips: &[Chip], row: usize, scratch: &mut Vec<u8>) {
    let (_, ch) = soft.cell();
    let (left, _, right) = soft.content_box();
    paint_line(soft, fb, ctx, chips, (soft.row_top(row), ch as usize), (left, right), soft.dim_alpha(), scratch);
}

fn paint_hint(soft: &mut Soft, fb: &mut [u32], (row, col): (usize, usize), cols: usize, cells: &mut Vec<Cell>) {
    let faint = pack(palette::FAINT.r, palette::FAINT.g, palette::FAINT.b, 255);
    cells.clear();
    for c in tr(Str::TypeACommand).chars().take(cols.saturating_sub(col + 1)) {
        let tf = soft.glyph(c, false, false);
        cells.push(Cell { tf, fg: faint, bg: 0 });
    }
    let (cw, _) = soft.cell();
    let (left, _, _) = soft.content_box();
    let (ox, oy) = soft.origin();
    soft.paint_cells_at(fb, ox + left + (col + 1) * cw as usize, oy + soft.row_top(row), cells);
}

#[allow(clippy::too_many_arguments)]
pub fn paint_line(soft: &Soft, fb: &mut [u32], ctx: &Context, chips: &[Chip], (wy, ch): (usize, usize), (left, right): (usize, usize), fade: f32, scratch: &mut Vec<u8>) {
    let (w, h) = soft.fb_size();
    let (ox, oy) = soft.origin();
    if fb.len() < w * h || ch < 8 {
        return;
    }
    let small = soft.small(SCALE);
    let d = Dims::new(small.px, small.cell_w as usize);
    let cy = wy as f32 + ch as f32 / 2.0;
    for slot in layout(ctx, chips, &d, left, right) {
        let color = color(slot.chip);
        let mut p = Paint { fb: &mut *fb, w, h, ox: ox as i32, oy: oy as i32, fade: fade * ALPHA };
        icons::chip(&mut p, slot.chip, slot.x as f32 + d.icon as f32 / 2.0, cy, d.k, color);

        let fg = pack((color[0] * 255.0) as u8, (color[1] * 255.0) as u8, (color[2] * 255.0) as u8, (255.0 * ALPHA * fade) as u8);
        let text = ctx.get(slot.chip);
        let cut = text.chars().count() > slot.chars;
        let chars = text.chars().take(slot.chars).enumerate().map(|(i, c)| if cut && i + 1 == slot.chars { '\u{2026}' } else { c });
        soft.paint_text(fb, ox + slot.x + d.icon + d.icon_gap, oy + cy.round() as usize, chars, fg, false, &small, scratch);
    }
}

fn run_width(soft: &Soft, run: &Run) -> usize {
    let m = soft.small(RUN_SCALE);
    let cw = m.cell_w as usize;
    let (size, gap, sep) = run_parts(m.px);
    let code_w = if run.status == 0 { 0 } else { gap + digits(run.status) * cw };
    size + code_w + sep + history::duration_text(run.ms).chars().count() * cw
}

const RUN_SCALE: f32 = 0.78;

fn run_parts(px: f32) -> (usize, usize, usize) {
    (px.round().max(8.0) as usize, (px * 0.3).round() as usize, (px * 0.6).round() as usize)
}

fn digits(n: i32) -> usize {
    n.unsigned_abs().checked_ilog10().map_or(1, |l| l as usize + 1) + (n < 0) as usize
}

fn paint_run(soft: &Soft, fb: &mut [u32], run: &Run, (cy, right): (f32, usize), fade: f32, scratch: &mut Vec<u8>) {
    let (w, h) = soft.fb_size();
    let (ox, oy) = soft.origin();
    let m = soft.small(RUN_SCALE);
    let cw = m.cell_w as usize;
    let ok = run.status == 0;
    let (code, time) = (if ok { String::new() } else { run.status.to_string() }, history::duration_text(run.ms));
    let (size, gap, sep) = run_parts(m.px);
    let code_w = if ok { 0 } else { gap + code.chars().count() * cw };
    let x0 = right.saturating_sub(run_width(soft, run));
    let hue = palette::unit(if ok { palette::GREEN } else { palette::RED });
    {
        let mut p = Paint { fb: &mut *fb, w, h, ox: ox as i32, oy: oy as i32, fade };
        let (mx, my, k) = (x0 as f32 + size as f32 / 2.0, cy, size as f32 / 16.0);
        let t = 1.8 * k;
        p.shape(x0 as i32 - 1, (cy - size as f32) as i32, (x0 + size) as i32 + 2, (cy + size as f32) as i32 + 1, hue, 1.0, &|px, py| {
            let (gx, gy) = ((px - mx) / k + 8.0, (py - my) / k + 8.0);
            let d = if ok {
                icons::dist_poly(gx, gy, &[(3.5, 8.5), (6.5, 11.5), (12.5, 4.5)], false)
            } else {
                icons::dist_poly(gx, gy, &[(4.0, 4.0), (12.0, 12.0)], false).min(icons::dist_poly(gx, gy, &[(12.0, 4.0), (4.0, 12.0)], false))
            };
            (t / 2.0 + 0.5 - d * k).clamp(0.0, 1.0)
        });
    }
    let hue8 = |c: Rgb| pack(c.r, c.g, c.b, (255.0 * fade) as u8);
    let cyi = oy + cy.round() as usize;
    let mut x = ox + x0 + size;
    if !ok {
        soft.paint_text(fb, x + gap, cyi, code.chars(), hue8(palette::RED), false, &m, scratch);
        x += code_w;
    }
    soft.paint_text(fb, x + sep, cyi, time.chars(), hue8(palette::FAINT), false, &m, scratch);
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Show {
    Chips,
    Run,
    Hint,
}

#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    row: usize,
    n: u32,
    rev: u32,
    show: Show,
}

impl Drawn {
    fn line(&self) -> usize {
        match self.show {
            Show::Chips | Show::Hint => self.row,
            Show::Run => self.row + 1,
        }
    }
}

#[derive(Default)]
pub struct Chips {
    last: Vec<Drawn>,
    now: Vec<Drawn>,
    rows: Vec<(usize, u32)>,
    scratch: Vec<u8>,
    cells: Vec<Cell>,
    used: Vec<usize>,
    cols: usize,
}

impl Chips {
    pub fn block_of(&self, y: usize) -> Option<usize> {
        self.rows.iter().rev().find(|&&(row, _)| row <= y).map(|&(row, _)| row)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn frame<L: EventListener>(
        &mut self,
        on: bool,
        changed: bool,
        history: &History,
        term: &mut Term<L>,
        view: &mut View,
        soft: &mut Soft,
        fb: &mut [u32],
        (w, h): (usize, usize),
        focused: bool,
        hover: Option<usize>,
    ) {
        self.now.clear();
        let fold = view::fold(term, true);
        if on {
            view::prompt_rows(term, &fold, &mut self.rows);
            if self.rows.is_empty()
                && let (Some(row), Some(latest)) = (view::live_prompt(term).and_then(|l| fold.row(l)), history.latest())
            {
                self.rows.push((row, latest.n));
            }
            let live = history.latest().filter(|_| !history.running()).map(|r| r.n);
            let hovered = hover.and_then(|y| self.block_of(y));
            for &(row, n) in &self.rows {
                let Some(rec) = history.get(n) else { continue };
                let show = if Some(n) == live {
                    Show::Chips
                } else if rec.run.is_some_and(|r| (r.status != 0 && r.status != 130) || hovered == Some(row)) && row + 1 < fold.split {
                    Show::Run
                } else {
                    continue;
                };
                self.now.push(Drawn { row, n, rev: rec.rev, show });
            }
            let cursor = term.grid().cursor.point;
            if fold.chips && view::input_empty(term)
                && let Some(row) = fold.row(cursor.line.0)
            {
                self.now.push(Drawn { row, n: cursor.column.0 as u32, rev: 0, show: Show::Hint });
            }
        }
        for d in &self.last {
            if changed || !self.now.contains(d) {
                view.invalidate_row(d.line());
            }
        }
        for d in &self.now {
            if changed || !self.last.contains(d) {
                view.invalidate_row(d.line());
            }
        }
        std::mem::swap(&mut self.last, &mut self.now);
        view.build_folded(term, focused, fold, &mut Target { soft: &mut *soft, fb: &mut *fb, w, h });
        self.used.clear();
        self.used.extend(self.last.iter().map(|d| match d.show {
            Show::Run => fold.line(d.line()).map_or(0, |l| used_cols(term, l)),
            _ => 0,
        }));
        self.cols = term.columns();
    }

    pub fn paint(&mut self, history: &History, chips: &[Chip], view: &View, soft: &mut Soft, fb: &mut [u32], (w, h): (usize, usize)) {
        view.put(&mut Target { soft: &mut *soft, fb: &mut *fb, w, h });
        let (ch, cw) = (soft.cell().1 as usize, soft.cell().0 as usize);
        let (left, _, right) = soft.content_box();
        for (d, &used) in self.last.iter().zip(&self.used) {
            if !soft.row_repainted(d.line()) {
                continue;
            }
            if d.show == Show::Hint {
                paint_hint(soft, fb, (d.row, d.n as usize), self.cols, &mut self.cells);
                continue;
            }
            let Some(rec) = history.get(d.n) else { continue };
            match (d.show, rec.run) {
                (Show::Chips, _) => paint(soft, fb, &rec.ctx, chips, d.row, &mut self.scratch),
                (Show::Run, Some(run)) => {
                    let used = left + cw * used;
                    let gap = cw * 2;
                    if right >= used + gap + run_width(soft, &run) {
                        let cy = soft.row_top(d.line()) as f32 + ch as f32 / 2.0;
                        paint_run(soft, fb, &run, (cy, right), soft.dim_alpha(), &mut self.scratch);
                    }
                }
                _ => {}
            }
        }
    }
}

fn used_cols<L: EventListener>(term: &Term<L>, line: i32) -> usize {
    use alacritty_terminal::index::{Column, Line};
    let grid = term.grid();
    let line = Line(line);
    let cols = term.columns();
    (0..cols).rev().find(|&c| !matches!(grid[line][Column(c)].c, ' ' | '\0')).map_or(0, |c| c + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    const D: Dims = Dims { cw: 9, k: 1.0, icon: 14, icon_gap: 6, gap: 8 };

    fn ctx(texts: &[(Chip, &str)]) -> Context {
        let mut c = Context::default();
        for (chip, t) in texts {
            c.text[*chip as usize] = t.to_string();
        }
        c
    }

    #[test]
    fn chips_without_text_are_skipped_and_the_order_is_the_lists() {
        let c = ctx(&[(Chip::Time, "03:48 pm"), (Chip::Dir, "~/Desktop"), (Chip::Branch, "main")]);
        let slots = layout(&c, &[Chip::Dir, Chip::Kube, Chip::Time, Chip::Branch], &D, 20, 2000);
        assert_eq!(slots.iter().map(|s| s.chip).collect::<Vec<_>>(), [Chip::Dir, Chip::Time, Chip::Branch]);
        assert_eq!(slots[0].x, 20);
        assert_eq!(slots[0].w, 14 + 6 + 9 * 9);
        assert_eq!(slots[1].x, slots[0].x + slots[0].w + 8);
    }

    #[test]
    fn a_crowded_bar_cuts_the_longest_texts_before_dropping_chips() {
        let long = "x".repeat(30);
        let c = ctx(&[(Chip::Time, "03:48 pm"), (Chip::Dir, &long), (Chip::Branch, "main")]);
        let wide = layout(&c, &Chip::ALL, &D, 20, 2000);
        assert!(wide.iter().all(|s| s.chars == if s.chip == Chip::Dir { 30 } else { c.get(s.chip).chars().count() }));
        let end = |v: &[Slot]| v.last().map(|s| s.x + s.w).unwrap();
        let tight = layout(&c, &Chip::ALL, &D, 20, end(&wide) - 40);
        assert_eq!(tight.len(), 3);
        assert!(end(&tight) <= end(&wide) - 40);
        assert_eq!(tight.iter().find(|s| s.chip == Chip::Dir).unwrap().chars, 30 - 5);
        assert_eq!(tight.iter().find(|s| s.chip == Chip::Branch).unwrap().chars, 4, "short texts are never cut");
    }

    #[test]
    fn when_cutting_is_not_enough_the_last_chips_are_dropped() {
        let c = ctx(&[(Chip::Time, "03:48 pm"), (Chip::Dir, "~/Desktop"), (Chip::Branch, "main")]);
        let all = layout(&c, &Chip::ALL, &D, 20, 2000);
        let two = layout(&c, &Chip::ALL, &D, 20, all[1].x + all[1].w);
        assert_eq!(two.iter().map(|s| s.chip).collect::<Vec<_>>(), [Chip::Time, Chip::Dir]);
        assert!(layout(&c, &Chip::ALL, &D, 20, 30).is_empty());
        assert!(layout(&Context::default(), &Chip::ALL, &D, 20, 2000).is_empty());
    }

    #[test]
    fn chips_follow_the_reference_s_proportions() {
        let d = Dims::new(14.0 * SCALE, 7);
        assert_eq!((d.icon, d.icon_gap, d.gap), (12, 5, 15));
        assert!((d.k * 14.0 - 1.05 * 14.0 * SCALE).abs() < 1e-3, "the icon is drawn at its own size");
        let large = Dims::new(20.0 * SCALE, 10);
        assert!(large.icon > d.icon && large.gap > d.gap && large.icon_gap >= d.icon_gap);
        assert_eq!(d.width(4), 12 + 5 + 4 * 7);
    }

    #[test]
    fn an_icon_shrinks_with_the_scale_and_stays_in_its_box() {
        for chip in Chip::ALL {
            let ink = |k: f32| {
                let (w, h) = (40usize, 40usize);
                let mut fb = vec![0u32; w * h];
                icons::chip(&mut Paint { fb: &mut fb, w, h, ox: 0, oy: 0, fade: 1.0 }, chip, 20.0, 20.0, k, [1.0, 1.0, 1.0]);
                let lit: Vec<usize> = (0..w * h).filter(|&i| fb[i] >> 24 != 0).collect();
                let (lo, hi) = lit.iter().fold((99i32, 0i32), |(lo, hi), &i| (lo.min((i % w) as i32), hi.max((i % w) as i32)));
                (lit.len(), hi - lo)
            };
            let (n1, w1) = ink(1.0);
            let (n8, w8) = ink(0.9);
            assert!(n8 < n1 && n8 > 8, "{chip:?}: {n8} pixels at 0.9, {n1} at 1.0");
            assert!(w8 <= w1, "{chip:?} is not narrower: {w8} vs {w1}");
        }
    }
}
