#![forbid(unsafe_code)]

use note_app_sdk::{
    FileScope, HttpMethod, HttpRequest, HttpStream, Level, PageCursor,
    RequestId, Result, ServiceOp, ServiceReply, ServiceStatus, Session, REDRAW, SERVICE_RESULT, START,
};
use crate::support::{Canvas, Click, Demo, Rect, Text, rect, string};

const BEGIN_HASH: u32 = 2_166_136_261;

#[derive(Clone, Copy)]
pub struct SyncApp {
    request: Option<RequestId>,
    stream: Option<HttpStream>,
    offset: u32,
    block_size: u32,
    current_hash: u32,
    saved_hash: Option<u32>,
    cache_bytes: u32,
    time: u32,
    todos: u32,
    memo_bytes: u32,
    end_after_write: bool,
}

impl SyncApp {
    fn local(&mut self, host: &mut Session<'_>) -> Result {
        self.offset = 0;
        self.current_hash = BEGIN_HASH;
        self.request = Some(host.file_read(FileScope::OwnData, string(2)?, 0, 1024)?);
        Ok(())
    }

    fn open(&mut self, host: &mut Session<'_>, url: usize) -> Result {
        self.offset = 0;
        self.current_hash = BEGIN_HASH;
        self.request = Some(host.http_open(HttpRequest {
            method: HttpMethod::Get,
            url: string(url)?,
            headers: &[],
            body: &[],
            timeout_ms: 8_000,
        })?);
        Ok(())
    }

    fn next(&mut self, host: &mut Session<'_>) -> Result {
        if let Some(stream) = self.stream {
            self.request = Some(host.http_read(stream, 1024)?);
        }
        Ok(())
    }

    fn close(&mut self, host: &mut Session<'_>) -> Result {
        if let Some(stream) = self.stream.take() {
            host.http_close(stream)?;
        }
        self.request = None;
        Ok(())
    }

    fn consume(&mut self, data: &[u8]) {
        for &byte in data {
            self.current_hash ^= u32::from(byte);
            self.current_hash = self.current_hash.wrapping_mul(16_777_619);
        }
    }

    fn service(&mut self, reply: ServiceReply<'_>, host: &mut Session<'_>) -> Result {
        if self.request != Some(reply.id()) {
            if !reply.status().is_ok() {
                return Ok(());
            }
            match reply.operation() {
                ServiceOp::CLOCK_READ => {
                    let clock = reply.clock()?;
                    if let Some(utc) = clock.utc_seconds {
                        let minutes = (utc.div_euclid(60) + i64::from(clock.utc_offset_minutes)).rem_euclid(24 * 60) as u32;
                        self.time = 100 * (minutes / 60) + minutes % 60;
                    }
                }
                ServiceOp::TODO_LIST => self.todos = u32::from(reply.todo()?.is_some()),
                ServiceOp::MEMO_LIST => {
                    if let Some(memo) = reply.memo()? {
                        host.memo_read(memo.id, 0, reply.next()?)?;
                    }
                }
                ServiceOp::MEMO_READ => self.memo_bytes = reply.memo_text()?.len() as u32,
                _ => {}
            }
            return Ok(());
        }
        let kind = reply.operation();
        if !reply.status().is_ok() && !(kind == ServiceOp::FILE_TRUNCATE && reply.status() == ServiceStatus::NOT_FOUND) {
            self.close(host)?;
            return host.log(Level::Warn, string(15)?);
        }
        self.request = None;
        match kind {
            ServiceOp::HTTP_OPEN => {
                let response = reply.http_response()?;
                self.stream = Some(response.stream);
                if !(200..300).contains(&response.status_code) {
                    self.close(host)?;
                    return host.log(Level::Warn, string(15)?);
                }
                self.request = Some(host.file_truncate(FileScope::OwnData, string(2)?, 0)?);
            }
            ServiceOp::FILE_TRUNCATE => self.next(host)?,
            ServiceOp::HTTP_READ => {
                if reply.data().is_empty() && reply.eof() {
                    self.cache_bytes = self.offset;
                    self.saved_hash = Some(self.current_hash);
                    self.close(host)?;
                    host.log(Level::Info, string(11)?)?;
                } else {
                    self.consume(reply.data());
                    self.block_size = reply.data().len() as u32;
                    self.end_after_write = reply.eof();
                    self.request = Some(host.file_write(FileScope::OwnData, string(2)?,
                                                       u64::from(self.offset), reply.data())?);
                }
            }
            ServiceOp::FILE_WRITE => {
                self.offset = self.offset.saturating_add(self.block_size);
                self.cache_bytes = self.offset;
                if self.end_after_write {
                    self.saved_hash = Some(self.current_hash);
                    self.close(host)?;
                    host.log(Level::Info, string(11)?)?;
                } else {
                    self.next(host)?;
                }
            }
            ServiceOp::FILE_READ => {
                self.consume(reply.data());
                self.offset = self.offset.saturating_add(reply.data().len() as u32);
                self.cache_bytes = self.offset;
                if reply.eof() {
                    let notice = if self.saved_hash == Some(self.current_hash) { 12 } else { 13 };
                    host.log(Level::Info, string(notice)?)?;
                } else {
                    self.request = Some(host.file_read(FileScope::OwnData, string(2)?,
                                                      u64::from(self.offset), 1024)?);
                }
            }
            _ => {}
        }
        Ok(())
    }
}

impl SyncApp {
    pub const INITIAL: Self = Self {
        request: None, stream: None, offset: 0, block_size: 0, current_hash: BEGIN_HASH, saved_hash: None,
        cache_bytes: 0, time: 0, todos: 0, memo_bytes: 0, end_after_write: false,
    };
}

fn button(width: u32, index: usize) -> Rect {
    let column = (width - 48) / 2;
    rect(24 + (index % 2) as i32 * column as i32, 228 + (index / 2) as i32 * 58, column - 8, 45)
}

impl Demo for SyncApp {
    fn event(&mut self, host: &mut Session<'_>, click: Option<Click>) -> Result<bool> {
        match host.event() {
            START => {
                *self = Self::INITIAL;
                host.clock_read()?;
                host.todo_list(PageCursor::FIRST)?;
                host.memo_list(PageCursor::FIRST)?;
            }
            SERVICE_RESULT => {
                let mut bytes = [0; 2048];
                self.service(host.copy_service_reply(&mut bytes)?, host)?;
                return Ok(true);
            }
            REDRAW => return Ok(true),
            _ => {}
        }
        let Some(click) = click else { return Ok(false) };
        let width = host.width();
        if click.inside(button(width, 3)) {
            if let Some(id) = self.request {
                host.cancel_request(id)?;
            }
            self.close(host)?;
            host.log(Level::Info, string(14)?)?;
        } else if self.request.is_none() {
            if click.inside(button(width, 0)) {
                self.open(host, 0)?;
            } else if click.inside(button(width, 1)) {
                self.local(host)?;
            } else if click.inside(button(width, 2)) {
                self.open(host, 1)?;
            }
        }
        Ok(false)
    }

    fn draw(&self, canvas: &mut Canvas<'_>, width: u32, _: u32) -> Result {
        for (i, value) in [self.cache_bytes, self.time, self.todos, self.memo_bytes].into_iter().enumerate() {
            let mut label = Text::new();
            label.push(string(3 + i)?)?;
            label.decimal(value)?;
            canvas.label(rect(24, 20 + i as i32 * 47, width - 48, 43), label.as_str());
        }
        for i in 0..4 {
            canvas.button(button(width, i), string(7 + i)?);
        }
        Ok(())
    }
}
