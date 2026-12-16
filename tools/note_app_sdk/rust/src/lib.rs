#![no_std]

use core::mem::{offset_of, size_of};
mod heap;
pub mod icons;
mod services;
pub use services::*;

const MAX_REQUESTS: usize = 4;
const STATE_BYTES: usize = 192;

pub const VERSION: u32 = 4;
pub const START: u32 = 0;
pub const REDRAW: u32 = 2;
pub const CLOSE: u32 = 3;
pub const TIMER: u32 = 4;
pub const SERVICE_RESULT: u32 = 5;
pub const TOUCH: u32 = 6;
pub const KEY: u32 = 7;
pub const SUSPEND: u32 = 8;
pub const FRAME_RESULT: u32 = 9;
pub const TAP: u32 = 1;
pub const TOUCH_DOWN: u32 = 4;
pub const TOUCH_MOVE: u32 = 5;
pub const TOUCH_UP: u32 = 6;
pub const TOUCH_CANCEL: u32 = 7;

pub const KEY_UP: u32 = 1;
pub const KEY_DOWN: u32 = 2;
pub const KEY_CONFIRM: u32 = 3;
pub const KEY_BACK: u32 = 4;

pub const MONO: u32 = 1;
pub const GRAY4: u32 = 2;
pub const DISPLAYED: u32 = 1;
pub const SUPERSEDED: u32 = 2;
pub const CLOSED: u32 = 3;
pub const FAILED: u32 = 4;

const BEGIN: u32 = 1;
const COMMIT: u32 = 2;
const CANCEL: u32 = 4;
const BLOCKS: usize = 32;
const PIXEL_BYTES: usize = 98_304;
const RX_BYTES: usize = 2_048;
const TX_BYTES: usize = 4_096;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(i32)]
pub enum Error {
    Invalid = -1,
    Inactive = -2,
    Full = -3,
    InvalidText = -4,
    NoMemory = -5,
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Level { Info = 1, Warn, Error }

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum Chrome { Full = 0, Status, Title }

pub type Result<T = ()> = core::result::Result<T, Error>;

#[derive(Clone, Copy)]
#[repr(C)]
struct Log {
    level: u32,
    text: [u8; 64],
}

#[derive(Clone, Copy)]
#[repr(C)]
struct PixelBlock {
    x: u32,
    y: u32,
    width: u32,
    height: u32,
    stride: u32,
    offset: u32,
}

#[derive(Clone, Copy)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

#[doc(hidden)]
#[repr(C)]
pub struct Call {
    version: u32,
    size: u32,
    event: u32,
    result: i32,
    width: u32,
    height: u32,
    layout_generation: u32,
    pixel_format: u32,
    orientation: u32,
    origin_x: u32,
    origin_y: u32,
    screen_width: u32,
    screen_height: u32,
    input_kind: u32,
    input_x: u32,
    input_y: u32,
    input_key: u32,
    frame_result_id: u32,
    frame_result_status: u32,
    request_base: u32,
    request_limit: u32,
    request_count: u32,
    block_count: u32,
    frame_id: u32,
    frame_flags: u32,
    timer_op: u32,
    timer_delay_ms: u32,
    log_count: u32,
    native_alloc: u32,
    native_free: u32,
    heap_limit: u32,
    output_flags: u32,
    service_result: ServiceWord,
    requests: [ServiceWord; MAX_REQUESTS],
    logs: [Log; 4],
    blocks: [PixelBlock; BLOCKS],
    rx: [u8; RX_BYTES],
    tx: [u8; TX_BYTES],
    pixels: [u8; PIXEL_BYTES],
}

const _: () = {
    assert!(size_of::<ServiceWord>() == 40);
    assert!(size_of::<Log>() == 68);
    assert!(size_of::<PixelBlock>() == 24);
    assert!(offset_of!(Call, layout_generation) == 24);
    assert!(offset_of!(Call, frame_id) == 92);
    assert!(offset_of!(Call, native_alloc) == 112);
    assert!(offset_of!(Call, service_result) == 128);
    assert!(offset_of!(Call, requests) == 168);
    assert!(offset_of!(Call, logs) == 328);
    assert!(offset_of!(Call, blocks) == 600);
    assert!(offset_of!(Call, rx) == 1368);
    assert!(offset_of!(Call, tx) == 3416);
    assert!(offset_of!(Call, pixels) == 7512);
    assert!(size_of::<Call>() == 105816);
};

impl Call {
    // Each field accepts every bit pattern, so an all-zero exchange is valid storage.
    pub const EMPTY: Self = unsafe { core::mem::zeroed() };
}

pub struct Session<'a> {
    call: &'a mut Call,
    pixel_end: usize,
    tx_used: usize,
}

impl Session<'_> {
    pub fn event(&self) -> u32 { self.call.event }
    pub fn layout_generation(&self) -> u32 { self.call.layout_generation }
    pub fn pixel_format(&self) -> u32 { self.call.pixel_format }
    pub fn width(&self) -> u32 { self.call.width }
    pub fn height(&self) -> u32 { self.call.height }

    pub fn touch(&self) -> Option<(u32, u32, u32)> {
        (self.call.event == TOUCH).then_some((self.call.input_kind, self.call.input_x, self.call.input_y))
    }

    /// Use on START to receive individual contact phases.
    pub fn use_pointer_events(&mut self) -> Result {
        if self.event() != START {
            return Err(Error::Invalid);
        }
        self.call.output_flags |= 1;
        Ok(())
    }

    /// Request the system chrome for this page. REDRAW reports the new content bounds.
    pub fn set_chrome(&mut self, mode: Chrome) -> Result {
        if matches!(self.event(), CLOSE | SUSPEND) {
            return Err(Error::Invalid);
        }
        self.call.output_flags = (self.call.output_flags & !(2 | 12)) | 2 | ((mode as u32) << 2);
        Ok(())
    }

    /// Consume a global Back key after returning within the app.
    pub fn handle_back(&mut self) -> Result {
        if self.key() != Some(KEY_BACK) {
            return Err(Error::Invalid);
        }
        self.call.output_flags |= 16;
        Ok(())
    }

    /// Request exit to the app overview after this callback returns successfully.
    pub fn request_exit(&mut self) -> Result {
        if matches!(self.event(), CLOSE | SUSPEND) || self.key() == Some(KEY_BACK) {
            return Err(Error::Invalid);
        }
        self.call.output_flags |= 64;
        Ok(())
    }

    pub fn key(&self) -> Option<u32> {
        (self.call.event == KEY).then_some(self.call.input_key)
    }

    pub fn screen_size(&self) -> (u32, u32) {
        (self.call.screen_width, self.call.screen_height)
    }

    pub fn origin(&self) -> (u32, u32) {
        (self.call.origin_x, self.call.origin_y)
    }

    pub fn orientation(&self) -> u32 { self.call.orientation }

    pub fn set_timer(&mut self, delay_ms: u32) -> Result {
        if !(1..=2_147_483_647).contains(&delay_ms) || matches!(self.event(), CLOSE | SUSPEND) {
            return Err(Error::Invalid);
        }
        self.call.timer_op = 1;
        self.call.timer_delay_ms = delay_ms;
        Ok(())
    }

    pub fn cancel_timer(&mut self) -> Result {
        if matches!(self.event(), CLOSE | SUSPEND) {
            return Err(Error::Invalid);
        }
        self.call.timer_op = 2;
        self.call.timer_delay_ms = 0;
        Ok(())
    }

    pub fn log(&mut self, level: Level, message: &str) -> Result {
        let slot = self.call.log_count as usize;
        let entry = self.call.logs.get_mut(slot).ok_or(Error::Full)?;
        if message.is_empty() || message.len() >= entry.text.len() || message.contains('\0') {
            return Err(Error::InvalidText);
        }
        entry.level = level as u32;
        entry.text[..message.len()].copy_from_slice(message.as_bytes());
        entry.text[message.len()] = 0;
        self.call.log_count += 1;
        Ok(())
    }

    pub fn restore_state(&self) -> &[u8] {
        if self.event() != START {
            return &[];
        }
        let Some(length) = self.call.service_result.restore_length() else { return &[] };
        if length > STATE_BYTES {
            return &[];
        }
        &self.call.rx[..length]
    }

    pub fn save_state(&mut self, state: &[u8]) -> Result {
        if self.event() != SUSPEND || state.len() > STATE_BYTES {
            return Err(Error::Invalid);
        }
        self.call.tx[..state.len()].copy_from_slice(state);
        self.call.service_result = ServiceWord::saved_state(state.len() as u32);
        Ok(())
    }

    /// The reply borrows the callback receive area until the next mutable access.
    pub fn service_reply(&self) -> Result<ServiceReply<'_>> {
        if self.event() != SERVICE_RESULT {
            return Err(Error::Invalid);
        }
        ServiceReply::new(self.call.service_result, &self.call.rx)
    }

    /// Copy the reply into caller storage so a follow-up can use that data.
    pub fn copy_service_reply<'a>(&self, storage: &'a mut [u8]) -> Result<ServiceReply<'a>> {
        self.service_reply()?.copy_into(storage)
    }

    pub fn frame_result(&self) -> Option<(u32, u32)> {
        (self.call.event == FRAME_RESULT).then_some((self.call.frame_result_id, self.call.frame_result_status))
    }

    fn select_frame(&mut self, id: u32) -> Result {
        if id == 0 || (self.call.frame_id != 0 && self.call.frame_id != id) ||
            matches!(self.call.event, CLOSE | SUSPEND) || self.call.frame_flags & (COMMIT | CANCEL) != 0
        {
            return Err(Error::Invalid);
        }
        self.call.frame_id = id;
        Ok(())
    }

    pub fn frame_begin(&mut self, id: u32) -> Result {
        if self.call.frame_id != 0 {
            return Err(Error::Invalid);
        }
        self.select_frame(id)?;
        self.call.frame_flags = BEGIN;
        Ok(())
    }

    /// Copies a packed block, allowing immediate reuse of its source.
    pub fn frame_write(&mut self, id: u32, rect: Rect, stride: u32, pixels: &[u8]) -> Result {
        if rect.width == 0 || rect.height == 0 ||
            rect.x >= self.width() || rect.width > self.width() - rect.x ||
            rect.y >= self.height() || rect.height > self.height() - rect.y ||
            !matches!(self.pixel_format(), MONO | GRAY4)
        {
            return Err(Error::Invalid);
        }
        let row_bytes = (u64::from(rect.width) * u64::from(self.pixel_format())).div_ceil(8);
        if u64::from(stride) < row_bytes {
            return Err(Error::Invalid);
        }
        let bytes = u64::from(rect.height - 1) * u64::from(stride) + row_bytes;
        if bytes > pixels.len() as u64 {
            return Err(Error::Invalid);
        }
        let slot = self.call.block_count as usize;
        if slot >= BLOCKS || bytes > (PIXEL_BYTES - self.pixel_end) as u64 {
            return Err(Error::Full);
        }
        self.select_frame(id)?;
        let end = self.pixel_end + bytes as usize;
        self.call.pixels[self.pixel_end..end].copy_from_slice(&pixels[..bytes as usize]);
        self.call.blocks[slot] = PixelBlock {
            x: rect.x, y: rect.y, width: rect.width, height: rect.height, stride,
            offset: self.pixel_end as u32,
        };
        self.call.block_count += 1;
        self.pixel_end = end;
        Ok(())
    }

    pub fn frame_commit(&mut self, id: u32) -> Result {
        self.select_frame(id)?;
        self.call.frame_flags |= COMMIT;
        Ok(())
    }

    pub fn frame_cancel(&mut self, id: u32) -> Result {
        self.select_frame(id)?;
        if self.call.frame_flags & BEGIN != 0 {
            self.call.frame_id = 0;
            self.call.frame_flags = 0;
        } else {
            self.call.frame_flags = CANCEL;
        }
        self.call.block_count = 0;
        self.pixel_end = 0;
        Ok(())
    }
}

/// Dispatches an event and stores its status for the host.
#[doc(hidden)]
pub fn dispatch(call: &mut Call, active: &mut bool, callback: impl FnOnce(&mut Session<'_>) -> Result) -> i32 {
    if call.version != VERSION || call.size as usize != size_of::<Call>() {
        return Error::Invalid as i32;
    }
    let starting = call.event == START;
    let result = if call.event == 1 || call.event > FRAME_RESULT {
        Err(Error::Invalid)
    } else if starting == *active {
        Err(if starting { Error::Invalid } else { Error::Inactive })
    } else {
        callback(&mut Session { call, pixel_end: 0, tx_used: 0 })
    };
    if call.event == CLOSE {
        *active = false;
    } else if starting && result.is_ok() {
        *active = true;
    }
    call.result = result.err().map_or(0, |error| error as i32);
    call.result
}
