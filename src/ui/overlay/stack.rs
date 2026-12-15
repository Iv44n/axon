use super::*;

pub const TOAST: u32 = u32::MAX;

pub(super) struct Slot {
    pub(super) tag: u32,
    pub(super) o: Box<dyn Overlay>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Extent {
    Nothing,
    Window,
    Part(Rect),
}

impl Extent {
    pub fn to_restore(self, now: Extent) -> Option<Extent> {
        match (self, now) {
            (Extent::Nothing, Extent::Nothing | Extent::Part(_)) => None,
            (Extent::Window, _) | (_, Extent::Window) => Some(Extent::Window),
            (Extent::Part(a), Extent::Nothing) => Some(Extent::Part(a)),
            (Extent::Part((ax, ay, aw, ah)), Extent::Part((bx, by, bw, bh))) => {
                let (x, y) = (ax.min(bx), ay.min(by));
                Some(Extent::Part((x, y, (ax + aw).max(bx + bw) - x, (ay + ah).max(by + bh) - y)))
            }
        }
    }
}

#[derive(Default)]
pub struct Stack {
    pub(super) slots: Vec<Slot>,
    pub(super) toast: Option<Toast>,
    pub(super) text: Option<Text>,
}

impl Stack {
    pub fn open(&mut self, tag: u32, o: Box<dyn Overlay>) {
        self.slots.retain(|s| s.tag != tag);
        self.slots.push(Slot { tag, o });
        self.text.get_or_insert_with(Text::load);
    }

    pub fn close(&mut self, tag: u32) -> bool {
        let n = self.slots.len();
        self.slots.retain(|s| s.tag != tag);
        self.trim();
        n != self.slots.len()
    }

    pub fn has(&self, tag: u32) -> bool {
        self.slots.iter().any(|s| s.tag == tag)
    }

    pub fn top(&self) -> Option<u32> {
        self.slots.last().map(|s| s.tag)
    }

    pub fn with<T: Any>(&mut self, tag: u32) -> Option<&mut T> {
        self.slots.iter_mut().find(|s| s.tag == tag)?.o.as_any_mut()?.downcast_mut::<T>()
    }

    pub fn is_open(&self) -> bool {
        !self.slots.is_empty()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty() && self.toast.is_none()
    }

    pub fn toast(&mut self, msg: &str, action: Option<&str>, id: u32, now: Instant) {
        self.toast = Some(Toast::new(msg, action, id, now));
        self.text.get_or_insert_with(Text::load);
    }

    pub(super) fn trim(&mut self) {
        if self.is_empty() {
            self.text = None;
        }
    }

    pub(super) fn apply(&mut self, out: Out, tag: u32, clip: Option<&mut dyn Clipboard>, g: Geo) -> Reply {
        let mut r = Reply { taken: true, ..Reply::default() };
        match out {
            Out::None => {}
            Out::Redraw => r.redraw = true,
            Out::Close => {
                self.close(tag);
                r.closed = true;
            }
            Out::Run(id) => {
                self.close(tag);
                (r.closed, r.ran) = (true, Some(Ran { tag, id }));
            }
            Out::Act(id) => (r.redraw, r.ran) = (true, Some(Ran { tag, id })),
            Out::Copy(text) => {
                if let Some(c) = clip {
                    c.set(&text);
                }
                r.redraw = true;
            }
            Out::Paste => {
                let text = clip.and_then(|c| c.get());
                let Stack { slots, text: font, .. } = self;
                if let (Some(text), Some(font), Some(top)) = (text, font.as_ref(), slots.last_mut()) {
                    let out = top.o.paste(&text, &Cx { g, text: font });
                    if out == Out::Redraw {
                        r.redraw = true;
                    } else if let Out::Run(id) = out {
                        self.close(tag);
                        (r.closed, r.ran) = (true, Some(Ran { tag, id }));
                    } else if out == Out::Close {
                        self.close(tag);
                        r.closed = true;
                    }
                }
            }
        }
        self.trim();
        r
    }

    pub fn key(&mut self, k: &Key, g: Geo, clip: &mut dyn Clipboard) -> Reply {
        let Stack { slots, text, .. } = self;
        let (Some(font), Some(top)) = (text.as_ref(), slots.last_mut()) else { return Reply::default() };
        let tag = top.tag;
        let out = if k.sym == crate::term::input::sym::ESCAPE && !top.o.handles_escape() { Out::Close } else { top.o.key(k, &Cx { g, text: font }) };
        self.apply(out, tag, Some(clip), g)
    }

    pub fn pointer(&mut self, x: f32, y: f32, g: Geo) -> Reply {
        let Stack { slots, text, toast } = self;
        let Some(font) = text.as_ref() else { return Reply::default() };
        let cx = Cx { g, text: font };
        let mut r = Reply::default();
        if let Some(t) = toast.as_mut() {
            let (on, changed) = t.hover(x, y, &cx);
            r.redraw |= changed;
            if on {
                r.taken = true;
                r.cursor = Some(if t.on_action(x, y, &cx) { Cursor::Pointer } else { Cursor::Default });
                return r;
            }
        }
        let Some(top) = slots.last_mut() else { return r };
        let tag = top.tag;
        let out = top.o.pointer(x, y, &cx);
        let cursor = top.o.cursor(x, y, &cx);
        let mut a = self.apply(out, tag, None, g);
        a.redraw |= r.redraw;
        a.cursor = Some(cursor);
        a
    }

    pub fn on_toast(&self, x: f32, y: f32, g: Geo) -> bool {
        match (&self.toast, &self.text) {
            (Some(t), Some(font)) => t.contains(x, y, &Cx { g, text: font }),
            _ => false,
        }
    }

    pub fn button(&mut self, c: Click, g: Geo) -> Reply {
        let Stack { slots, text, toast } = self;
        let Some(font) = text.as_ref() else { return Reply::default() };
        let cx = Cx { g, text: font };
        if let Some(t) = toast.as_mut().filter(|t| t.contains(c.x, c.y, &cx)) {
            let run = t.click(c, &cx);
            let mut r = Reply { taken: true, redraw: true, ..Reply::default() };
            if let Some(id) = run {
                *toast = None;
                (r.closed, r.ran) = (true, Some(Ran { tag: TOAST, id }));
                self.trim();
            }
            return r;
        }
        let Some(top) = slots.last_mut() else { return Reply::default() };
        let tag = top.tag;
        if !top.o.contains(c.x, c.y, &cx) {
            if c.pressed {
                self.close(tag);
                return Reply { taken: true, closed: true, ..Reply::default() };
            }
            return Reply { taken: true, ..Reply::default() };
        }
        let out = top.o.button(c, &cx);
        self.apply(out, tag, None, g)
    }

    pub fn scroll(&mut self, dy: f32, x: f32, y: f32, g: Geo) -> Reply {
        let Stack { slots, text, .. } = self;
        let (Some(font), Some(top)) = (text.as_ref(), slots.last_mut()) else { return Reply::default() };
        let tag = top.tag;
        let cx = Cx { g, text: font };
        let out = if top.o.contains(x, y, &cx) { top.o.scroll(dy, x, y, &cx) } else { Out::None };
        self.apply(out, tag, None, g)
    }

    #[cfg(test)]
    pub fn draw(&mut self, fb: &mut [u32], size: (usize, usize), origin: (usize, usize), g: Geo, now: Instant) -> bool {
        self.draw_with(fb, size, origin, g, now, &mut NoGrid)
    }

    pub fn draw_with(&mut self, fb: &mut [u32], (w, h): (usize, usize), (ox, oy): (usize, usize), g: Geo, now: Instant, grid: &mut dyn Grid) -> bool {
        let Stack { slots, text, toast } = self;
        let Some(font) = text.as_ref() else { return false };
        if fb.len() < w * h {
            return false;
        }
        let mut animating = false;
        let mut p = Paint { fb, w, h, ox: ox as i32, oy: oy as i32, fade: 1.0 };
        let cx = Cx { g, text: font };
        for s in slots.iter_mut() {
            animating |= s.o.step(now);
            s.o.draw(&mut p, &cx);
            s.o.draw_grid(&mut p, grid, &cx);
            p.fade = 1.0;
        }
        if let Some(t) = toast.as_ref() {
            animating |= t.animating(now);
            t.paint(&mut p, &cx, now);
        }
        animating
    }

    pub fn extent(&self, g: Geo) -> Extent {
        if self.is_open() {
            return Extent::Window;
        }
        match (&self.toast, &self.text) {
            (Some(t), Some(font)) => Extent::Part(t.extent(&Cx { g, text: font })),
            _ => Extent::Nothing,
        }
    }

    pub fn deadline(&self, now: Instant) -> Option<Instant> {
        self.toast.as_ref().map(|t| t.deadline(now))
    }

    pub fn tick(&mut self, now: Instant) -> Tick {
        match &self.toast {
            Some(t) if t.gone(now) => {
                self.toast = None;
                self.trim();
                Tick::Gone
            }
            Some(t) if t.animating(now) => Tick::Repaint,
            _ => Tick::Rest,
        }
    }
}
