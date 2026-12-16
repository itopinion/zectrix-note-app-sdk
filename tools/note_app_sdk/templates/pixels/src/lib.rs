#![no_std]

use note_app_sdk::{
    self as note, Call, Error, Rect, Result, Session, CLOSE, GRAY4, REDRAW, START, TOUCH,
    TOUCH_CANCEL, TOUCH_DOWN, TOUCH_UP,
};

const ROWS: u32 = 32;
const MAX_WIDTH: u32 = 800;
const TILE: Rect = Rect { x: 23, y: 107, width: 149, height: 69 };
const STRIPE: Rect = Rect { x: 23, y: 24, width: 277, height: 18 };
const MARK: Rect = Rect { x: 23, y: 63, width: 85, height: 12 };

struct Demo {
    frame: u32,
    toggled: bool,
    pressed: bool,
    pixels: [u8; (ROWS * MAX_WIDTH / 4) as usize],
}

impl Demo {
    const EMPTY: Self = Self {
        frame: 0,
        toggled: false,
        pressed: false,
        pixels: [0; (ROWS * MAX_WIDTH / 4) as usize],
    };

    fn pixel(&self, x: u32, y: u32, bits: u32) -> u8 {
        if contains(STRIPE, x, y) {
            return 0;
        }
        if contains(TILE, x, y) {
            if !self.toggled || x < TILE.x + 3 || x >= TILE.x + TILE.width - 3 ||
                y < TILE.y + 3 || y >= TILE.y + TILE.height - 3
            {
                return 0;
            }
            return if bits == GRAY4 { 2 } else { 1 };
        }
        if contains(MARK, x, y) && ((x - MARK.x) / 9) % 2 == 0 {
            return 0;
        }
        (1u8 << bits) - 1
    }

    fn render(&mut self, session: &mut Session<'_>, area: Rect) -> Result {
        let bits = session.pixel_format();
        if !matches!(bits, note::MONO | GRAY4) || area.width > MAX_WIDTH {
            return Err(Error::Invalid);
        }
        self.frame = self.frame.checked_add(1).ok_or(Error::Full)?;
        session.frame_begin(self.frame)?;
        let stride = (area.width * bits).div_ceil(8);
        let mut y = area.y;
        let end = y + area.height;
        while y < end {
            let rows = ROWS.min(end - y);
            let bytes = (rows * stride) as usize;
            self.pixels[..bytes].fill(0);
            for row in 0..rows {
                for x in 0..area.width {
                    let pixel = self.pixel(area.x + x, y + row, bits);
                    let bit = x * bits;
                    self.pixels[(row * stride + bit / 8) as usize] |= pixel << (8 - bits - bit % 8);
                }
            }
            session.frame_write(
                self.frame,
                Rect { y, height: rows, ..area },
                stride,
                &self.pixels[..bytes],
            )?;
            y += rows;
        }
        session.frame_commit(self.frame)
    }

    fn event(&mut self, session: &mut Session<'_>) -> Result {
        match session.event() {
            START | REDRAW => {
                if session.event() == START {
                    self.frame = 0;
                    self.toggled = false;
                    session.use_pointer_events()?;
                }
                self.pressed = false;
                self.render(
                    session,
                    Rect { x: 0, y: 0, width: session.width(), height: session.height() },
                )
            }
            TOUCH => {
                if let Some((phase, x, y)) = session.touch() {
                    let inside = contains(TILE, x, y);
                    if phase == TOUCH_DOWN {
                        self.pressed = inside;
                    } else if phase == TOUCH_CANCEL {
                        self.pressed = false;
                    } else if phase == TOUCH_UP && core::mem::take(&mut self.pressed) && inside {
                        self.toggled = !self.toggled;
                        return self.render(session, TILE);
                    }
                }
                Ok(())
            }
            CLOSE => Ok(()),
            _ => Ok(()),
        }
    }
}

fn contains(area: Rect, x: u32, y: u32) -> bool {
    x >= area.x && x - area.x < area.width && y >= area.y && y - area.y < area.height
}

static mut DEMO: Demo = Demo::EMPTY;
static mut ACTIVE: bool = false;

#[no_mangle]
unsafe extern "C" fn note_app_dispatch(call: *mut Call) -> i32 {
    // The NOTE UI task and the Wasm worker each invoke one callback at a time.
    let demo = unsafe { &mut *core::ptr::addr_of_mut!(DEMO) };
    let active = unsafe { &mut *core::ptr::addr_of_mut!(ACTIVE) };
    note::dispatch(unsafe { &mut *call }, active, |session| demo.event(session))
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
    // Native has a callback watchdog. Wasm traps immediately.
    #[cfg(target_arch = "wasm32")]
    core::arch::wasm32::unreachable();
    #[cfg(not(target_arch = "wasm32"))]
    loop {
        core::hint::spin_loop();
    }
}
