#![forbid(unsafe_code)]

use note_app_sdk::{
    Clock, Error, Level, LockOccurrence, NotificationSchedule, RequestId,
    Result, ServiceOp, Session, REDRAW, SERVICE_RESULT, START, SUSPEND,
};
use crate::support::{Canvas, Click, Demo, Gray, Text, rect, string};

const DAY_SECONDS: i64 = 86_400;
const SOURCE: u32 = 1;
const APPOINTMENT: u32 = 1;
const LESSONS: u32 = 4;

struct Lesson<'a> {
    time: &'a str,
    start_minute: u32,
    end_minute: u32,
    title: &'a str,
    room: &'a str,
}

#[derive(Clone, Copy)]
struct DayClock {
    now: u32,
    local_midnight_utc: u32,
    day_index: u32,
    offset_seconds: i64,
}

impl DayClock {
    fn new(clock: Clock) -> Option<Self> {
        let utc = clock.utc_seconds?;
        let offset_seconds = i64::from(clock.utc_offset_minutes) * 60;
        let local = utc.checked_add(offset_seconds)?;
        let local_midnight_utc = utc.checked_sub(local.rem_euclid(DAY_SECONDS))?;
        Some(Self {
            now: u32::try_from(utc).ok()?,
            local_midnight_utc: u32::try_from(local_midnight_utc).ok()?,
            day_index: u32::try_from(local.div_euclid(DAY_SECONDS)).ok()?,
            offset_seconds,
        })
    }

    fn times(self, slot: u32, lesson: &Lesson<'_>) -> Result<(u32, u32)> {
        let day = self.local_midnight_utc
            .checked_add((slot / 2) * DAY_SECONDS as u32)
            .ok_or(Error::Full)?;
        let start = day.checked_add(lesson.start_minute * 60).ok_or(Error::Full)?;
        let end = day.checked_add(lesson.end_minute * 60).ok_or(Error::Full)?;
        Ok((start, end))
    }

    fn local_time(self, utc: u32) -> [u8; 5] {
        let local = (i64::from(utc) + self.offset_seconds).rem_euclid(DAY_SECONDS);
        let hour = (local / 3600) as u8;
        let minute = (local / 60 % 60) as u8;
        [b'0' + hour / 10, b'0' + hour % 10, b':', b'0' + minute / 10, b'0' + minute % 10]
    }
}

#[derive(Clone, Copy)]
pub struct Course {
    tomorrow: bool,
    clock: Option<DayClock>,
    pending: Option<RequestId>,
    next_slot: u32,
    schedule: [u8; 384],
    schedule_len: usize,
    resource: Option<RequestId>,
}

impl Course {
    pub const INITIAL: Self = Self {
        tomorrow: false, clock: None, pending: None, next_slot: 0,
        schedule: [0; 384], schedule_len: 0, resource: None,
    };

    fn publish_next(&mut self, host: &mut Session<'_>) -> Result {
        let Some(clock) = self.clock else { return Ok(()) };
        if self.resource.is_some() {
            return Ok(());
        }
        if self.next_slot < LESSONS {
            let slot = self.next_slot;
            self.next_slot += 1;
            let lesson = self.lesson(slot)?;
            let (starts_utc, expires_utc) = clock.times(slot, &lesson)?;
            let id = if expires_utc <= clock.now {
                host.lock_remove(SOURCE, slot + 1)?
            } else {
                let mut line = [0; 63];
                let detail = detail_text(&mut line, clock, starts_utc, Some(expires_utc), lesson.room)?;
                host.lock_publish(SOURCE, LockOccurrence {
                    occurrence_id: slot + 1, starts_utc, expires_utc,
                    label: string(4)?, title: lesson.title, detail,
                })?
            };
            self.pending = Some(id);
            return Ok(());
        }

        let mut next = None;
        for slot in 0..LESSONS {
            let lesson = self.lesson(slot)?;
            let (start, _) = clock.times(slot, &lesson)?;
            if start > clock.now && next.as_ref().is_none_or(|(earliest, _)| start < *earliest) {
                next = Some((start, lesson));
            }
        }
        let id = if let Some((due_utc, next)) = next {
            let mut line = [0; 63];
            let detail = detail_text(&mut line, clock, due_utc, None, next.room)?;
            host.notify_schedule(APPOINTMENT, NotificationSchedule { due_utc, title: next.title, detail })?
        } else {
            host.notify_cancel(APPOINTMENT)?
        };
        self.pending = Some(id);
        Ok(())
    }

    fn lesson(&self, slot: u32) -> Result<Lesson<'_>> {
        let line = if self.schedule_len != 0 && self.resource.is_none() {
            text(&self.schedule[..self.schedule_len])?.lines().nth(slot as usize).ok_or(Error::InvalidText)?
        } else {
            string(5 + slot as usize)?
        };
        let mut fields = line.split('|');
        let time = fields.next().ok_or(Error::InvalidText)?;
        let start_minute = minute(time)?;
        let end_minute = minute(fields.next().ok_or(Error::InvalidText)?)?;
        let title = fields.next().filter(|item| !item.is_empty()).ok_or(Error::InvalidText)?;
        let room = fields.next().filter(|item| !item.is_empty()).ok_or(Error::InvalidText)?;
        if fields.next().is_some() || end_minute <= start_minute {
            return Err(Error::InvalidText);
        }
        Ok(Lesson { time, start_minute, end_minute, title, room })
    }
}

impl Demo for Course {
    fn event(&mut self, session: &mut Session<'_>, click: Option<Click>) -> Result<bool> {
        match session.event() {
            START => {
                *self = Self::INITIAL;
                self.tomorrow = session.restore_state() == [1];
                self.pending = Some(session.clock_read()?);
                self.resource = Some(session.asset_read("courses.tsv", 0, 21)?);
            }
            SUSPEND => session.save_state(&[u8::from(self.tomorrow)])?,
            SERVICE_RESULT => {
                let reply = session.service_reply()?;
                if self.resource == Some(reply.id()) {
                    self.resource = None;
                    if let Ok(asset) = reply.asset_chunk() {
                        let end = self.schedule_len + asset.data.len();
                        if !asset.data.is_empty() && asset.size as usize <= self.schedule.len() &&
                            end <= asset.size as usize
                        {
                            self.schedule[self.schedule_len..end].copy_from_slice(asset.data);
                            self.schedule_len = end;
                            if !asset.eof {
                                self.resource = Some(session.asset_read(
                                    "courses.tsv", end as u32, (self.schedule.len() - end) as u32,
                                )?);
                                return Ok(false);
                            }
                            session.log(Level::Info, "Timetable resource read in chunks")?;
                        } else {
                            self.schedule_len = 0;
                        }
                    } else {
                        self.schedule_len = 0;
                    }
                    if self.pending.is_none() {
                        self.publish_next(session)?;
                    }
                    return Ok(true);
                }
                if self.pending != Some(reply.id()) {
                    return Ok(false);
                }
                self.pending = None;
                match reply.operation() {
                    ServiceOp::CLOCK_READ if reply.status().is_ok() => {
                        self.clock = DayClock::new(reply.clock()?);
                        self.publish_next(session)?;
                        return Ok(true);
                    }
                    ServiceOp::LOCK_PUBLISH | ServiceOp::LOCK_REMOVE => self.publish_next(session)?,
                    _ => {}
                }
            }
            REDRAW => return Ok(true),
            _ => {}
        }
        if let Some(click) = click {
            let width = session.width();
            let next = click.inside(rect(width as i32 - 76, 16, 52, 44));
            if next || click.inside(rect(24, 16, 52, 44)) {
                let changed = self.tomorrow != next;
                self.tomorrow = next;
                return Ok(changed);
            }
        }
        Ok(false)
    }

    fn draw(&self, canvas: &mut Canvas<'_>, width: u32, _: u32) -> Result {
        let previous = string(2)?;
        let next = string(3)?;
        let day_index = u32::from(self.tomorrow);
        let mut date = Text::new();
        date.push(string(day_index as usize)?)?;
        if let Some(clock) = self.clock {
            let (month, day) = calendar_day(clock.day_index + day_index);
            date.push(" ")?;
            date.push(string(9)?)?;
            date.push(" ")?;
            date.decimal(month.into())?;
            date.push(" ")?;
            date.push(string(10)?)?;
            date.push(" ")?;
            date.decimal(day.into())?;
            date.push(" ")?;
            date.push(string(11)?)?;
        }
        let index = day_index * 2;
        let first = self.lesson(index)?;
        let second = self.lesson(index + 1)?;
        canvas.button(rect(24, 16, 52, 44), previous);
        let date_width = width.saturating_sub(184).min(288);
        canvas.label(rect(((width - date_width) / 2) as i32, 16, date_width, 44), date.as_str());
        canvas.button(rect(width as i32 - 76, 16, 52, 44), next);
        let right = width as i32 - 24;
        canvas.line((24, 82), (right, 82), Gray::Black);
        for (row, item) in [(0, first), (1, second)] {
            let y = 82 + row * 56;
            let room = width / 2;
            let left = 116;
            canvas.label(rect(32, y, 78, 55), item.time);
            canvas.label(rect(left, y, room.saturating_sub(left as u32), 55), item.title);
            canvas.label(rect(room as i32, y, width.saturating_sub(room + 32), 55), item.room);
            canvas.line((24, y + 56), (right, y + 56), Gray::Black);
        }
        Ok(())
    }
}

fn minute(value: &str) -> Result<u32> {
    let [h0, h1, b':', m0, m1] = *value.as_bytes() else { return Err(Error::InvalidText) };
    let decimal = |digit: u8| digit.checked_sub(b'0').filter(|&value| value < 10);
    let hour = decimal(h0).ok_or(Error::InvalidText)? * 10 + decimal(h1).ok_or(Error::InvalidText)?;
    let minute = decimal(m0).ok_or(Error::InvalidText)? * 10 + decimal(m1).ok_or(Error::InvalidText)?;
    if hour >= 24 || minute >= 60 {
        return Err(Error::InvalidText);
    }
    Ok(u32::from(hour) * 60 + u32::from(minute))
}

fn append(out: &mut [u8], len: &mut usize, value: &[u8]) -> Result {
    let end = len.checked_add(value.len()).ok_or(Error::Full)?;
    out.get_mut(*len..end).ok_or(Error::Full)?.copy_from_slice(value);
    *len = end;
    Ok(())
}

fn text(bytes: &[u8]) -> Result<&str> {
    core::str::from_utf8(bytes).map_err(|_| Error::InvalidText)
}

fn detail_text<'a>(out: &'a mut [u8], clock: DayClock, start: u32, end: Option<u32>, room: &str) -> Result<&'a str> {
    let mut len = 0;
    append(out, &mut len, &clock.local_time(start))?;
    if let Some(end) = end {
        append(out, &mut len, b"-")?;
        append(out, &mut len, &clock.local_time(end))?;
    }
    append(out, &mut len, b"  ")?;
    append(out, &mut len, room.as_bytes())?;
    text(&out[..len])
}

fn calendar_day(mut days: u32) -> (u8, u8) {
    let mut year = 1970;
    loop {
        let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
        let days_in_year = if leap { 366 } else { 365 };
        if days < days_in_year {
            for month in 1..=12 {
                let limit = match month {
                    2 if leap => 29,
                    2 => 28,
                    4 | 6 | 9 | 11 => 30,
                    _ => 31,
                };
                if days < limit {
                    return (month, (days + 1) as u8);
                }
                days -= limit;
            }
        }
        days -= days_in_year;
        year += 1;
    }
}
