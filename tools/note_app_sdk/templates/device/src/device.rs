#![forbid(unsafe_code)]

use note_app_sdk::{
    AudioMode, AudioSession, AudioStop, Chrome, FileScope, LedColor, Level, Pcm, RequestId,
    Result, ServiceOp, ServiceReply, ServiceStatus, Session, KEY_BACK, KEY_CONFIRM, KEY_DOWN, KEY_UP,
    REDRAW, SERVICE_RESULT, START, TIMER, TOUCH_DOWN, TOUCH_MOVE,
};
use crate::support::{Canvas, Click, Demo, Gray, Rect, Text, rect, string};

#[derive(Clone, Copy)]
struct Sample {
    x: i32,
    y: i32,
    z: i32,
}

#[derive(Clone, Copy, PartialEq)]
enum View { Home, Menu, Preferences, Graph }

#[derive(Clone, Copy)]
pub struct DeviceTool {
    samples: [Sample; 5],
    selected: u8,
    view: View,
    metric: bool,
    paused: bool,
    led: bool,
    capture: bool,
    draining: bool,
    finishing: bool,
    last_playback: bool,
    session: Option<AudioSession>,
    audio_job: Option<RequestId>,
    offset: u32,
}

impl DeviceTool {
    fn start_capture(&mut self, host: &mut Session<'_>) -> Result {
        self.capture = true;
        self.finishing = false;
        self.draining = false;
        self.offset = 0;
        self.audio_job = Some(host.file_truncate(FileScope::OwnData, string(17)?, 0)?);
        Ok(())
    }

    fn start_playback(&mut self, host: &mut Session<'_>) -> Result {
        self.capture = false;
        self.finishing = false;
        self.last_playback = false;
        self.offset = 0;
        self.audio_job = Some(host.audio_start(AudioMode::Playback)?);
        Ok(())
    }

    fn stop(&mut self, host: &mut Session<'_>, mode: AudioStop) -> Result {
        if let Some(session) = self.session {
            self.audio_job = Some(host.audio_stop(session, mode)?);
        }
        Ok(())
    }

    fn audio_result(&mut self, reply: ServiceReply<'_>, host: &mut Session<'_>) -> Result {
        self.audio_job = None;
        let operation = reply.operation();
        if !reply.status().is_ok() && !(operation == ServiceOp::FILE_TRUNCATE && reply.status() == ServiceStatus::NOT_FOUND) {
            if operation != ServiceOp::AUDIO_STOP {
                self.draining = false;
                self.stop(host, AudioStop::Discard)?;
            } else {
                self.session = None;
            }
            return host.log(Level::Warn, string(16)?);
        }
        let path = string(17)?;
        match (operation, self.session) {
            (ServiceOp::FILE_TRUNCATE, _) => self.audio_job = Some(host.audio_start(AudioMode::Capture)?),
            (ServiceOp::AUDIO_START, _) => {
                let session = reply.audio_session()?;
                self.session = Some(session);
                if self.capture {
                    self.audio_job = Some(host.audio_read_blocks(session, Pcm::MAX_READ_BLOCKS)?);
                } else {
                    self.audio_job = Some(host.file_read(FileScope::OwnData, path, 0, 512)?);
                }
            }
            (ServiceOp::AUDIO_READ, Some(_)) => {
                let block = reply.pcm()?;
                if reply.eof() && block.bytes().is_empty() {
                    self.session = None;
                    host.log(Level::Info, string(14)?)?;
                } else {
                    self.audio_job = Some(host.file_write(FileScope::OwnData, path,
                        u64::from(self.offset), block.bytes())?);
                    self.offset = self.offset.saturating_add(block.bytes().len() as u32);
                    if reply.eof() {
                        self.session = None;
                    }
                }
            }
            (ServiceOp::FILE_WRITE, Some(session)) => {
                if !self.draining && (self.finishing || self.offset >= 16384) {
                    self.draining = true;
                    self.stop(host, AudioStop::Drain)?;
                } else {
                    self.audio_job = Some(host.audio_read_blocks(session, Pcm::MAX_READ_BLOCKS)?);
                }
            }
            (ServiceOp::FILE_WRITE, None) => host.log(Level::Info, string(14)?)?,
            (ServiceOp::FILE_READ, Some(session)) => {
                if reply.data().is_empty() && reply.eof() {
                    self.stop(host, AudioStop::Drain)?;
                } else {
                    self.last_playback = reply.eof();
                    self.offset = self.offset.saturating_add(reply.data().len() as u32);
                    self.audio_job = Some(host.audio_write_pcm(session, reply.data())?);
                }
            }
            (ServiceOp::AUDIO_WRITE, Some(_)) => {
                if self.last_playback || self.finishing {
                    self.stop(host, AudioStop::Drain)?;
                } else {
                    self.audio_job = Some(host.file_read(FileScope::OwnData, path, u64::from(self.offset), 512)?);
                }
            }
            (ServiceOp::AUDIO_STOP, Some(session)) if self.capture && self.draining =>
                self.audio_job = Some(host.audio_read_blocks(session, Pcm::MAX_READ_BLOCKS)?),
            (ServiceOp::AUDIO_STOP, _) => {
                self.session = None;
                if !self.capture {
                    host.log(Level::Info, string(15)?)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn motion(&mut self, reply: ServiceReply<'_>, host: &mut Session<'_>) -> Result {
        if self.paused || !reply.status().is_ok() {
            return Ok(());
        }
        let reading = reply.motion()?;
        let [a, b, c, d, e] = &mut self.samples;
        *a = *b;
        *b = *c;
        *c = *d;
        *d = *e;
        *e = Sample { x: reading.x_mg, y: reading.y_mg, z: reading.z_mg };
        let level = reading.x_mg.unsigned_abs() < 220 && reading.y_mg.unsigned_abs() < 220;
        if level != self.led {
            self.led = level;
            host.led_set(if level { LedColor::Green } else { LedColor::Amber })?;
        }
        Ok(())
    }

    fn display_values(&self, canvas: &mut Canvas<'_>, width: u32) -> Result {
        let reading = self.samples[self.selected as usize];
        let row = width.saturating_sub(48);
        let mut heading = Text::new();
        heading.push(string(0)?)?;
        heading.push("  ")?;
        heading.push(string(if self.metric { 23 } else { 22 })?)?;
        canvas.label(rect(24, 20, row, 42), heading.as_str());
        for (i, value) in [reading.x, reading.y, reading.z].into_iter().enumerate() {
            let mut label = Text::new();
            label.push(string(1 + 2 * i + usize::from(value < 0))?)?;
            if self.metric {
                let hundredths = (u64::from(value.unsigned_abs()) * 981 / 1000) as u32;
                label.decimal(hundredths / 100)?;
                label.push(".")?;
                if hundredths % 100 < 10 { label.push("0")?; }
                label.decimal(hundredths % 100)?;
            } else {
                label.decimal(value.unsigned_abs())?;
            }
            let y = 62 + i as i32 * 44;
            canvas.label(rect(24, y, 148, 44), label.as_str());
            let shade = match i { 0 => Gray::Black, 1 => Gray::Dark, _ => Gray::Light };
            canvas.rect(rect(188, y + 19, bar(value), 9), shade, true);
        }
        canvas.button(rect(24, 205, row, 50), string(7)?);
        for i in 0..3 {
            canvas.button(audio_button(width, i), string(11 + i)?);
        }
        Ok(())
    }

    fn display_menu(canvas: &mut Canvas<'_>, width: u32) -> Result {
        let menu = menu_panel(width);
        canvas.rect(menu, Gray::White, true);
        canvas.rect(menu, Gray::Black, false);
        canvas.line((menu.x + 15, 117), (menu.x + 234, 117), Gray::Black);
        for index in 0..2 {
            let item = menu_item(width, index);
            canvas.label(rect(item.x + 16, item.y, 160, item.height), string(26 + index as usize)?);
        }
        let icon = menu.x + 213;
        canvas.rect(rect(icon + 4, 79, 12, 12), Gray::Black, false);
        canvas.rect(rect(icon + 8, 83, 4, 4), Gray::Black, false);
        canvas.line((icon, 85), (icon + 4, 85), Gray::Black);
        canvas.line((icon + 15, 85), (icon + 19, 85), Gray::Black);
        canvas.line((icon + 10, 75), (icon + 10, 79), Gray::Black);
        canvas.line((icon + 10, 90), (icon + 10, 94), Gray::Black);
        canvas.rect(rect(icon + 2, 140, 10, 16), Gray::Black, false);
        canvas.rect(rect(icon + 10, 144, 4, 8), Gray::White, true);
        canvas.line((icon + 7, 148), (icon + 19, 148), Gray::Black);
        canvas.line((icon + 15, 144), (icon + 19, 148), Gray::Black);
        canvas.line((icon + 15, 152), (icon + 19, 148), Gray::Black);
        Ok(())
    }

    fn display_preferences(&self, canvas: &mut Canvas<'_>, width: u32) -> Result {
        canvas.line((29, 31), (24, 25), Gray::Black);
        canvas.line((24, 25), (29, 19), Gray::Black);
        canvas.label(rect(42, 0, 66, 48), string(28)?);
        canvas.centered_label(rect(116, 0, width - 232, 48), string(29)?);
        canvas.line((0, 63), (width as i32 - 1, 63), Gray::Black);
        let row = width.saturating_sub(48);
        canvas.label(rect(24, 84, row, 42), string(21)?);
        for index in 0..2 {
            let mut label = Text::new();
            label.push(string(22 + index as usize)?)?;
            if self.metric == (index == 1) { label.push(string(24)?)?; }
            canvas.button(unit_button(width, index), label.as_str());
        }
        Ok(())
    }

    fn display_graph(&self, canvas: &mut Canvas<'_>, width: u32, height: u32) -> Result {
        let heading = string(8)?;
        let pause = string(if self.paused { 10 } else { 9 })?;
        let axis_x = string(18)?;
        let axis_y = string(19)?;
        let axis_z = string(20)?;
        let left = 36;
        let top = 104;
        let graph_w = width.saturating_sub(72);
        let graph_h = height.saturating_sub(205);
        let gy = graph_h as i32;
        let dx = graph_w as i32 / 4;
        canvas.label(rect(24, 22, width.saturating_sub(48), 50), heading);
        canvas.rect(rect(left, top, graph_w, graph_h), Gray::Black, false);
        canvas.line((left, top + gy / 3), (left + graph_w as i32, top + gy / 3), Gray::Light);
        canvas.line((left, top + 2 * gy / 3), (left + graph_w as i32, top + 2 * gy / 3), Gray::Light);
        for (i, pair) in self.samples.windows(2).enumerate() {
            let [old, new] = pair else { continue };
            let x0 = left + (i as i32) * dx;
            let x1 = x0 + dx;
            let third = gy / 3;
            canvas.line((x0, axis(old.x, top, third)), (x1, axis(new.x, top, third)), Gray::Black);
            canvas.line((x0, axis(old.y, top + third, third)), (x1, axis(new.y, top + third, third)), Gray::Dark);
            canvas.line((x0, axis(old.z, top + 2 * third, third)), (x1, axis(new.z, top + 2 * third, third)), Gray::Light);
        }
        let bottom = top + gy + 16;
        canvas.label(rect(52, bottom, 42, 36), axis_x);
        canvas.label(rect(154, bottom, 42, 36), axis_y);
        canvas.label(rect(256, bottom, 42, 36), axis_z);
        canvas.button(rect(width as i32 - 130, height as i32 - 56, 106, 44), pause);
        Ok(())
    }
}


fn audio_button(width: u32, index: usize) -> crate::support::Rect {
    let cell = width.saturating_sub(48) / 3;
    rect(24 + cell as i32 * index as i32, 272, cell.saturating_sub(8), 45)
}

fn menu_trigger(width: u32) -> Rect {
    rect(width as i32 - 72, 0, 48, 48)
}

fn menu_panel(width: u32) -> Rect {
    rect(width as i32 - 274, 58, 250, 119)
}

fn menu_item(width: u32, index: i32) -> Rect {
    let panel = menu_panel(width);
    rect(panel.x + 1, panel.y + 6 + 54 * index, panel.width - 2, 54)
}

fn unit_button(width: u32, index: i32) -> Rect {
    rect(24, 148 + index * 62, width.saturating_sub(48), 52)
}

fn axis(value: i32, top: i32, span: i32) -> i32 {
    let magnitude = value.clamp(-2000, 2000);
    top + span / 2 - magnitude * (span / 2) / 2000
}

fn bar(value: i32) -> u32 { (value.unsigned_abs().min(2000) / 12).max(1) }

impl DeviceTool {
    pub const INITIAL: Self = Self {
        samples: [Sample { x: 0, y: 0, z: 1000 }; 5], selected: 4, view: View::Home,
        metric: false, paused: false, led: false, capture: false, draining: false, finishing: false,
        last_playback: false, session: None, audio_job: None, offset: 0,
    };

    fn toggle_pause(&mut self, host: &mut Session<'_>) -> Result {
        self.paused = !self.paused;
        if self.paused {
            host.cancel_timer()?;
        } else {
            host.motion_read()?;
            host.set_timer(1_200)?;
        }
        Ok(())
    }
}

impl Demo for DeviceTool {
    fn event(&mut self, host: &mut Session<'_>, click: Option<Click>) -> Result<bool> {
        match host.event() {
            START => {
                *self = Self::INITIAL;
                host.set_chrome(Chrome::Status)?;
                host.motion_read()?;
                host.set_timer(1_200)?;
            }
            TIMER if !self.paused => {
                if self.audio_job.is_none() {
                    host.motion_read()?;
                }
                host.set_timer(1_200)?;
            }
            SERVICE_RESULT => {
                let result = host.service_reply()?;
                if self.audio_job == Some(result.id()) {
                    let mut bytes = [0; 2048];
                    self.audio_result(host.copy_service_reply(&mut bytes)?, host)?;
                } else if result.operation() == ServiceOp::MOTION_READ && result.status().is_ok() {
                    let mut bytes = [0; 8];
                    self.motion(host.copy_service_reply(&mut bytes)?, host)?;
                    return Ok(true);
                }
            }
            REDRAW => return Ok(true),
            _ => {}
        }

        let width = host.width();
        if host.key() == Some(KEY_BACK) {
            let view = self.view;
            if view == View::Home { return Ok(false); }
            self.view = View::Home;
            host.handle_back()?;
            if view == View::Graph {
                host.set_chrome(Chrome::Status)?;
                return Ok(false);
            }
            return Ok(true);
        }
        if self.view == View::Preferences {
            if let Some(choice) = click {
                if choice.inside(rect(12, 0, 104, 64)) {
                    self.view = View::Home;
                    return Ok(true);
                }
                for index in 0..2 {
                    if choice.inside(unit_button(width, index)) {
                        self.metric = index == 1;
                        return Ok(true);
                    }
                }
            }
            return Ok(false);
        }
        if self.view == View::Menu {
            let Some(choice) = click else { return Ok(false) };
            if choice.inside(menu_item(width, 0)) {
                self.view = View::Preferences;
            } else if choice.inside(menu_item(width, 1)) {
                host.request_exit()?;
                return Ok(false);
            } else if !choice.inside(menu_panel(width)) {
                self.view = View::Home;
            }
            return Ok(true);
        }
        if let Some(key) = host.key() {
            match key {
                KEY_CONFIRM => self.toggle_pause(host)?,
                KEY_UP => self.selected = self.selected.saturating_sub(1),
                KEY_DOWN => self.selected = self.selected.saturating_add(1).min(4),
                _ => return Ok(false),
            }
            return Ok(true);
        }
        if self.view == View::Graph {
            if let Some((TOUCH_DOWN | TOUCH_MOVE, x, y)) = host.touch() {
                if rect(36, 104, width.saturating_sub(72), host.height().saturating_sub(205)).contains(x, y) {
                    self.selected = ((x - 36) * 5 / (width - 72)).min(4) as u8;
                }
            }
            if click.is_some_and(|click| click.inside(rect(width as i32 - 130, host.height() as i32 - 56, 106, 44))) {
                self.toggle_pause(host)?;
                return Ok(true);
            }
            return Ok(false);
        }
        let Some(click) = click else { return Ok(false) };
        if click.inside(menu_trigger(width)) {
            self.view = View::Menu;
            return Ok(true);
        }
        if click.inside(rect(24, 205, width.saturating_sub(48), 50)) {
            self.view = View::Graph;
            host.set_chrome(Chrome::Full)?;
        } else if click.inside(audio_button(width, 1)) {
            self.finishing = true;
        } else if self.audio_job.is_none() && self.session.is_none() {
            if click.inside(audio_button(width, 0)) {
                self.start_capture(host)?;
            } else if click.inside(audio_button(width, 2)) {
                self.start_playback(host)?;
            }
        }
        Ok(false)
    }

    fn draw(&self, canvas: &mut Canvas<'_>, width: u32, height: u32) -> Result {
        match self.view {
            View::Graph => self.display_graph(canvas, width, height),
            View::Preferences => self.display_preferences(canvas, width),
            View::Home | View::Menu => {
                self.display_values(canvas, width)?;
                let trigger = menu_trigger(width);
                for x in [14, 22, 30] {
                    canvas.rect(rect(trigger.x + x, 22, 4, 4), Gray::Black, true);
                }
                if self.view == View::Menu { Self::display_menu(canvas, width)?; }
                Ok(())
            }
        }
    }
}
