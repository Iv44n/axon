pub const T_BLANK: u32 = 0;
pub const T_BEAM: u32 = 1;
pub const T_BAR: u32 = 2;
pub const T_BOX: u32 = 3;
pub const T_UNDER: u32 = 4;
pub const T_STRIKE: u32 = 5;
pub const T_FIRST_GLYPH: u32 = 6;
pub const MAX_TILES: u32 = 1 << 16;

pub const F_UNDER: u32 = 1 << 16;
pub const F_STRIKE: u32 = 1 << 17;
pub const F_BEAM: u32 = 1 << 18;
pub const F_BAR: u32 = 2 << 18;
pub const F_BOX: u32 = 3 << 18;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Cell {
    pub tf: u32,
    pub fg: u32,
    pub bg: u32,
}

impl Cell {
    pub const BLANK: Cell = Cell { tf: 0, fg: 0, bg: 0 };
}

pub fn pack(r: u8, g: u8, b: u8, a: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16 | (a as u32) << 24
}

pub trait Glyphs {
    fn glyph(&mut self, c: char, bold: bool, wide: bool) -> u32;
}

pub trait Backend: Glyphs {
    fn begin_frame(&mut self, rows: usize, cols: usize, fold: &Fold) -> bool;
    fn put_rows(&mut self, first: usize, count: usize, cells: &[Cell]);
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    fn docks(&self) -> bool {
        false
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fold {
    pub rows: usize,
    pub split: usize,
    pub top: i32,
    pub floor: i32,
    pub live: i32,
    pub chips: bool,
}

impl Fold {
    pub fn flat(rows: usize, offset: usize) -> Fold {
        let top = -(offset as i32);
        Fold { rows, split: rows, top, floor: top, live: rows as i32, chips: false }
    }

    pub fn docked(&self) -> bool {
        self.split < self.rows
    }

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

    pub fn row(&self, line: i32) -> Option<usize> {
        if self.docked() && line >= self.live {
            let r = self.split as i64 + (line - self.live) as i64;
            return (r < self.rows as i64).then_some(r as usize);
        }
        let r = line as i64 - self.top as i64;
        (line >= self.floor && r >= 0 && r < self.split as i64).then_some(r as usize)
    }
}
