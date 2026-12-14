use std::{
    collections::VecDeque,
    io::{self, IoSlice, IoSliceMut},
    mem::MaybeUninit,
    os::{
        fd::{AsFd, BorrowedFd, OwnedFd},
        unix::net::UnixStream,
    },
    path::PathBuf,
};

use crate::platform::{Event, cursor};
use rustix::{
    event::{PollFd, PollFlags, poll},
    fs::{MemfdFlags, SealFlags, fcntl_add_seals, ftruncate, memfd_create},
    io::pread,
    net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer, SendAncillaryMessage, SendFlags,
        recvmsg, sendmsg,
    },
};

const DISPLAY: u32 = 1;
const ARGB8888: u32 = 0;
const STATE_MAXIMIZED: u32 = 1;
const STATE_FULLSCREEN: u32 = 2;
const STATE_ACTIVATED: u32 = 4;
const STATE_TILED: [u32; 4] = [5, 6, 7, 8];
const MIN_SIZE: (i32, i32) = (320, 200);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    None,
    Display,
    Registry,
    Sync,
    Frame,
    Compositor,
    Shm,
    Pool,
    Region,
    Buffer(u8),
    Surface,
    WmBase,
    XdgSurface,
    Toplevel,
    Seat,
    Pointer,
    Keyboard,
    CursorShapeManager,
    CursorShapeDevice,
    DataDeviceManager,
    DataDevice,
    DataSource,
    BgEffectManager,
    BgEffect,
    KdeBlurManager,
    KdeBlur,
}

const SERVER_ID_BASE: u32 = 0xff00_0000;

struct Offer {
    id: u32,
    mimes: [bool; 3],
}

const TEXT_MIMES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

#[derive(Default)]
struct Globals {
    compositor: (u32, u32),
    shm: (u32, u32),
    wm_base: (u32, u32),
    seat: (u32, u32),
    cursor_shape: (u32, u32),
    data_device_manager: (u32, u32),
    bg_effect: (u32, u32),
    kde_blur: (u32, u32),
}

enum Arg<'a> {
    U(u32),
    I(i32),
    S(&'a str),
    Fd(OwnedFd),
}

struct Slot {
    id: u32,
    px: Option<shm::Pixels>,
    w: usize,
    h: usize,
    busy: bool,
}

impl Slot {
    const EMPTY: Slot = Slot { id: 0, px: None, w: 0, h: 0, busy: false };

    fn allocated(&self) -> bool {
        self.id != 0
    }
}

#[allow(unsafe_code)]
mod shm {
    use std::{io, os::fd::AsFd, ptr::NonNull};

    use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};

    pub struct Pixels {
        ptr: NonNull<u32>,
        len: usize,
    }

    impl Pixels {
        pub fn map(fd: impl AsFd, len: usize) -> io::Result<Pixels> {
            // SAFETY: a new shared mapping, not aliased by anything of ours; unmapped in `drop`.
            let ptr = unsafe { mmap(std::ptr::null_mut(), len * 4, ProtFlags::READ | ProtFlags::WRITE, MapFlags::SHARED, fd, 0)? };
            let ptr = NonNull::new(ptr.cast::<u32>()).ok_or(io::ErrorKind::OutOfMemory)?;
            Ok(Pixels { ptr, len })
        }

        pub fn get(&self) -> &[u32] {
            // SAFETY: the mapping holds `len` pixels for as long as `self` lives; `&self` keeps out writers of ours.
            unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
        }

        pub fn get_mut(&mut self) -> &mut [u32] {
            // SAFETY: as in `get`, and `&mut self` makes this the only view of ours.
            unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
        }
    }

    impl Drop for Pixels {
        fn drop(&mut self) {
            // SAFETY: the mapping made in `map`, with its length; no slice of it outlives `self`.
            unsafe { munmap(self.ptr.as_ptr().cast(), self.len * 4).ok() };
        }
    }
}

struct Args<'a> {
    b: &'a [u8],
    p: usize,
}

impl<'a> Args<'a> {
    fn u32(&mut self) -> u32 {
        let v = self.b.get(self.p..self.p + 4).map_or(0, |s| u32::from_ne_bytes(s.try_into().unwrap()));
        self.p += 4;
        v
    }

    fn i32(&mut self) -> i32 {
        self.u32() as i32
    }

    fn array(&mut self) -> &'a [u8] {
        let n = self.u32() as usize;
        let s = self.b.get(self.p..self.p + n).unwrap_or(&[]);
        self.p += n.next_multiple_of(4);
        s
    }

    fn str(&mut self) -> &'a str {
        let s = self.array();
        std::str::from_utf8(s.strip_suffix(&[0]).unwrap_or(s)).unwrap_or("")
    }
}

pub struct Wl {
    sock: OwnedFd,
    out: Vec<u8>,
    out_fds: Vec<OwnedFd>,
    inb: Vec<u8>,
    in_fds: Vec<OwnedFd>,
    kinds: Vec<Kind>,
    free: Vec<u32>,
    globals: Globals,
    registry: u32,
    compositor: u32,
    shm: u32,
    wm_base: u32,
    bg_manager: u32,
    bg_effect: u32,
    kde_manager: u32,
    kde_blur: u32,
    bg_caps: u32,
    blur_want: Vec<[i32; 4]>,
    surface: u32,
    xdg_surface: u32,
    toplevel: u32,
    seat: u32,
    pointer: u32,
    keyboard: u32,
    cursor_manager: u32,
    cursor_device: u32,
    data_manager: u32,
    data_device: u32,
    source: u32,
    clip_out: String,
    selection: u32,
    offers: Vec<Offer>,
    axis: (f32, i32),
    seat_version: u32,
    serial: u32,
    enter_serial: u32,
    shape: u32,
    events: VecDeque<Event>,
    pending: (i32, i32, bool, bool, bool),
    activated: bool,
    maximized: bool,
    slots: [Slot; 2],
    cur: usize,
    frame_pending: bool,
    sync_done: bool,
    error: Option<String>,
    debug: bool,
}

impl Wl {
    fn new(sock: OwnedFd) -> Wl {
        Wl {
            sock,
            out: Vec::with_capacity(4096),
            out_fds: Vec::new(),
            inb: Vec::with_capacity(8192),
            in_fds: Vec::new(),
            kinds: vec![Kind::None, Kind::Display],
            free: Vec::new(),
            globals: Globals::default(),
            registry: 0,
            bg_manager: 0,
            bg_effect: 0,
            kde_manager: 0,
            kde_blur: 0,
            bg_caps: 0,
            blur_want: Vec::new(),
            compositor: 0,
            shm: 0,
            wm_base: 0,
            surface: 0,
            xdg_surface: 0,
            toplevel: 0,
            seat: 0,
            pointer: 0,
            keyboard: 0,
            cursor_manager: 0,
            cursor_device: 0,
            data_manager: 0,
            data_device: 0,
            source: 0,
            clip_out: String::new(),
            selection: 0,
            offers: Vec::new(),
            axis: (0.0, 0),
            seat_version: 0,
            serial: 0,
            enter_serial: 0,
            shape: cursor::DEFAULT,
            events: VecDeque::new(),
            pending: (0, 0, false, false, false),
            activated: false,
            maximized: false,
            slots: [Slot::EMPTY; 2],
            cur: 0,
            frame_pending: false,
            sync_done: false,
            error: None,
            debug: std::env::var_os("AXON_WL_DEBUG").is_some(),
        }
    }

    pub fn connect(title: &str, app_id: &str) -> io::Result<Wl> {
        let name = std::env::var("WAYLAND_DISPLAY").unwrap_or_else(|_| "wayland-0".into());
        let path = if name.starts_with('/') {
            PathBuf::from(name)
        } else {
            let dir = std::env::var("XDG_RUNTIME_DIR").map_err(|_| io::Error::other("XDG_RUNTIME_DIR is not set"))?;
            PathBuf::from(dir).join(name)
        };
        let mut wl = Wl::new(UnixStream::connect(path)?.into());

        wl.registry = wl.new_obj(Kind::Registry);
        wl.send(DISPLAY, 1, [Arg::U(wl.registry)]);
        wl.roundtrip()?;
        let g = &wl.globals;
        if g.compositor.0 == 0 || g.shm.0 == 0 || g.wm_base.0 == 0 {
            return Err(io::Error::other("the compositor lacks wl_compositor, wl_shm or xdg_wm_base"));
        }
        let (c, s, w) = (g.compositor, g.shm, g.wm_base);
        wl.compositor = wl.bind(c.0, "wl_compositor", c.1.min(4), Kind::Compositor);
        wl.shm = wl.bind(s.0, "wl_shm", 1, Kind::Shm);
        wl.wm_base = wl.bind(w.0, "xdg_wm_base", w.1.min(2), Kind::WmBase);
        if wl.globals.seat.0 != 0 {
            let s = wl.globals.seat;
            wl.seat_version = s.1.min(5);
            wl.seat = wl.bind(s.0, "wl_seat", wl.seat_version, Kind::Seat);
            if wl.globals.data_device_manager.0 != 0 {
                let d = wl.globals.data_device_manager;
                wl.data_manager = wl.bind(d.0, "wl_data_device_manager", d.1.min(3), Kind::DataDeviceManager);
                wl.data_device = wl.new_obj(Kind::DataDevice);
                wl.send(wl.data_manager, 1, [Arg::U(wl.data_device), Arg::U(wl.seat)]);
            }
        }
        if wl.globals.cursor_shape.0 != 0 {
            let c = wl.globals.cursor_shape;
            wl.cursor_manager = wl.bind(c.0, "wp_cursor_shape_manager_v1", 1, Kind::CursorShapeManager);
        }

        wl.surface = wl.new_obj(Kind::Surface);
        wl.send(wl.compositor, 0, [Arg::U(wl.surface)]);
        wl.xdg_surface = wl.new_obj(Kind::XdgSurface);
        wl.send(wl.wm_base, 2, [Arg::U(wl.xdg_surface), Arg::U(wl.surface)]);
        wl.toplevel = wl.new_obj(Kind::Toplevel);
        wl.send(wl.xdg_surface, 1, [Arg::U(wl.toplevel)]);
        wl.send(wl.toplevel, 2, [Arg::S(title)]);
        wl.send(wl.toplevel, 3, [Arg::S(app_id)]);
        wl.send(wl.toplevel, 8, [Arg::I(MIN_SIZE.0), Arg::I(MIN_SIZE.1)]);
        if wl.globals.bg_effect.0 != 0 {
            let b = wl.globals.bg_effect;
            wl.bg_manager = wl.bind(b.0, "ext_background_effect_manager_v1", 1, Kind::BgEffectManager);
            wl.bg_effect = wl.new_obj(Kind::BgEffect);
            wl.send(wl.bg_manager, 1, [Arg::U(wl.bg_effect), Arg::U(wl.surface)]);
        } else if wl.globals.kde_blur.0 != 0 {
            let b = wl.globals.kde_blur;
            wl.kde_manager = wl.bind(b.0, "org_kde_kwin_blur_manager", 1, Kind::KdeBlurManager);
        }
        wl.send(wl.surface, 6, []);
        wl.flush()?;
        Ok(wl)
    }

    pub fn set_title(&mut self, title: &str) {
        self.send(self.toplevel, 2, [Arg::S(title)]);
    }

    pub fn begin_move(&mut self) {
        if self.seat != 0 {
            self.send(self.toplevel, 5, [Arg::U(self.seat), Arg::U(self.serial)]);
        }
    }

    pub fn begin_resize(&mut self, edges: u32) {
        if self.seat != 0 {
            self.send(self.toplevel, 6, [Arg::U(self.seat), Arg::U(self.serial), Arg::U(edges)]);
        }
    }

    pub fn set_geometry(&mut self, x: i32, y: i32, w: i32, h: i32, grab: Option<i32>) {
        self.send(self.xdg_surface, 3, [Arg::I(x), Arg::I(y), Arg::I(w), Arg::I(h)]);
        match grab {
            Some(g) => {
                let region = self.new_obj(Kind::Region);
                self.send(self.compositor, 1, [Arg::U(region)]);
                self.send(region, 1, [Arg::I(x - g), Arg::I(y - g), Arg::I(w + 2 * g), Arg::I(h + 2 * g)]);
                self.send(self.surface, 5, [Arg::U(region)]);
                self.send(region, 0, []);
            }
            None => self.send(self.surface, 5, [Arg::U(0)]),
        }
    }

    pub fn blur_supported(&self) -> bool {
        (self.bg_effect != 0 && self.bg_caps & 1 != 0) || self.kde_manager != 0
    }

    pub fn set_blur(&mut self, rects: &[[i32; 4]]) {
        if self.blur_want != rects {
            self.blur_want.clear();
            self.blur_want.extend_from_slice(rects);
            self.apply_blur();
        }
    }

    fn apply_blur(&mut self) {
        let on = !self.blur_want.is_empty();
        let region = if on && self.blur_supported() {
            let region = self.new_obj(Kind::Region);
            self.send(self.compositor, 1, [Arg::U(region)]);
            for i in 0..self.blur_want.len() {
                let [x, y, w, h] = self.blur_want[i];
                self.send(region, 1, [Arg::I(x), Arg::I(y), Arg::I(w), Arg::I(h)]);
            }
            region
        } else {
            0
        };
        if self.bg_effect != 0 {
            if self.bg_caps & 1 == 0 {
                return;
            }
            self.send(self.bg_effect, 1, [Arg::U(region)]);
        } else if self.kde_manager != 0 {
            if region == 0 {
                if self.kde_blur != 0 {
                    self.send(self.kde_manager, 1, [Arg::U(self.surface)]);
                    self.send(self.kde_blur, 2, []);
                    self.kde_blur = 0;
                }
                return;
            }
            if self.kde_blur == 0 {
                self.kde_blur = self.new_obj(Kind::KdeBlur);
                self.send(self.kde_manager, 0, [Arg::U(self.kde_blur), Arg::U(self.surface)]);
            }
            self.send(self.kde_blur, 1, [Arg::U(region)]);
            self.send(self.kde_blur, 0, []);
        }
        if region != 0 {
            self.send(region, 0, []);
        }
    }

    pub fn minimize(&mut self) {
        self.send(self.toplevel, 13, []);
    }

    pub fn toggle_maximized(&mut self) {
        self.send(self.toplevel, if self.maximized { 10 } else { 9 }, []);
    }

    pub fn set_cursor(&mut self, shape: u32) {
        if shape == self.shape {
            return;
        }
        self.shape = shape;
        if self.cursor_device != 0 {
            self.send(self.cursor_device, 1, [Arg::U(self.enter_serial), Arg::U(shape)]);
        }
    }

    pub fn set_clipboard(&mut self, text: &str) {
        if self.data_manager == 0 || self.data_device == 0 {
            return;
        }
        let src = self.new_obj(Kind::DataSource);
        self.send(self.data_manager, 0, [Arg::U(src)]);
        for m in TEXT_MIMES {
            self.send(src, 0, [Arg::S(m)]);
        }
        self.send(self.data_device, 1, [Arg::U(src), Arg::U(self.serial)]);
        self.source = src;
        self.clip_out = text.to_owned();
    }

    pub fn clipboard_text(&mut self) -> Option<String> {
        if self.source != 0 {
            return Some(self.clip_out.clone());
        }
        let offer = self.offers.iter().find(|o| o.id == self.selection)?;
        let mime = TEXT_MIMES[offer.mimes.iter().position(|&m| m)?];
        let (read_end, write_end) = rustix::pipe::pipe_with(rustix::pipe::PipeFlags::CLOEXEC).ok()?;
        let id = offer.id;
        self.send(id, 1, [Arg::S(mime), Arg::Fd(write_end)]);
        self.flush().ok()?;
        let mut out = Vec::new();
        let mut chunk = [0u8; 8192];
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(1);
        while out.len() < (8 << 20) {
            let left = deadline.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                break;
            }
            let ts = rustix::event::Timespec { tv_sec: 0, tv_nsec: left.subsec_nanos() as i64 + left.as_secs() as i64 * 1_000_000_000 };
            let mut fds = [PollFd::new(&read_end, PollFlags::IN)];
            match poll(&mut fds, Some(&ts)) {
                Ok(0) => break,
                Ok(_) => match rustix::io::read(&read_end, &mut chunk) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => out.extend_from_slice(&chunk[..n]),
                },
                Err(rustix::io::Errno::INTR) => {}
                Err(_) => break,
            }
        }
        String::from_utf8(out).ok()
    }

    fn flush_scroll(&mut self) {
        let (pixels, clicks) = std::mem::take(&mut self.axis);
        if pixels != 0.0 || clicks != 0 {
            self.events.push_back(Event::Scroll { pixels, clicks });
        }
    }

    pub fn next_event(&mut self) -> Option<Event> {
        self.events.pop_front()
    }

    pub fn frame_pending(&self) -> bool {
        self.frame_pending
    }

    fn new_obj(&mut self, kind: Kind) -> u32 {
        let id = self.free.pop().unwrap_or(self.kinds.len() as u32);
        if id as usize == self.kinds.len() {
            self.kinds.push(kind);
        } else {
            self.kinds[id as usize] = kind;
        }
        id
    }

    fn bind(&mut self, name: u32, interface: &str, version: u32, kind: Kind) -> u32 {
        let id = self.new_obj(kind);
        self.send(self.registry, 0, [Arg::U(name), Arg::S(interface), Arg::U(version), Arg::U(id)]);
        id
    }

    fn send<const N: usize>(&mut self, obj: u32, op: u16, args: [Arg<'_>; N]) {
        let start = self.out.len();
        self.out.extend_from_slice(&obj.to_ne_bytes());
        self.out.extend_from_slice(&[0; 4]);
        for a in args {
            match a {
                Arg::U(v) => self.out.extend_from_slice(&v.to_ne_bytes()),
                Arg::I(v) => self.out.extend_from_slice(&v.to_ne_bytes()),
                Arg::S(s) => {
                    self.out.extend_from_slice(&(s.len() as u32 + 1).to_ne_bytes());
                    self.out.extend_from_slice(s.as_bytes());
                    self.out.push(0);
                    self.out.resize(self.out.len().next_multiple_of(4), 0);
                }
                Arg::Fd(fd) => self.out_fds.push(fd),
            }
        }
        let size = (self.out.len() - start) as u32;
        self.out[start + 4..start + 8].copy_from_slice(&(size << 16 | op as u32).to_ne_bytes());
        if self.debug {
            eprintln!("wl -> {:?}#{obj}.{op} ({size} bytes)", self.kinds.get(obj as usize));
        }
    }

    pub fn flush(&mut self) -> io::Result<()> {
        let mut sent = 0;
        while sent < self.out.len() {
            let iov = [IoSlice::new(&self.out[sent..])];
            let n = if self.out_fds.is_empty() {
                sendmsg(&self.sock, &iov, &mut SendAncillaryBuffer::default(), SendFlags::NOSIGNAL)?
            } else {
                let fds: Vec<BorrowedFd<'_>> = self.out_fds.iter().map(|f| f.as_fd()).collect();
                let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
                let mut ctl = SendAncillaryBuffer::new(&mut space);
                if !ctl.push(SendAncillaryMessage::ScmRights(&fds)) {
                    return Err(io::Error::other("too many file descriptors in one flush"));
                }
                sendmsg(&self.sock, &iov, &mut ctl, SendFlags::NOSIGNAL)?
            };
            self.out_fds.clear();
            sent += n;
        }
        self.out.clear();
        Ok(())
    }

    pub fn wait(&self, timeout_ms: Option<i64>) -> io::Result<()> {
        let mut fds = [PollFd::new(&self.sock, PollFlags::IN)];
        let ts = timeout_ms.map(|ms| rustix::event::Timespec { tv_sec: ms / 1000, tv_nsec: (ms % 1000) * 1_000_000 });
        loop {
            match poll(&mut fds, ts.as_ref()) {
                Err(rustix::io::Errno::INTR) => continue,
                r => return r.map(|_| ()).map_err(io::Error::from),
            }
        }
    }

    pub fn wait_wake(&self, wake: &crate::platform::Wake, timeout: Option<std::time::Duration>) -> io::Result<(bool, bool)> {
        let ts = timeout.map(|d| rustix::event::Timespec { tv_sec: d.as_secs() as i64, tv_nsec: d.subsec_nanos() as i64 });
        let mut fds = [PollFd::new(&self.sock, PollFlags::IN), PollFd::new(wake, PollFlags::IN)];
        match poll(&mut fds, ts.as_ref()) {
            Ok(_) | Err(rustix::io::Errno::INTR) => {}
            Err(e) => return Err(e.into()),
        }
        Ok((fds[0].revents().contains(PollFlags::IN), fds[1].revents().contains(PollFlags::IN)))
    }

    pub fn read_events(&mut self) -> io::Result<()> {
        loop {
            let at = self.inb.len();
            self.inb.resize(at + 4096, 0);
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(4))];
            let mut ctl = RecvAncillaryBuffer::new(&mut space);
            let r = recvmsg(
                &self.sock,
                &mut [IoSliceMut::new(&mut self.inb[at..])],
                &mut ctl,
                RecvFlags::DONTWAIT | RecvFlags::CMSG_CLOEXEC,
            );
            match r {
                Ok(m) => {
                    self.inb.truncate(at + m.bytes);
                    for msg in ctl.drain() {
                        if let RecvAncillaryMessage::ScmRights(fds) = msg {
                            self.in_fds.extend(fds);
                        }
                    }
                    if m.bytes == 0 {
                        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "the compositor closed the connection"));
                    }
                }
                Err(rustix::io::Errno::AGAIN) => {
                    self.inb.truncate(at);
                    break;
                }
                Err(rustix::io::Errno::INTR) => self.inb.truncate(at),
                Err(e) => return Err(e.into()),
            }
        }
        self.dispatch();
        match self.error.take() {
            Some(e) => Err(io::Error::other(e)),
            None => Ok(()),
        }
    }

    pub fn roundtrip(&mut self) -> io::Result<()> {
        self.sync_done = false;
        let cb = self.new_obj(Kind::Sync);
        self.send(DISPLAY, 0, [Arg::U(cb)]);
        self.flush()?;
        while !self.sync_done {
            self.wait(None)?;
            self.read_events()?;
        }
        Ok(())
    }

    fn dispatch(&mut self) {
        let mut buf = std::mem::take(&mut self.inb);
        let mut pos = 0;
        while buf.len() - pos >= 8 {
            let id = u32::from_ne_bytes(buf[pos..pos + 4].try_into().unwrap());
            let w = u32::from_ne_bytes(buf[pos + 4..pos + 8].try_into().unwrap());
            let (size, op) = ((w >> 16) as usize, (w & 0xffff) as u16);
            if size < 8 || buf.len() - pos < size {
                break;
            }
            let mut args = Args { b: &buf[pos + 8..pos + size], p: 0 };
            self.event(id, op, &mut args);
            pos += size;
        }
        buf.drain(..pos);
        self.inb = buf;
    }

    fn event(&mut self, id: u32, op: u16, a: &mut Args<'_>) {
        if id >= SERVER_ID_BASE {
            if op == 0 {
                let mime = a.str();
                if let (Some(o), Some(i)) = (self.offers.iter_mut().find(|o| o.id == id), TEXT_MIMES.iter().position(|m| *m == mime)) {
                    o.mimes[i] = true;
                }
            }
            return;
        }
        let kind = self.kinds.get(id as usize).copied().unwrap_or(Kind::None);
        if self.debug {
            eprintln!("wl <- {kind:?}#{id}.{op}");
        }
        match (kind, op) {
            (Kind::Display, 0) => {
                let (obj, code, msg) = (a.u32(), a.u32(), a.str());
                self.error = Some(format!("wayland error on object {obj}, code {code}: {msg}"));
            }
            (Kind::Display, 1) => {
                let gone = a.u32() as usize;
                if gone < self.kinds.len() {
                    self.kinds[gone] = Kind::None;
                    self.free.push(gone as u32);
                }
            }
            (Kind::Registry, 0) => {
                let (name, interface, version) = (a.u32(), a.str(), a.u32());
                match interface {
                    "wl_compositor" => self.globals.compositor = (name, version),
                    "wl_shm" => self.globals.shm = (name, version),
                    "xdg_wm_base" => self.globals.wm_base = (name, version),
                    "wl_seat" => self.globals.seat = (name, version),
                    "wp_cursor_shape_manager_v1" => self.globals.cursor_shape = (name, version),
                    "wl_data_device_manager" => self.globals.data_device_manager = (name, version),
                    "ext_background_effect_manager_v1" => self.globals.bg_effect = (name, version),
                    "org_kde_kwin_blur_manager" => self.globals.kde_blur = (name, version),
                    _ => {}
                }
            }
            (Kind::BgEffectManager, 0) => {
                self.bg_caps = a.u32();
                self.apply_blur();
            }
            (Kind::Sync, 0) => self.sync_done = true,
            (Kind::Frame, 0) => {
                self.frame_pending = false;
                self.events.push_back(Event::FrameDone);
            }
            (Kind::Buffer(slot), 0) => self.slots[slot as usize].busy = false,
            (Kind::WmBase, 0) => {
                let serial = a.u32();
                self.send(self.wm_base, 3, [Arg::U(serial)]);
            }
            (Kind::Toplevel, 0) => {
                let (w, h) = (a.i32(), a.i32());
                let states = a.array();
                let has = |state| states.chunks_exact(4).any(|s| u32::from_ne_bytes(s.try_into().unwrap()) == state);
                let maximized = has(STATE_MAXIMIZED);
                let square = maximized || has(STATE_FULLSCREEN) || STATE_TILED.iter().any(|&t| has(t));
                self.pending = (w, h, has(STATE_ACTIVATED), maximized, square);
            }
            (Kind::Toplevel, 1) => self.events.push_back(Event::Close),
            (Kind::XdgSurface, 0) => {
                let serial = a.u32();
                self.send(self.xdg_surface, 4, [Arg::U(serial)]);
                let (w, h, activated, maximized, square) = self.pending;
                self.maximized = maximized;
                self.events.push_back(Event::Configure { w, h, square });
                if activated != self.activated {
                    self.activated = activated;
                    self.events.push_back(Event::Focus(activated));
                }
            }
            (Kind::Seat, 0) => self.seat_caps(a.u32()),
            (Kind::Pointer, 0) => {
                let (serial, _surface, x, y) = (a.u32(), a.u32(), a.i32(), a.i32());
                self.serial = serial;
                self.enter_serial = serial;
                if self.cursor_device != 0 {
                    self.send(self.cursor_device, 1, [Arg::U(serial), Arg::U(self.shape)]);
                }
                self.events.push_back(Event::PointerMove { x: x as f32 / 256.0, y: y as f32 / 256.0 });
            }
            (Kind::Pointer, 1) => self.events.push_back(Event::PointerLeave),
            (Kind::Pointer, 2) => {
                let (_time, x, y) = (a.u32(), a.i32(), a.i32());
                self.events.push_back(Event::PointerMove { x: x as f32 / 256.0, y: y as f32 / 256.0 });
            }
            (Kind::Pointer, 4) => {
                let (_time, axis, value) = (a.u32(), a.u32(), a.i32());
                if axis == 0 {
                    self.axis.0 += value as f32 / 256.0;
                    if self.seat_version < 5 {
                        self.flush_scroll();
                    }
                }
            }
            (Kind::Pointer, 5) => self.flush_scroll(),
            (Kind::Pointer, 8) => {
                let (axis, discrete) = (a.u32(), a.i32());
                if axis == 0 {
                    self.axis.1 += discrete;
                }
            }
            (Kind::Keyboard, 0) => {
                let (_format, size) = (a.u32(), a.u32());
                if !self.in_fds.is_empty() {
                    let fd = self.in_fds.remove(0);
                    if let Some(text) = read_keymap(&fd, size as usize) {
                        self.events.push_back(Event::Keymap(text));
                    }
                }
            }
            (Kind::Keyboard, 1) => self.serial = a.u32(),
            (Kind::Keyboard, 2) => self.events.push_back(Event::KeyboardLeave),
            (Kind::Keyboard, 3) => {
                let (serial, _time, key, state) = (a.u32(), a.u32(), a.u32(), a.u32());
                self.serial = serial;
                self.events.push_back(Event::Key { key, pressed: state == 1 });
            }
            (Kind::Keyboard, 4) => {
                let (_serial, depressed, latched, locked, group) = (a.u32(), a.u32(), a.u32(), a.u32(), a.u32());
                self.events.push_back(Event::Modifiers { depressed, latched, locked, group });
            }
            (Kind::Keyboard, 5) => {
                let (rate, delay) = (a.i32(), a.i32());
                self.events.push_back(Event::RepeatInfo { rate, delay });
            }
            (Kind::DataDevice, 0) => {
                let id = a.u32();
                self.offers.push(Offer { id, mimes: [false; 3] });
            }
            (Kind::DataDevice, 5) => {
                self.selection = a.u32();
                let keep = self.selection;
                let gone: Vec<u32> = self.offers.iter().map(|o| o.id).filter(|&i| i != keep).collect();
                for id in gone {
                    self.send(id, 2, []);
                }
                self.offers.retain(|o| o.id == keep);
            }
            (Kind::DataSource, 1) => {
                let _mime = a.str();
                if !self.in_fds.is_empty() {
                    let fd = self.in_fds.remove(0);
                    let text = self.clip_out.clone();
                    std::thread::spawn(move || {
                        use std::io::Write;
                        let _ = std::fs::File::from(fd).write_all(text.as_bytes());
                    });
                }
            }
            (Kind::DataSource, 2) => {
                if id == self.source {
                    self.source = 0;
                    self.clip_out = String::new();
                }
                self.kinds[id as usize] = Kind::None;
                self.send(id, 1, []);
            }
            (Kind::Pointer, 3) => {
                let (serial, time, button, state) = (a.u32(), a.u32(), a.u32(), a.u32());
                self.serial = serial;
                self.events.push_back(Event::PointerButton { button, pressed: state == 1, time });
            }
            _ => {}
        }
    }

    fn seat_caps(&mut self, caps: u32) {
        let release = self.seat_version >= 3;
        if caps & 2 == 0 && self.keyboard != 0 {
            if release {
                self.send(self.keyboard, 0, []);
            }
            self.keyboard = 0;
            self.events.push_back(Event::KeyboardLeave);
        }
        if caps & 1 == 0 && self.pointer != 0 {
            if self.cursor_device != 0 {
                self.send(self.cursor_device, 0, []);
                self.cursor_device = 0;
            }
            if release {
                self.send(self.pointer, 1, []);
            }
            self.pointer = 0;
            self.axis = (0.0, 0);
            self.events.push_back(Event::PointerLeave);
        }
        if caps & 2 != 0 && self.keyboard == 0 {
            self.keyboard = self.new_obj(Kind::Keyboard);
            self.send(self.seat, 1, [Arg::U(self.keyboard)]);
        }
        if caps & 1 != 0 && self.pointer == 0 {
            self.pointer = self.new_obj(Kind::Pointer);
            self.send(self.seat, 0, [Arg::U(self.pointer)]);
            if self.cursor_manager != 0 {
                self.cursor_device = self.new_obj(Kind::CursorShapeDevice);
                self.send(self.cursor_manager, 1, [Arg::U(self.cursor_device), Arg::U(self.pointer)]);
            }
        }
    }

    fn alloc_slot(&mut self, i: usize, w: usize, h: usize) -> io::Result<()> {
        let bytes = w * h * 4;
        let fd = memfd_create("axon-shm", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING)?;
        ftruncate(&fd, bytes as u64)?;
        fcntl_add_seals(&fd, SealFlags::SHRINK | SealFlags::SEAL)?;
        let px = shm::Pixels::map(&fd, w * h)?;
        let pool = self.new_obj(Kind::Pool);
        self.send(self.shm, 0, [Arg::U(pool), Arg::Fd(fd), Arg::I(bytes as i32)]);
        let buf = self.new_obj(Kind::Buffer(i as u8));
        let (wi, hi) = (w as i32, h as i32);
        self.send(pool, 0, [Arg::U(buf), Arg::I(0), Arg::I(wi), Arg::I(hi), Arg::I(wi * 4), Arg::U(ARGB8888)]);
        self.send(pool, 1, []);
        self.slots[i] = Slot { id: buf, px: Some(px), w, h, busy: false };
        self.flush()
    }

    fn free_slot(&mut self, i: usize) {
        let s = std::mem::replace(&mut self.slots[i], Slot::EMPTY);
        if s.allocated() {
            self.kinds[s.id as usize] = Kind::None;
            self.send(s.id, 0, []);
        }
    }

    pub fn give_up_waiting(&mut self) {
        self.frame_pending = false;
        for s in &mut self.slots {
            s.busy = false;
        }
    }

    pub fn framebuffer(&mut self, w: usize, h: usize) -> Option<&mut [u32]> {
        let cur = self.cur;
        if self.slots[cur].allocated() && (self.slots[cur].w, self.slots[cur].h) != (w, h) {
            for i in 0..2 {
                self.free_slot(i);
            }
        }
        if !self.slots[cur].allocated() {
            self.alloc_slot(cur, w, h).ok()?;
        } else if self.slots[cur].busy {
            let o = 1 - cur;
            if self.slots[o].busy {
                return None;
            }
            if !self.slots[o].allocated() {
                self.alloc_slot(o, w, h).ok()?;
            }
            let [a, b] = &mut self.slots;
            let (from, to) = if cur == 0 { (a, b) } else { (b, a) };
            to.px.as_mut()?.get_mut().copy_from_slice(from.px.as_ref()?.get());
            self.cur = o;
        }
        self.slots[self.cur].px.as_mut().map(shm::Pixels::get_mut)
    }

    pub fn present(&mut self) {
        let s = &mut self.slots[self.cur];
        s.busy = true;
        let (id, w, h) = (s.id, s.w as i32, s.h as i32);
        self.send(self.surface, 1, [Arg::U(id), Arg::I(0), Arg::I(0)]);
        self.send(self.surface, 9, [Arg::I(0), Arg::I(0), Arg::I(w), Arg::I(h)]);
        let cb = self.new_obj(Kind::Frame);
        self.send(self.surface, 3, [Arg::U(cb)]);
        self.send(self.surface, 6, []);
        self.frame_pending = true;
    }
}

fn read_keymap(fd: &OwnedFd, size: usize) -> Option<String> {
    let mut bytes = vec![0u8; size];
    let mut at = 0;
    while at < size {
        match pread(fd, &mut bytes[at..], at as u64) {
            Ok(0) => break,
            Ok(n) => at += n,
            Err(rustix::io::Errno::INTR) => {}
            Err(_) => return None,
        }
    }
    let text = bytes[..at].split(|&b| b == 0).next().unwrap_or(&[]);
    Some(String::from_utf8_lossy(text).into_owned())
}

impl Drop for Wl {
    fn drop(&mut self) {
        for i in 0..2 {
            self.free_slot(i);
        }
        let _ = self.flush();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn args_read_numbers_strings_and_arrays() {
        let mut b = Vec::new();
        b.extend_from_slice(&7u32.to_ne_bytes());
        b.extend_from_slice(&(-3i32).to_ne_bytes());
        b.extend_from_slice(&6u32.to_ne_bytes());
        b.extend_from_slice(b"hello\0\0\0");
        b.extend_from_slice(&4u32.to_ne_bytes());
        b.extend_from_slice(&[1, 2, 3, 4]);
        let mut a = Args { b: &b, p: 0 };
        assert_eq!(a.u32(), 7);
        assert_eq!(a.i32(), -3);
        assert_eq!(a.str(), "hello");
        assert_eq!(a.array(), &[1, 2, 3, 4]);
    }

    fn sent(w: &mut Wl) -> Vec<(u32, u16, Vec<u32>)> {
        let out = std::mem::take(&mut w.out);
        let word = |i: usize| u32::from_ne_bytes(out[i..i + 4].try_into().unwrap());
        let (mut reqs, mut p) = (Vec::new(), 0);
        while p < out.len() {
            let (obj, head) = (word(p), word(p + 4));
            let size = (head >> 16) as usize;
            reqs.push((obj, (head & 0xffff) as u16, (p + 8..p + size).step_by(4).map(word).collect()));
            p += size;
        }
        reqs
    }

    #[test]
    fn a_keyboard_and_pointer_that_come_back_after_a_suspend_get_new_objects() {
        let (sock, _compositor) = UnixStream::pair().unwrap();
        let mut w = Wl::new(sock.into());
        w.seat_version = 5;
        w.seat = w.new_obj(Kind::Seat);
        w.cursor_manager = w.new_obj(Kind::CursorShapeManager);
        let (seat, cm) = (w.seat, w.cursor_manager);
        let ev = |w: &mut Wl, id: u32, op: u16, words: &[u32]| {
            let b: Vec<u8> = words.iter().flat_map(|x| x.to_ne_bytes()).collect();
            w.event(id, op, &mut Args { b: &b, p: 0 });
        };
        let key = |w: &mut Wl, id: u32| {
            w.events.clear();
            ev(w, id, 3, &[7, 0, 30, 1]);
            matches!(w.events.pop_front(), Some(Event::Key { key: 30, pressed: true }))
        };

        ev(&mut w, seat, 0, &[3]);
        let (k1, p1, d1) = (w.keyboard, w.pointer, w.cursor_device);
        assert_eq!(sent(&mut w), [(seat, 1, vec![k1]), (seat, 0, vec![p1]), (cm, 1, vec![d1, p1])]);
        assert!(key(&mut w, k1));

        w.events.clear();
        ev(&mut w, seat, 0, &[0]);
        assert_eq!(sent(&mut w), [(k1, 0, vec![]), (d1, 0, vec![]), (p1, 1, vec![])], "released, the shape device before its pointer");
        assert_eq!((w.keyboard, w.pointer, w.cursor_device), (0, 0, 0));
        assert!(matches!(w.events.make_contiguous(), [Event::KeyboardLeave, Event::PointerLeave]));

        ev(&mut w, seat, 0, &[3]);
        let (k2, p2, d2) = (w.keyboard, w.pointer, w.cursor_device);
        assert!(k2 != k1 && p2 != p1 && d2 != d1, "an id is reused only after the compositor's delete_id");
        assert_eq!(sent(&mut w), [(seat, 1, vec![k2]), (seat, 0, vec![p2]), (cm, 1, vec![d2, p2])]);
        assert!(key(&mut w, k2));

        ev(&mut w, seat, 0, &[7]);
        assert_eq!(sent(&mut w), []);
        ev(&mut w, DISPLAY, 1, &[k1]);
        assert!(matches!(w.kinds[k1 as usize], Kind::None) && w.free.contains(&k1));
    }

    #[test]
    fn short_input_reads_zeros_instead_of_panicking() {
        let mut a = Args { b: &[1, 0], p: 0 };
        assert_eq!(a.u32(), 0);
        assert_eq!(a.str(), "");
    }

    #[test]
    fn the_keymap_is_read_whole_without_moving_the_shared_position() {
        use std::io::{Seek, Write};
        let text = "xkb_keymap {\n".to_string() + &"\tkey <AE01> { [ 1, exclam ] };\n".repeat(4000) + "};\n";
        let fd = memfd_create("axon-keymap-test", MemfdFlags::CLOEXEC).unwrap();
        let mut f = std::fs::File::from(fd.try_clone().unwrap());
        f.write_all(text.as_bytes()).unwrap();
        f.write_all(&[0]).unwrap();
        f.seek(std::io::SeekFrom::Start(5)).unwrap();
        assert_eq!(read_keymap(&fd, text.len() + 1).as_deref(), Some(&*text), "the text, without its NUL");
        assert_eq!(f.stream_position().unwrap(), 5);
        assert_eq!(read_keymap(&fd, 12).as_deref(), Some("xkb_keymap {"), "only the size it was told");
        assert_eq!(read_keymap(&fd, text.len() + 100).as_deref(), Some(&*text), "a size past the end stops at the end");
    }

    #[test]
    fn a_second_buffer_starts_with_the_pixels_of_the_first() {
        let pool = |len: usize| {
            let fd = memfd_create("axon-shm-test", MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING).unwrap();
            ftruncate(&fd, len as u64 * 4).unwrap();
            fcntl_add_seals(&fd, SealFlags::SHRINK | SealFlags::SEAL).unwrap();
            assert!(ftruncate(&fd, 0).is_err(), "sealed: it cannot shrink under the mapping");
            shm::Pixels::map(&fd, len).unwrap()
        };
        let (mut a, mut b) = (pool(300 * 200), pool(300 * 200));
        a.get_mut().iter_mut().enumerate().for_each(|(i, p)| *p = i as u32);
        b.get_mut().copy_from_slice(a.get());
        assert_eq!(b.get()[299 * 200 + 7], 299 * 200 + 7);
        assert_eq!(a.get(), b.get());
    }
}
