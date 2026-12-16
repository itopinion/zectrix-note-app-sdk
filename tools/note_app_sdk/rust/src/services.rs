use crate::{Error, Result, Session, CLOSE, SUSPEND, MAX_REQUESTS, RX_BYTES, TX_BYTES};

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct RequestId(u32);

impl RequestId {
    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct HttpStream(u32);

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(transparent)]
pub struct AudioSession(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct ServiceOp(u32);

impl ServiceOp {
    pub fn get(self) -> u32 { self.0 }

    pub const CANCEL: Self = Self(1);
    pub const FILE_LIST: Self = Self(0x100);
    pub const FILE_STAT: Self = Self(0x101);
    pub const FILE_READ: Self = Self(0x102);
    pub const FILE_WRITE: Self = Self(0x103);
    pub const FILE_TRUNCATE: Self = Self(0x104);
    pub const FILE_MKDIR: Self = Self(0x105);
    pub const FILE_RENAME: Self = Self(0x106);
    pub const FILE_REMOVE: Self = Self(0x107);
    pub const HTTP_OPEN: Self = Self(0x200);
    pub const HTTP_READ: Self = Self(0x201);
    pub const HTTP_CLOSE: Self = Self(0x202);
    pub const AUDIO_START: Self = Self(0x300);
    pub const AUDIO_READ: Self = Self(0x301);
    pub const AUDIO_WRITE: Self = Self(0x302);
    pub const AUDIO_STOP: Self = Self(0x303);
    pub const CLOCK_READ: Self = Self(0x400);
    pub const MOTION_READ: Self = Self(0x401);
    pub const LED_SET: Self = Self(0x402);
    pub const TODO_LIST: Self = Self(0x500);
    pub const MEMO_LIST: Self = Self(0x501);
    pub const MEMO_READ: Self = Self(0x502);
    pub const LOCK_PUBLISH: Self = Self(0x600);
    pub const LOCK_REMOVE: Self = Self(0x601);
    pub const NOTIFY_SCHEDULE: Self = Self(0x602);
    pub const NOTIFY_CANCEL: Self = Self(0x603);
    pub const RESOURCE_LIST: Self = Self(0x700);
    pub const FONT_GLYPHS: Self = Self(0x701);
    pub const ICON_GLYPHS: Self = Self(0x702);
    pub const ASSET_STAT: Self = Self(0x703);
    pub const ASSET_READ: Self = Self(0x704);
    pub const ASSET_LIST: Self = Self(0x705);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(transparent)]
pub struct ServiceStatus(i32);

impl ServiceStatus {
    pub fn get(self) -> i32 { self.0 }

    pub const OK: Self = Self(0);
    pub const BUSY: Self = Self(2);
    pub const INVALID: Self = Self(3);
    pub const NOT_FOUND: Self = Self(4);
    pub const NOT_READY: Self = Self(5);
    pub const UNSUPPORTED: Self = Self(6);
    pub const LIMIT: Self = Self(7);
    pub const NO_MEMORY: Self = Self(8);
    pub const OFFLINE: Self = Self(9);
    pub const IO: Self = Self(10);
    pub const STALE: Self = Self(11);
    pub const CANCELLED: Self = Self(12);
    pub const UNCERTAIN: Self = Self(13);
    pub const EXHAUSTED: Self = Self(14);
    pub const TIMEOUT: Self = Self(15);

    pub fn is_ok(self) -> bool {
        self == Self::OK
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[repr(C)]
pub(super) struct ServiceWord {
    op: u32,
    id: u32,
    handle: u32,
    status: i32,
    flags: u32,
    arg0: u32,
    arg1: u32,
    arg2: u32,
    offset: u32,
    length: u32,
}

impl ServiceWord {
    const RESTORE_STATE: u32 = 0x604;

    pub(super) const EMPTY: Self = Self {
        op: 0, id: 0, handle: 0, status: 0, flags: 0, arg0: 0, arg1: 0, arg2: 0, offset: 0, length: 0,
    };

    const fn request(op: ServiceOp, handle: u32) -> Self {
        Self { op: op.0, handle, ..Self::EMPTY }
    }

    const fn arguments(mut self, arg0: u32, arg1: u32, arg2: u32) -> Self {
        self.arg0 = arg0;
        self.arg1 = arg1;
        self.arg2 = arg2;
        self
    }

    const fn scope(mut self, scope: FileScope) -> Self {
        self.flags = scope as u32;
        self
    }

    const fn position(self, offset: u64, arg2: u32) -> Self {
        self.arguments(offset as u32, (offset >> 32) as u32, arg2)
    }

    pub(super) const fn saved_state(length: u32) -> Self {
        Self { length, ..Self::EMPTY }
    }

    pub(super) fn restore_length(self) -> Option<usize> {
        (self.op == Self::RESTORE_STATE).then_some(self.length as usize)
    }
}

/// Read-only completion data borrowed for one app callback.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct ServiceReply<'a> {
    word: ServiceWord,
    bytes: &'a [u8],
}

impl<'a> ServiceReply<'a> {
    pub(super) fn new(word: ServiceWord, rx: &'a [u8]) -> Result<Self> {
        let offset = word.offset as usize;
        let length = word.length as usize;
        if word.op == 0 || word.id == 0 || word.status < 0 || word.status == 1 ||
            offset > rx.len() || length > rx.len() - offset {
            return Err(Error::Invalid);
        }
        let bytes = &rx[offset..offset + length];
        Ok(Self { word, bytes })
    }

    pub(super) fn copy_into(self, storage: &mut [u8]) -> Result<ServiceReply<'_>> {
        let bytes = storage.get_mut(..self.bytes.len()).ok_or(Error::Full)?;
        bytes.copy_from_slice(self.bytes);
        Ok(ServiceReply { word: self.word, bytes })
    }

    pub fn id(self) -> RequestId { RequestId(self.word.id) }
    pub fn operation(self) -> ServiceOp { ServiceOp(self.word.op) }
    pub fn status(self) -> ServiceStatus { ServiceStatus(self.word.status) }
    pub fn data(self) -> &'a [u8] { self.bytes }
    pub fn eof(self) -> bool { self.word.flags & 1 != 0 }

    pub fn file_metadata(self) -> Result<FileMetadata> {
        self.expect(ServiceOp::FILE_STAT)?;
        Ok(FileMetadata {
            size: join(self.word.arg0, self.word.arg1),
            is_directory: self.word.flags & 2 != 0,
        })
    }

    pub fn file_entry(self) -> Result<Option<FileEntry<'a>>> {
        self.expect(ServiceOp::FILE_LIST)?;
        if self.bytes.is_empty() && self.eof() {
            return Ok(None);
        }
        let name = read_text(self.bytes)?;
        Ok(Some(FileEntry {
            name, next: self.word.arg0,
            metadata: FileMetadata {
                size: join(self.word.arg1, self.word.arg2),
                is_directory: self.word.flags & 2 != 0,
            },
        }))
    }

    pub fn file_size(self) -> Result<u64> {
        self.expect(ServiceOp::FILE_READ)?;
        Ok(join(self.word.arg0, self.word.arg1))
    }

    pub fn http_response(self) -> Result<HttpResponse> {
        self.expect(ServiceOp::HTTP_OPEN)?;
        if self.word.handle == 0 || self.word.arg0 > 999 {
            return Err(Error::Invalid);
        }
        Ok(HttpResponse { stream: HttpStream(self.word.handle), status_code: self.word.arg0 as u16 })
    }

    pub fn audio_session(self) -> Result<AudioSession> {
        self.expect(ServiceOp::AUDIO_START)?;
        if self.word.handle == 0 {
            return Err(Error::Invalid);
        }
        Ok(AudioSession(self.word.handle))
    }

    pub fn pcm(self) -> Result<Pcm<'a>> {
        self.expect(ServiceOp::AUDIO_READ)?;
        if self.bytes.len() > RX_BYTES || self.bytes.len() % 2 != 0 {
            return Err(Error::Invalid);
        }
        Ok(Pcm { first_sample: join(self.word.arg0, self.word.arg1), bytes: self.bytes })
    }

    pub fn clock(self) -> Result<Clock> {
        self.expect(ServiceOp::CLOCK_READ)?;
        let [a, b, c, d, e, f, g, h, i, j, k, l, m, n, o, p] = *self.bytes else {
            return Err(Error::Invalid);
        };
        let utc = i64::from_le_bytes([a, b, c, d, e, f, g, h]);
        Ok(Clock {
            utc_seconds: (self.word.flags & 4 != 0).then_some(utc),
            monotonic_ms: u64::from_le_bytes([i, j, k, l, m, n, o, p]),
            utc_offset_minutes: self.word.arg0 as i32,
        })
    }

    pub fn motion(self) -> Result<Motion> {
        self.expect(ServiceOp::MOTION_READ)?;
        let [a, b, c, d, e, f, g, h] = *self.bytes else {
            return Err(Error::Invalid);
        };
        Ok(Motion {
            x_mg: self.word.arg0 as i32, y_mg: self.word.arg1 as i32, z_mg: self.word.arg2 as i32,
            monotonic_ms: u64::from_le_bytes([a, b, c, d, e, f, g, h]),
        })
    }

    pub fn next(self) -> Result<PageCursor> {
        if !self.status().is_ok() ||
            (self.operation() != ServiceOp::TODO_LIST && self.operation() != ServiceOp::MEMO_LIST) {
            return Err(Error::Invalid);
        }
        Ok(PageCursor { slot: self.word.arg0, revision: join(self.word.arg1, self.word.arg2) })
    }

    pub fn todo(self) -> Result<Option<Todo<'a>>> {
        self.expect(ServiceOp::TODO_LIST)?;
        if self.bytes.is_empty() && self.eof() {
            return Ok(None);
        }
        let [a, b, c, d, e, f, g, h, completed, title @ ..] = self.bytes else {
            return Err(Error::Invalid);
        };
        Ok(Some(Todo {
            id: u64::from_le_bytes([*a, *b, *c, *d, *e, *f, *g, *h]),
            completed: *completed != 0, title: read_text(title)?,
        }))
    }

    pub fn memo(self) -> Result<Option<Memo<'a>>> {
        self.expect(ServiceOp::MEMO_LIST)?;
        if self.bytes.is_empty() && self.eof() {
            return Ok(None);
        }
        let [a, b, c, d, title @ ..] = self.bytes else {
            return Err(Error::Invalid);
        };
        Ok(Some(Memo { id: MemoId(u32::from_le_bytes([*a, *b, *c, *d])), title: read_text(title)? }))
    }

    pub fn resource_faces(self) -> Result<impl Iterator<Item = FaceInfo> + 'a> {
        self.expect(ServiceOp::RESOURCE_LIST)?;
        if self.bytes.len() % 8 != 0 || self.bytes.len() / 8 != self.word.arg0 as usize {
            return Err(Error::Invalid);
        }
        Ok(self.bytes.chunks_exact(8).map(|row| FaceInfo {
            size_px: le16(row, 0), weight: le16(row, 2),
            line_height: le16(row, 4), baseline: le16(row, 6),
        }))
    }

    pub fn glyphs(self) -> Result<GlyphBatch<'a>> {
        if ![ServiceOp::FONT_GLYPHS, ServiceOp::ICON_GLYPHS].contains(&self.operation()) ||
            !self.status().is_ok() || !(1..=16).contains(&self.word.arg2)
        {
            return Err(Error::Invalid);
        }
        Ok(GlyphBatch {
            line_height: u16::try_from(self.word.arg0).map_err(|_| Error::Invalid)?,
            baseline: u16::try_from(self.word.arg1).map_err(|_| Error::Invalid)?,
            remaining: self.word.arg2 as u8,
            bytes: self.bytes,
        })
    }

    pub fn asset_metadata(self) -> Result<AssetMetadata> {
        self.expect(ServiceOp::ASSET_STAT)?;
        let digest = self.bytes.try_into().map_err(|_| Error::Invalid)?;
        Ok(AssetMetadata { size: self.word.arg0, sha256: digest })
    }

    pub fn asset_chunk(self) -> Result<AssetChunk<'a>> {
        self.expect(ServiceOp::ASSET_READ)?;
        Ok(AssetChunk { size: self.word.arg0, eof: self.eof(), data: self.bytes })
    }

    pub fn asset_entry(self) -> Result<Option<AssetEntry<'a>>> {
        self.expect(ServiceOp::ASSET_LIST)?;
        if self.bytes.is_empty() && self.eof() {
            return Ok(None);
        }
        Ok(Some(AssetEntry {
            path: read_text(self.bytes)?, size: self.word.arg1,
            next: (!self.eof()).then_some(self.word.arg0),
        }))
    }

    pub fn memo_text(self) -> Result<&'a str> {
        self.expect(ServiceOp::MEMO_READ)?;
        read_text(self.bytes)
    }

    fn expect(self, op: ServiceOp) -> Result {
        if self.operation() != op || !self.status().is_ok() {
            return Err(Error::Invalid);
        }
        Ok(())
    }
}

fn le16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn le32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([bytes[offset], bytes[offset + 1], bytes[offset + 2], bytes[offset + 3]])
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum ResourceKind { Font = 0, Icon }

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum FontWeight { Regular = 0, Bold }

pub struct FaceInfo {
    pub size_px: u16,
    pub weight: u16,
    pub line_height: u16,
    pub baseline: u16,
}

pub struct Glyph<'a> {
    pub requested_id: u32,
    pub rendered_id: u32,
    pub width: u16,
    pub height: u16,
    pub advance_q4: u16,
    pub bearing_x: i16,
    pub bearing_y: i16,
    pub bitmap: &'a [u8],
}

pub struct GlyphBatch<'a> {
    pub line_height: u16,
    pub baseline: u16,
    remaining: u8,
    bytes: &'a [u8],
}

impl<'a> GlyphBatch<'a> {
    pub fn count(&self) -> usize { self.remaining as usize }
}

impl<'a> Iterator for GlyphBatch<'a> {
    type Item = Result<Glyph<'a>>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.remaining == 0 {
            return None;
        }
        self.remaining -= 1;
        let item = self.parse_glyph();
        if item.is_err() {
            self.remaining = 0;
        }
        Some(item)
    }
}

impl<'a> GlyphBatch<'a> {
    fn parse_glyph(&mut self) -> Result<Glyph<'a>> {
        let header = self.bytes.get(..20).ok_or(Error::Invalid)?;
        let width = le16(header, 8);
        let height = le16(header, 10);
        let length = usize::from(le16(header, 18));
        let (bitmap, remainder) = self.bytes[20..].split_at_checked(length).ok_or(Error::Invalid)?;
        if length != usize::from(width).div_ceil(8) * usize::from(height) ||
            (self.remaining == 0 && !remainder.is_empty())
        {
            return Err(Error::Invalid);
        }
        self.bytes = remainder;
        Ok(Glyph {
            requested_id: le32(header, 0), rendered_id: le32(header, 4), width, height,
            advance_q4: le16(header, 12), bearing_x: le16(header, 14) as i16,
            bearing_y: le16(header, 16) as i16, bitmap,
        })
    }
}

pub struct AssetMetadata {
    pub size: u32,
    pub sha256: [u8; 32],
}

pub struct AssetEntry<'a> {
    pub path: &'a str,
    pub size: u32,
    pub next: Option<u32>,
}

pub struct AssetChunk<'a> {
    pub size: u32,
    pub eof: bool,
    pub data: &'a [u8],
}

fn join(lo: u32, hi: u32) -> u64 {
    u64::from(lo) | (u64::from(hi) << 32)
}

fn read_text(bytes: &[u8]) -> Result<&str> {
    core::str::from_utf8(bytes).map_err(|_| Error::InvalidText)
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum FileScope {
    Card = 0,
    OwnData = 1,
}

pub struct FileMetadata {
    pub size: u64,
    pub is_directory: bool,
}

pub struct FileEntry<'a> {
    pub name: &'a str,
    pub metadata: FileMetadata,
    pub next: u32,
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum HttpMethod { Get = 0, Post, Put, Patch, Delete, Head }

pub struct HttpRequest<'a> {
    pub method: HttpMethod,
    pub url: &'a str,
    pub headers: &'a [(&'a str, &'a str)],
    pub body: &'a [u8],
    pub timeout_ms: u32,
}

pub struct HttpResponse {
    pub stream: HttpStream,
    pub status_code: u16,
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum AudioMode { Capture = 0, Playback }

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum AudioStop { Drain = 0, Discard }

pub struct Pcm<'a> {
    pub first_sample: u64,
    bytes: &'a [u8],
}

impl<'a> Pcm<'a> {
    pub const SAMPLE_RATE: u32 = 16_000;
    pub const MAX_READ_BLOCKS: u32 = 4;

    pub fn bytes(&self) -> &'a [u8] { self.bytes }
    pub fn samples(&self) -> impl Iterator<Item = i16> + 'a {
        self.bytes.chunks_exact(2).filter_map(|chunk| match chunk {
            [lo, hi] => Some(i16::from_le_bytes([*lo, *hi])),
            _ => None,
        })
    }
}

#[derive(Clone, Copy)]
#[repr(u32)]
pub enum LedColor { Off = 0, Red, Green, Blue, Amber }

pub struct Clock {
    pub utc_seconds: Option<i64>,
    pub monotonic_ms: u64,
    pub utc_offset_minutes: i32,
}

pub struct Motion {
    pub x_mg: i32,
    pub y_mg: i32,
    pub z_mg: i32,
    pub monotonic_ms: u64,
}

#[derive(Clone, Copy)]
pub struct PageCursor {
    slot: u32,
    revision: u64,
}

impl PageCursor {
    pub const FIRST: Self = Self { slot: 0, revision: 0 };

    pub fn ended(self) -> bool { self.slot == 0 && self.revision != 0 }
}

pub struct Todo<'a> {
    pub id: u64,
    pub completed: bool,
    pub title: &'a str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct MemoId(u32);

pub struct Memo<'a> {
    pub id: MemoId,
    pub title: &'a str,
}

/// One scheduled item under a stable lock-screen source.
pub struct LockOccurrence<'a> {
    pub occurrence_id: u32,
    pub starts_utc: u32,
    pub expires_utc: u32,
    pub label: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
}

pub struct NotificationSchedule<'a> {
    pub due_utc: u32,
    pub title: &'a str,
    pub detail: &'a str,
}

fn lock_text_len(value: &str, allow_empty: bool) -> Result<u8> {
    if (!allow_empty && value.is_empty()) || value.len() > 63 {
        return Err(Error::InvalidText);
    }
    Ok(value.len() as u8)
}

fn path_bytes(path: &str, root_allowed: bool) -> Result<&[u8]> {
    if (!root_allowed && path.is_empty()) || path.len() > 768 ||
        path.as_bytes().iter().any(|&byte| byte < 32) {
        return Err(Error::Invalid);
    }
    Ok(path.as_bytes())
}

impl Session<'_> {
    #[cfg_attr(target_arch = "xtensa", inline(always))]
    fn request_slot(&self) -> Result<(usize, RequestId)> {
        let slot = self.call.request_count as usize;
        if matches!(self.event(), CLOSE | SUSPEND) {
            return Err(Error::Invalid);
        }
        if slot >= MAX_REQUESTS || slot as u32 >= self.call.request_limit {
            return Err(Error::Full);
        }
        let base = self.call.request_base;
        if base == 0 || base > u32::MAX - slot as u32 {
            return Err(Error::Full);
        }
        Ok((slot, RequestId(base + slot as u32)))
    }

    #[cfg_attr(target_arch = "xtensa", inline(always))]
    fn submit(&mut self, mut request: ServiceWord, payload: &[&[u8]]) -> Result<RequestId> {
        let (slot, id) = self.request_slot()?;
        (request.offset, request.length) = self.write_payload(payload)?;
        request.id = id.0;
        *self.call.requests.get_mut(slot).ok_or(Error::Full)? = request;
        self.call.request_count += 1;
        Ok(id)
    }

    fn write_payload(&mut self, payload: &[&[u8]]) -> Result<(u32, u32)> {
        let length = payload.iter().try_fold(0usize, |total, part| total.checked_add(part.len()))
            .filter(|&length| length <= TX_BYTES - self.tx_used).ok_or(Error::Full)?;
        let start = self.tx_used;
        for part in payload {
            let end = self.tx_used + part.len();
            self.call.tx[self.tx_used..end].copy_from_slice(part);
            self.tx_used = end;
        }
        Ok((start as u32, length as u32))
    }

    pub fn cancel_request(&mut self, id: RequestId) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::CANCEL, id.0), &[])
    }

    pub fn file_list(&mut self, scope: FileScope, path: &str, cursor: u32) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::FILE_LIST, 0).scope(scope).arguments(cursor, 0, 0),
                    &[path_bytes(path, true)?])
    }

    pub fn file_stat(&mut self, scope: FileScope, path: &str) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::FILE_STAT, 0).scope(scope), &[path_bytes(path, true)?])
    }

    pub fn file_read(&mut self, scope: FileScope, path: &str, offset: u64, count: u32) -> Result<RequestId> {
        if !(1..=RX_BYTES as u32).contains(&count) {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::FILE_READ, 0).scope(scope).position(offset, count),
                    &[path_bytes(path, false)?])
    }

    pub fn file_write(&mut self, scope: FileScope, path: &str, offset: u64, bytes: &[u8]) -> Result<RequestId> {
        if bytes.is_empty() || bytes.len() > RX_BYTES {
            return Err(Error::Invalid);
        }
        let path = path_bytes(path, false)?;
        self.submit(ServiceWord::request(ServiceOp::FILE_WRITE, 0).scope(scope).position(offset, 0),
                    &[&(path.len() as u16).to_le_bytes(), path, bytes])
    }

    pub fn file_truncate(&mut self, scope: FileScope, path: &str, size: u64) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::FILE_TRUNCATE, 0).scope(scope).position(size, 0),
                    &[path_bytes(path, false)?])
    }

    pub fn file_mkdir(&mut self, scope: FileScope, path: &str) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::FILE_MKDIR, 0).scope(scope), &[path_bytes(path, false)?])
    }

    pub fn file_rename(&mut self, scope: FileScope, from: &str, to: &str) -> Result<RequestId> {
        let from = path_bytes(from, false)?;
        self.submit(ServiceWord::request(ServiceOp::FILE_RENAME, 0).scope(scope),
                    &[&(from.len() as u16).to_le_bytes(), from, path_bytes(to, false)?])
    }

    pub fn file_remove(&mut self, scope: FileScope, path: &str) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::FILE_REMOVE, 0).scope(scope), &[path_bytes(path, false)?])
    }

    pub fn http_open(&mut self, request: HttpRequest<'_>) -> Result<RequestId> {
        let (slot, id) = self.request_slot()?;
        let url_len = u16::try_from(request.url.len()).map_err(|_| Error::Full)?;
        let header_count = u16::try_from(request.headers.len()).map_err(|_| Error::Full)?;
        let start = self.tx_used;
        let encoded = self.encode_http(url_len, header_count, &request);
        if let Err(error) = encoded {
            self.tx_used = start;
            return Err(error);
        }
        let mut word = ServiceWord::request(ServiceOp::HTTP_OPEN, 0)
            .arguments(request.method as u32, request.timeout_ms, 0);
        word.id = id.0;
        word.offset = start as u32;
        word.length = (self.tx_used - start) as u32;
        *self.call.requests.get_mut(slot).ok_or(Error::Full)? = word;
        self.call.request_count += 1;
        Ok(id)
    }

    #[cfg_attr(target_arch = "xtensa", inline(always))]
    fn encode_http(&mut self, url_len: u16, header_count: u16, request: &HttpRequest<'_>) -> Result {
        self.write_payload(&[&url_len.to_le_bytes(), &header_count.to_le_bytes(), request.url.as_bytes()])?;
        for &(key, value) in request.headers {
            let key_len = u16::try_from(key.len()).map_err(|_| Error::Full)?;
            let value_len = u16::try_from(value.len()).map_err(|_| Error::Full)?;
            self.write_payload(&[&key_len.to_le_bytes(), &value_len.to_le_bytes(), key.as_bytes(), value.as_bytes()])?;
        }
        self.write_payload(&[request.body])?;
        Ok(())
    }

    pub fn http_read(&mut self, stream: HttpStream, count: u32) -> Result<RequestId> {
        if !(1..=RX_BYTES as u32).contains(&count) {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::HTTP_READ, stream.0).arguments(count, 0, 0), &[])
    }

    pub fn http_close(&mut self, stream: HttpStream) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::HTTP_CLOSE, stream.0), &[])
    }

    pub fn audio_start(&mut self, mode: AudioMode) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::AUDIO_START, 0).arguments(mode as u32, 0, 0), &[])
    }

    pub fn audio_read(&mut self, session: AudioSession) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::AUDIO_READ, session.0), &[])
    }

    /// Read consecutive capture blocks in one reply. End-of-stream may include
    /// a final partial batch. Each block contains up to 256 samples.
    pub fn audio_read_blocks(&mut self, session: AudioSession, blocks: u32) -> Result<RequestId> {
        if blocks == 0 || blocks > Pcm::MAX_READ_BLOCKS {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::AUDIO_READ, session.0).arguments(blocks, 0, 0), &[])
    }

    pub fn audio_write(&mut self, session: AudioSession, samples: &[i16]) -> Result<RequestId> {
        if samples.is_empty() || samples.len() > 256 {
            return Err(Error::Invalid);
        }
        // Both SDK targets use little-endian i16 and both bytes are initialized.
        let bytes = unsafe { core::slice::from_raw_parts(samples.as_ptr().cast::<u8>(), samples.len() * 2) };
        self.audio_write_pcm(session, bytes)
    }

    pub fn audio_write_pcm(&mut self, session: AudioSession, bytes: &[u8]) -> Result<RequestId> {
        if bytes.is_empty() || bytes.len() > 512 || bytes.len() % 2 != 0 {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::AUDIO_WRITE, session.0), &[bytes])
    }

    pub fn audio_stop(&mut self, session: AudioSession, mode: AudioStop) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::AUDIO_STOP, session.0).arguments(mode as u32, 0, 0), &[])
    }

    pub fn clock_read(&mut self) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::CLOCK_READ, 0), &[])
    }

    pub fn motion_read(&mut self) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::MOTION_READ, 0), &[])
    }

    pub fn led_set(&mut self, color: LedColor) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::LED_SET, 0).arguments(color as u32, 0, 0), &[])
    }

    pub fn todo_list(&mut self, cursor: PageCursor) -> Result<RequestId> {
        self.list(ServiceOp::TODO_LIST, cursor)
    }

    pub fn memo_list(&mut self, cursor: PageCursor) -> Result<RequestId> {
        self.list(ServiceOp::MEMO_LIST, cursor)
    }

    fn list(&mut self, op: ServiceOp, cursor: PageCursor) -> Result<RequestId> {
        if cursor.ended() {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(op, 0).arguments(cursor.slot,
                    cursor.revision as u32, (cursor.revision >> 32) as u32), &[])
    }

    pub fn resource_list(&mut self, kind: ResourceKind) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::RESOURCE_LIST, 0).arguments(kind as u32, 0, 0), &[])
    }

    /// Submit up to sixteen Unicode scalars. The reply may have room for a prefix.
    pub fn font_glyphs(&mut self, size_px: u32, weight: FontWeight, characters: &[char]) -> Result<RequestId> {
        self.request_glyphs(ServiceOp::FONT_GLYPHS, size_px, weight as u32,
            characters.len(), characters.iter().map(|&character| character as u32))
    }

    pub fn icon_glyphs(&mut self, size_px: u32, ids: &[u32]) -> Result<RequestId> {
        self.request_glyphs(ServiceOp::ICON_GLYPHS, size_px, 0, ids.len(), ids.iter().copied())
    }

    fn request_glyphs(&mut self, op: ServiceOp, size_px: u32, weight: u32, count: usize,
                      ids: impl Iterator<Item = u32>) -> Result<RequestId> {
        if !(1..=16).contains(&count) {
            return Err(Error::Invalid);
        }
        let mut payload = [0u8; 64];
        for (field, id) in payload.chunks_exact_mut(4).zip(ids) {
            field.copy_from_slice(&id.to_le_bytes());
        }
        self.submit(ServiceWord::request(op, 0).arguments(size_px, weight, 0), &[&payload[..count * 4]])
    }

    pub fn asset_stat(&mut self, path: &str) -> Result<RequestId> {
        if path.len() > 121 {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::ASSET_STAT, 0), &[path_bytes(path, false)?])
    }

    pub fn asset_read(&mut self, path: &str, offset: u32, count: u32) -> Result<RequestId> {
        if path.len() > 121 || !(1..=RX_BYTES as u32).contains(&count) {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::ASSET_READ, 0).arguments(offset, count, 0),
                    &[path_bytes(path, false)?])
    }

    pub fn asset_list(&mut self, index: u32) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::ASSET_LIST, 0).arguments(index, 0, 0), &[])
    }

    pub fn memo_read(&mut self, memo: MemoId, offset: u32, cursor: PageCursor) -> Result<RequestId> {
        self.submit(ServiceWord::request(ServiceOp::MEMO_READ, memo.0).arguments(offset,
                    cursor.revision as u32, (cursor.revision >> 32) as u32), &[])
    }

    /// Publish or replace one item under a stable source ID.
    pub fn lock_publish(&mut self, source: u32, item: LockOccurrence<'_>) -> Result<RequestId> {
        if source == 0 || item.occurrence_id == 0 {
            return Err(Error::Invalid);
        }
        let lengths = [lock_text_len(item.label, false)?, lock_text_len(item.title, false)?];
        lock_text_len(item.detail, true)?;
        self.submit(ServiceWord::request(ServiceOp::LOCK_PUBLISH, source)
                        .arguments(item.starts_utc, item.expires_utc, item.occurrence_id),
                    &[&lengths, item.label.as_bytes(), item.title.as_bytes(), item.detail.as_bytes()])
    }

    /// Remove one occurrence, or the entire source when occurrence is zero.
    pub fn lock_remove(&mut self, source: u32, occurrence: u32) -> Result<RequestId> {
        if source == 0 {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::LOCK_REMOVE, source).arguments(occurrence, 0, 0), &[])
    }

    /// Schedule or replace a system notification using a stable appointment ID.
    pub fn notify_schedule(&mut self, id: u32, item: NotificationSchedule<'_>) -> Result<RequestId> {
        if id == 0 {
            return Err(Error::Invalid);
        }
        let length = [lock_text_len(item.title, false)?];
        lock_text_len(item.detail, true)?;
        self.submit(ServiceWord::request(ServiceOp::NOTIFY_SCHEDULE, id).arguments(item.due_utc, 0, 0),
                    &[&length, item.title.as_bytes(), item.detail.as_bytes()])
    }

    pub fn notify_cancel(&mut self, id: u32) -> Result<RequestId> {
        if id == 0 {
            return Err(Error::Invalid);
        }
        self.submit(ServiceWord::request(ServiceOp::NOTIFY_CANCEL, id), &[])
    }
}
