#![allow(dead_code)]

use note_app_sdk::{
    Error, FontWeight, Level, RequestId, Result, ServiceOp, Session,
    Rect as PixelRect, CLOSE, GRAY4, MONO, REDRAW, SERVICE_RESULT, START, SUSPEND,
    TOUCH_CANCEL, TOUCH_DOWN, TOUCH_UP,
};

const MAX_GLYPHS: usize = 128;
const MAX_MASK: usize = 96;
const BAND: u32 = 32;
const WIDTH: u32 = 800;
const FONT_SIZE: u32 = 20;

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl Rect {
    pub fn contains(self, x: u32, y: u32) -> bool {
        let x = x as i32 - self.x;
        let y = y as i32 - self.y;
        x >= 0 && y >= 0 && x < self.width as i32 && y < self.height as i32
    }
}

pub fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect { Rect { x, y, width, height } }

#[derive(Clone, Copy)]
pub struct Click {
    start: (u32, u32),
    end: (u32, u32),
}

impl Click {
    pub fn inside(self, rect: Rect) -> bool {
        rect.contains(self.start.0, self.start.1) && rect.contains(self.end.0, self.end.1)
    }
}

#[derive(Clone, Copy)]
struct Glyph {
    width: u16,
    height: u16,
    advance_q4: u16,
    bearing_x: i16,
    bearing_y: i16,
    bitmap: [u8; MAX_MASK],
}

impl Glyph {
    const EMPTY: Self = Self {
        width: 0, height: 0, advance_q4: 0, bearing_x: 0, bearing_y: 0,
        bitmap: [0; MAX_MASK],
    };
}

pub enum Gray { Black, Dark, Light, White }

pub struct Canvas<'a> {
    chars: &'a [char],
    glyphs: &'a [Glyph],
    bitmap: &'a mut [u8],
    baseline: i32,
    line_height: i32,
    stride: u32,
    bits: u32,
    width: u32,
    height: u32,
    band_top: i32,
}

impl Canvas<'_> {
    fn plot(&mut self, x: i32, y: i32, shade: u8) {
        let row = y - self.band_top;
        if x < 0 || x >= self.width as i32 || row < 0 || row >= self.height as i32 {
            return;
        }
        let bit = x as u32 * self.bits;
        let shift = 8 - self.bits - bit % 8;
        let index = (row as u32 * self.stride + bit / 8) as usize;
        let mask = ((1u8 << self.bits) - 1) << shift;
        self.bitmap[index] = (self.bitmap[index] & !mask) | (shade << shift);
    }

    fn shade(&self, gray: Gray) -> u8 {
        match gray {
            Gray::Black => 0,
            Gray::Dark => u8::from(self.bits == GRAY4),
            Gray::Light if self.bits == GRAY4 => 2,
            Gray::Light => 0,
            Gray::White => ((1u32 << self.bits) - 1) as u8,
        }
    }

    pub fn label(&mut self, area: Rect, value: &str) {
        self.text(area, value, false);
    }

    pub fn centered_label(&mut self, area: Rect, value: &str) {
        self.text(area, value, true);
    }

    pub fn button(&mut self, area: Rect, value: &str) {
        self.rect(area, Gray::Black, false);
        self.text(area, value, true);
    }

    fn text(&mut self, area: Rect, value: &str, center: bool) {
        if area.y >= self.band_top + self.height as i32 || area.y + area.height as i32 <= self.band_top {
            return;
        }
        let glyphs = value.chars().filter_map(|ch| {
            let index = self.chars.iter().position(|&item| item == ch)
                .or_else(|| self.chars.iter().position(|&item| item == '?'))?;
            self.glyphs.get(index)
        });
        let length = glyphs.clone().map(|glyph| i32::from(glyph.advance_q4)).sum::<i32>().div_euclid(16);
        let pad = if center { (area.width as i32 - length).max(0) / 2 } else { 0 };
        let baseline = area.y + (area.height as i32 - self.line_height) / 2 + self.baseline;
        let mut cursor = (area.x + pad) * 16;
        for glyph in glyphs {
            let x0 = cursor.div_euclid(16) + i32::from(glyph.bearing_x);
            let y0 = baseline - i32::from(glyph.bearing_y);
            let stride = usize::from(glyph.width).div_ceil(8);
            for row in 0..usize::from(glyph.height) {
                let y = y0 + row as i32;
                if y < self.band_top || y >= self.band_top + self.height as i32 {
                    continue;
                }
                for col in 0..usize::from(glyph.width) {
                    let x = x0 + col as i32;
                    if x >= area.x && x < area.x + area.width as i32 &&
                        glyph.bitmap[row * stride + col / 8] & (0x80 >> (col % 8)) != 0
                    {
                        self.plot(x, y, 0);
                    }
                }
            }
            cursor += i32::from(glyph.advance_q4);
        }
    }

    pub fn rect(&mut self, area: Rect, gray: Gray, filled: bool) {
        let bottom = area.y + area.height as i32 - 1;
        let right = area.x + area.width as i32 - 1;
        let shade = self.shade(gray);
        for y in area.y.max(self.band_top)..=bottom.min(self.band_top + self.height as i32 - 1) {
            if filled || y == area.y || y == bottom {
                for x in area.x.max(0)..=right.min(self.width as i32 - 1) {
                    self.plot(x, y, shade);
                }
            } else {
                self.plot(area.x, y, shade);
                self.plot(right, y, shade);
            }
        }
    }

    pub fn line(&mut self, (mut x, mut y): (i32, i32), (x1, y1): (i32, i32), gray: Gray) {
        let shade = self.shade(gray);
        let dx = (x1 - x).abs();
        let dy = -(y1 - y).abs();
        let sx = if x < x1 { 1 } else { -1 };
        let sy = if y < y1 { 1 } else { -1 };
        let mut error = dx + dy;
        loop {
            self.plot(x, y, shade);
            if (x, y) == (x1, y1) { break; }
            let current = 2 * error;
            if current >= dy { error += dy; x += sx; }
            if current <= dx { error += dx; y += sy; }
        }
    }
}

pub trait Demo {
    fn event(&mut self, session: &mut Session<'_>, click: Option<Click>) -> Result<bool>;
    fn draw(&self, canvas: &mut Canvas<'_>, width: u32, height: u32) -> Result;
}

pub struct Panel {
    chars: [char; MAX_GLYPHS],
    glyphs: [Glyph; MAX_GLYPHS],
    count: usize,
    loaded: usize,
    font_request: Option<RequestId>,
    baseline: i32,
    line_height: i32,
    pixels: [u8; (WIDTH * BAND / 4) as usize],
    frame: u32,
    layout: u32,
    down: Option<(u32, u32)>,
}

impl Panel {
    pub const EMPTY: Self = Self {
        chars: ['\0'; MAX_GLYPHS], glyphs: [Glyph::EMPTY; MAX_GLYPHS], count: 0, loaded: 0,
        font_request: None, baseline: 18, line_height: 22, pixels: [0; (WIDTH * BAND / 4) as usize],
        frame: 0, layout: 0, down: None,
    };

    pub fn event(&mut self, app: &mut impl Demo, session: &mut Session<'_>) -> Result {
        let event = session.event();
        if self.layout != session.layout_generation() {
            self.layout = session.layout_generation();
            self.down = None;
        }
        let mut click = None;
        if let Some((phase, x, y)) = session.touch() {
            match phase {
                TOUCH_DOWN => self.down = Some((x, y)),
                TOUCH_CANCEL => self.down = None,
                TOUCH_UP => click = self.down.take().map(|start| Click { start, end: (x, y) }),
                _ => {}
            }
        }
        if event == START {
            self.frame = 0;
            self.loaded = 0;
            self.count = 0;
            session.use_pointer_events()?;
            for ch in include_str!("../strings.txt").chars().chain("0123456789-+：:/ ?".chars()) {
                if ch.is_control() || self.chars[..self.count].contains(&ch) { continue; }
                *self.chars.get_mut(self.count).ok_or(Error::Full)? = ch;
                self.count += 1;
            }
            self.more_font(session)?;
        }
        if event == SERVICE_RESULT && self.font_request == Some(session.service_reply()?.id()) {
            let reply = session.service_reply()?;
            self.font_request = None;
            if reply.operation() != ServiceOp::FONT_GLYPHS || !reply.status().is_ok() {
                self.count = 0;
                self.loaded = 0;
                session.log(Level::Warn, "System glyphs unavailable")?;
            } else {
                let batch = reply.glyphs()?;
                self.line_height = i32::from(batch.line_height);
                self.baseline = i32::from(batch.baseline);
                for glyph in batch {
                    let glyph = glyph?;
                    let entry = self.glyphs.get_mut(self.loaded).ok_or(Error::Full)?;
                    if self.chars[self.loaded] as u32 != glyph.requested_id ||
                        glyph.bitmap.len() > MAX_MASK || self.loaded >= self.count
                    {
                        return Err(Error::Invalid);
                    }
                    entry.width = glyph.width;
                    entry.height = glyph.height;
                    entry.bearing_x = glyph.bearing_x;
                    entry.bearing_y = glyph.bearing_y;
                    entry.advance_q4 = glyph.advance_q4;
                    entry.bitmap[..glyph.bitmap.len()].copy_from_slice(glyph.bitmap);
                    self.loaded += 1;
                }
            }
            if self.loaded == self.count {
                return self.draw(app, session);
            }
            return self.more_font(session);
        }
        let changed = app.event(session, click)?;
        if !matches!(event, CLOSE | SUSPEND) && self.loaded == self.count && (changed || matches!(event, START | REDRAW)) {
            self.draw(app, session)?;
        }
        Ok(())
    }

    fn more_font(&mut self, session: &mut Session<'_>) -> Result {
        let end = self.count.min(self.loaded + 16);
        self.font_request = Some(session.font_glyphs(FONT_SIZE, FontWeight::Regular, &self.chars[self.loaded..end])?);
        Ok(())
    }

    fn draw(&mut self, app: &impl Demo, session: &mut Session<'_>) -> Result {
        let width = session.width();
        let height = session.height();
        let bits = session.pixel_format();
        if !matches!(bits, MONO | GRAY4) || width > WIDTH {
            return Err(Error::Invalid);
        }
        self.frame = self.frame.checked_add(1).ok_or(Error::Full)?;
        session.frame_begin(self.frame)?;
        let stride = (width * bits).div_ceil(8);
        let mut y = 0;
        while y < height {
            let rows = BAND.min(height - y);
            let bitmap = &mut self.pixels[..(rows * stride) as usize];
            bitmap.fill(0xff);
            app.draw(&mut Canvas {
                chars: &self.chars[..self.count], glyphs: &self.glyphs[..self.count], bitmap,
                stride, bits, line_height: self.line_height, baseline: self.baseline,
                width, height: rows, band_top: y as i32,
            }, width, height)?;
            session.frame_write(self.frame, PixelRect {x: 0, y, width, height: rows}, stride, bitmap)?;
            y += rows;
        }
        session.frame_commit(self.frame)
    }
}

pub fn string(index: usize) -> Result<&'static str> {
    include_str!("../strings.txt").lines().nth(index).ok_or(Error::InvalidText)
}

pub struct Text {
    bytes: [u8; 80],
    length: usize,
}

impl Text {
    pub fn new() -> Self {
        Self { bytes: [0; 80], length: 0 }
    }

    pub fn push(&mut self, value: &str) -> Result {
        let end = self.length + value.len();
        let bytes = self.bytes.get_mut(self.length..end).ok_or(Error::Full)?;
        bytes.copy_from_slice(value.as_bytes());
        self.length = end;
        Ok(())
    }

    pub fn decimal(&mut self, mut value: u32) -> Result {
        let mut storage = [b'0'; 10];
        let mut i = storage.len();
        loop {
            i -= 1;
            storage[i] += (value % 10) as u8;
            value /= 10;
            if value == 0 { break; }
        }
        self.push(core::str::from_utf8(&storage[i..]).map_err(|_| Error::InvalidText)?)
    }

    pub fn as_str(&self) -> &str {
        core::str::from_utf8(&self.bytes[..self.length]).unwrap_or_default()
    }
}

macro_rules! sample {
    ($application:ty, $initial:expr) => {
        use note_app_sdk::Call;

        static mut DEMO: $application = $initial;
        static mut ACTIVE: bool = false;
        static mut PANEL: support::Panel = support::Panel::EMPTY;

        #[no_mangle]
        unsafe extern "C" fn note_app_dispatch(call: *mut Call) -> i32 {
            // The host runs one callback at a time for this instance.
            let demo = unsafe { &mut *core::ptr::addr_of_mut!(DEMO) };
            let active = unsafe { &mut *core::ptr::addr_of_mut!(ACTIVE) };
            let panel = unsafe { &mut *core::ptr::addr_of_mut!(PANEL) };
            note_app_sdk::dispatch(unsafe { &mut *call }, active, |session| panel.event(demo, session))
        }

        #[cfg(target_arch = "wasm32")]
        static mut EXCHANGE: Call = Call::EMPTY;

        #[cfg(target_arch = "wasm32")]
        #[no_mangle]
        extern "C" fn note_app_buffer() -> *mut Call {
            core::ptr::addr_of_mut!(EXCHANGE)
        }

        #[cfg(target_arch = "wasm32")]
        #[no_mangle]
        extern "C" fn note_app_run() -> i32 {
            unsafe { note_app_dispatch(note_app_buffer()) }
        }

        #[cfg(not(test))]
        #[panic_handler]
        fn panic(_: &core::panic::PanicInfo<'_>) -> ! {
            #[cfg(target_arch = "wasm32")]
            core::arch::wasm32::unreachable();
            #[cfg(not(target_arch = "wasm32"))]
            loop { core::hint::spin_loop(); }
        }
    };
}
