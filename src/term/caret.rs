use alacritty_terminal::{
    Term,
    event::EventListener,
    grid::{Dimensions, GridCell},
    index::{Column, Line, Point},
    term::{TermMode, cell::Flags},
    vte::ansi::{Color, NamedColor},
};

use crate::{term::input, term::view};

fn ghost(c: &alacritty_terminal::term::cell::Cell) -> bool {
    c.flags.contains(Flags::DIM)
        || match c.fg {
            Color::Named(NamedColor::BrightBlack) | Color::Indexed(8) => true,
            Color::Spec(rgb) => rgb.r == rgb.g && rgb.g == rgb.b && rgb.r < 0x90,
            _ => false,
        }
}

fn spacer(c: &alacritty_terminal::term::cell::Cell) -> bool {
    c.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)
}

fn between<L: EventListener>(term: &Term<L>, a: Point, b: Point) -> i32 {
    let (grid, cols) = (term.grid(), term.columns());
    let mut n = 0;
    for line in a.line.0..=b.line.0 {
        let lo = if line == a.line.0 { a.column.0 } else { 0 };
        let hi = if line == b.line.0 { b.column.0 } else { cols };
        n += (lo..hi).filter(|&c| !spacer(&grid[Line(line)][Column(c)])).count() as i32;
    }
    n
}

fn start_of<L: EventListener>(term: &Term<L>) -> Point {
    let (grid, cols) = (term.grid(), term.columns());
    if let Some(end) = view::prompt_end(term) {
        return if end.column.0 + 1 >= cols { Point::new(Line(end.line.0 + 1), Column(0)) } else { Point::new(end.line, Column(end.column.0 + 1)) };
    }
    let first = -(grid.history_size() as i32);
    let mut line = grid.cursor.point.line.0;
    while line > first && grid[Line(line - 1)][Column(cols - 1)].flags.contains(Flags::WRAPLINE) {
        line -= 1;
    }
    Point::new(Line(line), Column(0))
}

pub fn steps<L: EventListener>(term: &Term<L>, to: Point) -> Option<i32> {
    if term.mode().contains(TermMode::ALT_SCREEN) {
        return None;
    }
    let (grid, cols) = (term.grid(), term.columns());
    let start = start_of(term);
    let cursor = grid.cursor.point;
    if cursor < start {
        return None;
    }
    let mut last = cursor.line.0;
    while last + 1 < term.screen_lines() as i32 && grid[Line(last)][Column(cols - 1)].flags.contains(Flags::WRAPLINE) {
        last += 1;
    }
    let row = &grid[Line(last)];
    let mut stop = (0..cols).rev().find(|&c| !(row[Column(c)].is_empty() || ghost(&row[Column(c)]))).map_or(0, |c| c + 1);
    if last == cursor.line.0 {
        stop = stop.max(cursor.column.0);
    }
    let finish = Point::new(Line(last), Column(stop.max(if last == start.line.0 { start.column.0 } else { 0 })));
    if to.line.0 < start.line.0 || to.line.0 > last {
        return None;
    }
    let mut to = to;
    if spacer(&grid[to.line][to.column]) && to.column.0 > 0 {
        to.column = Column(to.column.0 - 1);
    }
    let to = to.max(start).min(finish);
    Some(if to >= cursor { between(term, cursor, to) } else { -between(term, to, cursor) })
}

pub fn keys<L: EventListener>(term: &Term<L>, to: Point) -> Option<Vec<u8>> {
    let n = steps(term, to).filter(|&n| n != 0)?;
    let arrow = input::arrow(n > 0, *term.mode());
    Some(arrow.repeat(n.unsigned_abs() as usize))
}

#[cfg(test)]
mod tests {
    use super::*;
    use alacritty_terminal::{
        event::VoidListener,
        term::Config,
        vte::ansi::{Processor, StdSyncHandler},
    };

    use crate::term::session::Size;

    const MARK: &str = "\x1b[8m \x1b[0m";

    fn term(text: &str) -> Term<VoidListener> {
        let mut t = Term::new(Config::default(), &Size { cols: 20, rows: 8 }, VoidListener);
        Processor::<StdSyncHandler>::new().advance(&mut t, text.as_bytes());
        t
    }

    fn typed(text: &str) -> Term<VoidListener> {
        term(&format!("out\r\n{MARK}\r\n$ {MARK}{text}"))
    }

    fn at(line: i32, col: usize) -> Point {
        Point::new(Line(line), Column(col))
    }

    #[test]
    fn a_click_inside_the_text_moves_the_cursor_there_one_arrow_per_character() {
        let t = typed("echo hello");
        assert_eq!(t.grid().cursor.point, at(2, 13));
        assert_eq!(steps(&t, at(2, 5)), Some(-8), "column 5 is the third character, the `h`");
        assert_eq!(steps(&t, at(2, 3)), Some(-10), "the first character");
        assert_eq!(steps(&t, at(2, 12)), Some(-1));
    }

    #[test]
    fn a_click_past_the_end_stays_and_one_before_the_start_goes_to_the_start() {
        let t = typed("echo hello");
        assert_eq!(steps(&t, at(2, 19)), Some(0), "to the right of the text: it is at its end already");
        assert_eq!(steps(&t, at(2, 0)), Some(-10), "on the prompt: to where the text starts");
        assert_eq!(steps(&t, at(2, 2)), Some(-10), "on the marker");
    }

    #[test]
    fn what_is_not_the_line_being_typed_is_left_alone() {
        let t = typed("echo hello");
        assert_eq!(steps(&t, at(0, 1)), None, "output above");
        assert_eq!(steps(&t, at(1, 0)), None, "the chips' row");
        assert_eq!(steps(&t, at(3, 0)), None, "below the line");
        assert_eq!(steps(&term("out\r\n$ echo hello"), at(0, 1)), None);
        assert_eq!(steps(&term(&format!("\x1b[?1049h{MARK}\r\n$ {MARK}ls")), at(1, 4)), None);
        assert_eq!(steps(&term(&format!("{MARK}\r\n$ {MARK}ls\r\nresult")), at(1, 4)), None);
    }

    #[test]
    fn without_the_hooks_marker_the_line_is_the_cursors_row_and_the_rows_that_wrap_into_it() {
        let t = term("out\r\n$ echo hello");
        assert_eq!(t.grid().cursor.point, at(1, 12));
        assert_eq!(steps(&t, at(1, 4)), Some(-8));
        assert_eq!(steps(&t, at(1, 19)), Some(0));
        assert_eq!(steps(&t, at(0, 1)), None, "the output above");
        assert_eq!(steps(&t, at(2, 0)), None, "below");
        let t = term(&format!("out\r\n$ {}", "x".repeat(30)));
        assert_eq!(t.grid().cursor.point, at(2, 12));
        assert_eq!(steps(&t, at(1, 2)), Some(-30));
        assert_eq!(steps(&t, at(0, 1)), None);
    }

    #[test]
    fn a_cursor_in_the_middle_moves_either_way() {
        let t = typed("echo hello\x1b[4D");
        assert_eq!(t.grid().cursor.point, at(2, 9));
        assert_eq!(steps(&t, at(2, 4)), Some(-5));
        assert_eq!(steps(&t, at(2, 12)), Some(3));
        assert_eq!(steps(&t, at(2, 19)), Some(4), "past the end: to the end");
        assert_eq!(steps(&t, at(2, 9)), Some(0));
        assert_eq!(keys(&t, at(2, 9)), None, "nothing to press");
    }

    #[test]
    fn a_command_that_wrapped_is_one_line() {
        let text: String = ('a'..='z').chain('A'..='D').collect();
        let t = typed(&text);
        assert_eq!(t.grid().cursor.point, at(3, 13));
        assert_eq!(steps(&t, at(2, 3)), Some(-30), "the first character, a row up");
        assert_eq!(steps(&t, at(2, 10)), Some(-23));
        assert_eq!(steps(&t, at(3, 2)), Some(-11), "on the second row");
        assert_eq!(steps(&t, at(3, 19)), Some(0), "past the end of the last row");
        assert_eq!(steps(&t, at(4, 0)), None, "below the last row");
    }

    #[test]
    fn a_wide_character_counts_once_and_its_second_half_is_it() {
        let t = typed("日本語");
        assert_eq!(t.grid().cursor.point, at(2, 9));
        assert_eq!(steps(&t, at(2, 3)), Some(-3));
        assert_eq!(steps(&t, at(2, 4)), Some(-3), "the second half of the first character");
        assert_eq!(steps(&t, at(2, 5)), Some(-2));
        assert_eq!(steps(&t, at(2, 8)), Some(-1));
    }

    #[test]
    fn a_suggestion_after_the_cursor_is_not_part_of_the_text() {
        let t = typed("ls\x1b[90m -la\x1b[0m\x1b[4D");
        assert_eq!(t.grid().cursor.point, at(2, 5));
        assert_eq!(steps(&t, at(2, 8)), Some(0), "clicking on the suggestion must not press Right (it would accept it)");
        assert_eq!(steps(&t, at(2, 3)), Some(-2));
        for style in ["\x1b[38;2;85;85;85m", "\x1b[2m"] {
            let t = typed(&format!("ls{style} -la\x1b[0m\x1b[4D"));
            assert_eq!(steps(&t, at(2, 8)), Some(0), "{style:?}");
        }
        assert_eq!(steps(&typed("ls "), at(2, 12)), Some(0));
    }

    #[test]
    fn the_keys_are_the_arrows_the_program_asked_for() {
        let t = typed("echo hello");
        assert_eq!(keys(&t, at(2, 11)), Some(b"\x1b[D\x1b[D".to_vec()));
        let t = typed("echo hello\x1b[4D");
        assert_eq!(keys(&t, at(2, 11)), Some(b"\x1b[C\x1b[C".to_vec()));
        let t = typed("echo hello\x1b[?1h");
        assert_eq!(keys(&t, at(2, 12)), Some(b"\x1bOD".to_vec()));
    }
}
