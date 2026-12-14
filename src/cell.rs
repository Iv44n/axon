//! The cell format every renderer reads, and the tile contract between the grid and the glyphs.

/// Special tiles; glyph tiles start at `T_FIRST_GLYPH`, so tile 0 is never a real glyph.
pub const T_BLANK: u32 = 0;
pub const T_BEAM: u32 = 1;
pub const T_BAR: u32 = 2;
pub const T_BOX: u32 = 3;
pub const T_UNDER: u32 = 4;
pub const T_STRIKE: u32 = 5;
pub const T_FIRST_GLYPH: u32 = 6;
/// The tile index lives in the low 16 bits of `Cell::tf`.
pub const MAX_TILES: u32 = 1 << 16;

// Flags in the high 16 bits of `Cell::tf`; the renderer draws them (shader.wgsl, soft.rs).
pub const F_UNDER: u32 = 1 << 16;
pub const F_STRIKE: u32 = 1 << 17;
/// Cursor shape: a 2-bit field at bits 18-19.
pub const F_BEAM: u32 = 1 << 18;
pub const F_BAR: u32 = 2 << 18;
pub const F_BOX: u32 = 3 << 18;

/// One terminal cell as a renderer reads it. A cell buffer is a flat array indexed by
/// `row * cols + col`: the position is the index, so it is not stored.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cell {
    /// Tile in the low 16 bits, `F_*` flags above.
    pub tf: u32,
    /// Packed RGBA (`pack`).
    pub fg: u32,
    pub bg: u32,
}

impl Cell {
    /// Nothing to draw: blank tile, no flags, transparent background.
    pub const BLANK: Cell = Cell { tf: 0, fg: 0, bg: 0 };
}

pub fn pack(r: u8, g: u8, b: u8, a: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16 | (a as u32) << 24
}

/// What the grid builder needs from a renderer: the tile of a glyph (the right half of a wide
/// glyph is the next tile).
pub trait Glyphs {
    fn glyph(&mut self, c: char, bold: bool, wide: bool) -> u32;
}

/// What the grid builder needs from a renderer, besides the glyph tiles.
pub trait Backend: Glyphs {
    /// Starts a frame for a `rows` x `cols` grid whose lines are laid out as `fold` says. Returns true when every
    /// row has to be written: first frame, the grid size changed, or the glyph tiles were reassigned.
    fn begin_frame(&mut self, rows: usize, cols: usize, fold: &Fold) -> bool;
    /// Receives `count` consecutive rows starting at `first`: `count * cols` cells, row-major.
    fn put_rows(&mut self, first: usize, count: usize, cells: &[Cell]);
    /// Whether it draws the composer apart (`Fold`); one that does not gets the rows as the terminal has them.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn docks(&self) -> bool {
        false
    }
}

/// How the terminal's lines are laid on a pane's rows (ADR 0037). The composer, the prompt being typed at (from its
/// reserved line, where the chips go) or else the line the cursor is on, and whatever is below either, takes the
/// last rows, which the backend draws apart below a hairline; the lines above it end on the row right over it. So
/// the prompt sits at the bottom from the first one on and what commands print rises above it, as the reference's
/// composer and blocks; scrolled back, the rows above scroll and the composer stays. A cleared screen shows nothing
/// above the prompt (the cleared lines are the history, shown when scrolled to). The alternate screen (a
/// full-screen program) and a backend without a composer get the rows as the terminal has them (`flat`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fold {
    /// Rows of the pane.
    pub rows: usize,
    /// The composer's first row; `rows` when there is no composer.
    pub split: usize,
    /// The line on row 0 (history lines are negative): the rows above `split` show `top + row`.
    pub top: i32,
    /// Lines above this one are shown blank: the first line in view (`-display_offset`).
    pub floor: i32,
    /// The composer's first line: the rows from `split` on show `live + row - split`.
    pub live: i32,
    /// The composer starts with the prompt's reserved line (the chips' row).
    pub chips: bool,
}

impl Fold {
    /// The rows as the terminal has them, scrolled back `offset` lines.
    pub fn flat(rows: usize, offset: usize) -> Fold {
        let top = -(offset as i32);
        Fold { rows, split: rows, top, floor: top, live: rows as i32, chips: false }
    }

    /// There is a composer.
    pub fn docked(&self) -> bool {
        self.split < self.rows
    }

    /// The line row `row` shows; None for a blank row (above the first line in view, or past the last row).
    pub fn line(&self, row: usize) -> Option<i32> {
        if row >= self.rows {
            None
        } else if row >= self.split {
            Some(self.live + (row - self.split) as i32)
        } else {
            let l = self.top + row as i32;
            (l >= self.floor).then_some(l)
        }
    }

    /// The row line `line` is shown on, if it is shown.
    pub fn row(&self, line: i32) -> Option<usize> {
        if self.docked() && line >= self.live {
            let r = self.split as i64 + (line - self.live) as i64;
            return (r < self.rows as i64).then_some(r as usize);
        }
        let r = line as i64 - self.top as i64;
        (line >= self.floor && r >= 0 && r < self.split as i64).then_some(r as usize)
    }
}
