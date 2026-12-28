use bytemuck::{Pod, Zeroable};
use std::time::{Duration, Instant};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RectInstance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub radius: f32,
    pub _pad: f32,
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct GlyphInstance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub uv_min: [f32; 2],
    pub uv_max: [f32; 2],
    pub color: [f32; 4],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabLoadStatus {
    Idle,
    Loading,
    Loaded(u16),
    Error,
}

impl Default for TabLoadStatus {
    fn default() -> Self {
        Self::Idle
    }
}

pub const TAB_BAR_H: f32 = 52.0;
pub const URL_BAR_Y: f32 = 56.0;
pub const URL_BAR_H: f32 = 40.0;
pub const CHROME_H: f32 = URL_BAR_Y + URL_BAR_H;
pub const GOOGLE_HOME: &str = "https://www.google.com";
const GAP: f32 = 8.0;
const PLUS_W: f32 = 34.0;
const PLUS_H: f32 = 34.0;
const PLUS_Y: f32 = 10.0;
const BADGE_W: f32 = 104.0;
const URL_MARGIN: f32 = 16.0;

pub fn build_ascii_atlas_r8() -> (u32, u32, Vec<u8>) {
    let cols = 16u32;
    let rows = 6u32;
    let gw = 5u32;
    let gh = 7u32;
    let w = cols * gw;
    let h = rows * gh;
    let mut data = vec![0u8; (w * h) as usize];
    for ch in 32u8..=127u8 {
        let idx = (ch - 32) as u32;
        let gx = idx % cols;
        let gy = idx / cols;
        let pat = glyph_rows_5x7(ch);
        for (r, bits) in pat.iter().enumerate() {
            for c in 0..5u32 {
                if (bits & (1 << (4 - c))) != 0 {
                    let x = gx * gw + c;
                    let y = gy * gh + r as u32;
                    data[(y * w + x) as usize] = 255;
                }
            }
        }
    }
    (w, h, data)
}

fn glyph_rows_5x7(ch: u8) -> [u8; 7] {
    match ch {
        b'A' => [0x0E,0x11,0x11,0x1F,0x11,0x11,0x11], b'B' => [0x1E,0x11,0x11,0x1E,0x11,0x11,0x1E],
        b'C' => [0x0E,0x11,0x10,0x10,0x10,0x11,0x0E], b'D' => [0x1C,0x12,0x11,0x11,0x11,0x12,0x1C],
        b'E' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x1F], b'F' => [0x1F,0x10,0x10,0x1E,0x10,0x10,0x10],
        b'G' => [0x0E,0x11,0x10,0x17,0x11,0x11,0x0F], b'H' => [0x11,0x11,0x11,0x1F,0x11,0x11,0x11],
        b'I' => [0x0E,0x04,0x04,0x04,0x04,0x04,0x0E], b'J' => [0x07,0x02,0x02,0x02,0x12,0x12,0x0C],
        b'K' => [0x11,0x12,0x14,0x18,0x14,0x12,0x11], b'L' => [0x10,0x10,0x10,0x10,0x10,0x10,0x1F],
        b'M' => [0x11,0x1B,0x15,0x15,0x11,0x11,0x11], b'N' => [0x11,0x19,0x15,0x13,0x11,0x11,0x11],
        b'O' => [0x0E,0x11,0x11,0x11,0x11,0x11,0x0E], b'P' => [0x1E,0x11,0x11,0x1E,0x10,0x10,0x10],
        b'Q' => [0x0E,0x11,0x11,0x11,0x15,0x12,0x0D], b'R' => [0x1E,0x11,0x11,0x1E,0x14,0x12,0x11],
        b'S' => [0x0F,0x10,0x10,0x0E,0x01,0x01,0x1E], b'T' => [0x1F,0x04,0x04,0x04,0x04,0x04,0x04],
        b'U' => [0x11,0x11,0x11,0x11,0x11,0x11,0x0E], b'V' => [0x11,0x11,0x11,0x11,0x11,0x0A,0x04],
        b'W' => [0x11,0x11,0x11,0x15,0x15,0x1B,0x11], b'X' => [0x11,0x11,0x0A,0x04,0x0A,0x11,0x11],
        b'Y' => [0x11,0x11,0x0A,0x04,0x04,0x04,0x04], b'Z' => [0x1F,0x01,0x02,0x04,0x08,0x10,0x1F],
        b'0' => [0x0E,0x13,0x15,0x15,0x19,0x11,0x0E], b'1' => [0x04,0x0C,0x04,0x04,0x04,0x04,0x0E],
        b'2' => [0x0E,0x11,0x01,0x06,0x08,0x10,0x1F], b'3' => [0x1E,0x01,0x01,0x0E,0x01,0x01,0x1E],
        b'4' => [0x02,0x06,0x0A,0x12,0x1F,0x02,0x02], b'5' => [0x1F,0x10,0x1E,0x01,0x01,0x11,0x0E],
        b'6' => [0x06,0x08,0x10,0x1E,0x11,0x11,0x0E], b'7' => [0x1F,0x01,0x02,0x04,0x08,0x08,0x08],
        b'8' => [0x0E,0x11,0x11,0x0E,0x11,0x11,0x0E], b'9' => [0x0E,0x11,0x11,0x0F,0x01,0x02,0x0C],
        b':' => [0x00,0x04,0x04,0x00,0x04,0x04,0x00], b'/' => [0x01,0x02,0x02,0x04,0x08,0x08,0x10],
        b'\\' => [0x10,0x08,0x08,0x04,0x02,0x02,0x01], b'.' => [0x00,0x00,0x00,0x00,0x00,0x0C,0x0C],
        b',' => [0x00,0x00,0x00,0x00,0x04,0x04,0x08], b';' => [0x00,0x04,0x04,0x00,0x04,0x04,0x08],
        b'-' => [0x00,0x00,0x00,0x1F,0x00,0x00,0x00], b'_' => [0x00,0x00,0x00,0x00,0x00,0x00,0x1F],
        b'+' => [0x00,0x04,0x04,0x1F,0x04,0x04,0x00], b'*' => [0x00,0x15,0x0E,0x1F,0x0E,0x15,0x00],
        b'?' => [0x0E,0x11,0x01,0x06,0x04,0x00,0x04], b'!' => [0x04,0x04,0x04,0x04,0x04,0x00,0x04],
        b'=' => [0x00,0x00,0x1F,0x00,0x1F,0x00,0x00], b'&' => [0x0C,0x12,0x14,0x08,0x15,0x12,0x0D],
        b'@' => [0x0E,0x11,0x17,0x15,0x17,0x10,0x0E], b'%' => [0x18,0x19,0x02,0x04,0x08,0x13,0x03],
        b'$' => [0x04,0x0F,0x14,0x0E,0x05,0x1E,0x04], b'^' => [0x04,0x0A,0x11,0x00,0x00,0x00,0x00],
        b'~' => [0x00,0x00,0x08,0x15,0x02,0x00,0x00], b'\'' => [0x04,0x04,0x08,0x00,0x00,0x00,0x00],
        b'"' => [0x0A,0x0A,0x00,0x00,0x00,0x00,0x00], b'<' => [0x02,0x04,0x08,0x10,0x08,0x04,0x02],
        b'>' => [0x08,0x04,0x02,0x01,0x02,0x04,0x08], b'(' => [0x02,0x04,0x08,0x08,0x08,0x04,0x02],
        b')' => [0x08,0x04,0x02,0x02,0x02,0x04,0x08], b'[' => [0x0E,0x08,0x08,0x08,0x08,0x08,0x0E],
        b']' => [0x0E,0x02,0x02,0x02,0x02,0x02,0x0E], b'|' => [0x04,0x04,0x04,0x04,0x04,0x04,0x04],
        b'#' => [0x0A,0x1F,0x0A,0x0A,0x1F,0x0A,0x00], b' ' => [0x00,0x00,0x00,0x00,0x00,0x00,0x00],
        c if c.is_ascii_lowercase() => glyph_rows_5x7(c.to_ascii_uppercase()),
        _ => [0x1F,0x11,0x11,0x11,0x11,0x11,0x1F],
    }
}

#[derive(Debug, Clone)]
pub struct TabItem {
    pub id: u64,
    pub url: String,
    pub title: String,
    pub status: TabLoadStatus,
    pub discarded: bool,
    pub closing: bool,
    pub last_active: Instant,
    pub loading_until: Option<Instant>,
    pub anim_x: f32,
    pub anim_w: f32,
    pub anim_open: f32,
    pub anim_hover: f32,
    pub anim_close_hover: f32,
    pub initialized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    TabSwitched(u64),
    TabClose(u64),
    NewTab,
    UrlBarFocused,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseResult {
    Ignored,
    ResetLastTab(u64),
    Closed(u64),
    ClosedAndSwitched { closed: u64, active: u64 },
}

pub struct Compositor {
    next_id: u64,
    pub tabs: Vec<TabItem>,
    pub active_tab_id: u64,
    pub hover_tab_id: Option<u64>,
    pub hover_close_id: Option<u64>,
    pub hover_plus: bool,
    pub hover_url_bar: bool,
    pub cursor_pos: [f32; 2],
    pub url_input: String,
    pub url_focused: bool,
    active_pill_x: f32,
    active_pill_w: f32,
    plus_anim_x: f32,
    plus_hover_anim: f32,
    url_hover_anim: f32,
    url_focus_anim: f32,
    cursor_blink_phase: f32,
    loading_phase: f32,
    animating: bool,
    rect_buf: Vec<RectInstance>,
    glyph_buf: Vec<GlyphInstance>,
}

impl Default for Compositor {
    fn default() -> Self {
        let now = Instant::now();
        let first = TabItem {
            id: 1,
            url: GOOGLE_HOME.into(),
            title: "Google".into(),
            status: TabLoadStatus::Loading,
            discarded: false,
            closing: false,
            last_active: now,
            loading_until: Some(now + Duration::from_millis(800)),
            anim_x: GAP,
            anim_w: 240.0,
            anim_open: 1.0,
            anim_hover: 0.0,
            anim_close_hover: 0.0,
            initialized: true,
        };
        Self {
            next_id: 2,
            tabs: vec![first],
            active_tab_id: 1,
            hover_tab_id: None,
            hover_close_id: None,
            hover_plus: false,
            hover_url_bar: false,
            cursor_pos: [0.0, 0.0],
            url_input: GOOGLE_HOME.into(),
            url_focused: false,
            active_pill_x: GAP,
            active_pill_w: 240.0,
            plus_anim_x: GAP + 240.0 + GAP,
            plus_hover_anim: 0.0,
            url_hover_anim: 0.0,
            url_focus_anim: 0.0,
            cursor_blink_phase: 0.0,
            loading_phase: 0.0,
            animating: true,
            rect_buf: Vec::with_capacity(48),
            glyph_buf: Vec::with_capacity(512),
        }
    }
}

impl Compositor {
    pub fn is_animating(&self) -> bool { self.animating }
    pub fn open_tab_count(&self) -> usize { self.tabs.iter().filter(|t| !t.closing).count().max(1) }
    pub fn active_tab(&self) -> Option<&TabItem> { self.tabs.iter().find(|t| t.id == self.active_tab_id && !t.closing) }
    pub fn tab_by_id(&self, id: u64) -> Option<&TabItem> { self.tabs.iter().find(|t| t.id == id && !t.closing) }
    pub fn tab_id_at_number(&self, one_based: usize) -> Option<u64> {
        self.tabs.iter().filter(|t| !t.closing).nth(one_based.checked_sub(1)?).map(|t| t.id)
    }
    pub fn current_tab_url(&self) -> &str { self.active_tab().map(|t| t.url.as_str()).unwrap_or(GOOGLE_HOME) }

    pub fn add_tab(&mut self, url: &str, title: &str, now: Instant) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        let spawn_x = self.plus_anim_x;
        self.tabs.push(TabItem {
            id, url: url.into(), title: title.into(), status: TabLoadStatus::Loading,
            discarded: false, closing: false, last_active: now,
            loading_until: Some(now + Duration::from_millis(800)),
            anim_x: spawn_x, anim_w: 18.0, anim_open: 0.0, anim_hover: 0.0, anim_close_hover: 0.0, initialized: false,
        });
        self.active_tab_id = id;
        self.url_input = url.into();
        self.url_focused = false;
        self.animating = true;
        id
    }

    pub fn select_tab(&mut self, id: u64, now: Instant) -> bool {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            self.active_tab_id = id;
            tab.last_active = now;
            self.url_input = tab.url.clone();
            self.url_focused = false;
            self.animating = true;
            true
        } else { false }
    }

    pub fn request_close_tab(&mut self, id: u64, now: Instant) -> CloseResult {
        let open_ids: Vec<u64> = self.tabs.iter().filter(|t| !t.closing).map(|t| t.id).collect();
        let Some(pos) = open_ids.iter().position(|&x| x == id) else { return CloseResult::Ignored; };
        if open_ids.len() == 1 {
            if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) {
                tab.url = GOOGLE_HOME.into(); tab.title = "Google".into(); tab.status = TabLoadStatus::Loading;
                tab.discarded = false; tab.last_active = now; tab.loading_until = Some(now + Duration::from_millis(800));
            }
            self.url_input = GOOGLE_HOME.into(); self.url_focused = false; self.animating = true;
            return CloseResult::ResetLastTab(id);
        }
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id) { tab.closing = true; tab.loading_until = None; }
        self.animating = true;
        if self.active_tab_id == id {
            let next_active = if pos + 1 < open_ids.len() { open_ids[pos + 1] } else { open_ids[pos - 1] };
            self.select_tab(next_active, now);
            CloseResult::ClosedAndSwitched { closed: id, active: next_active }
        } else { CloseResult::Closed(id) }
    }

    pub fn set_tab_loading(&mut self, id: u64, now: Instant) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            tab.status = TabLoadStatus::Loading; tab.discarded = false; tab.last_active = now;
            tab.loading_until = Some(now + Duration::from_millis(850)); self.animating = true;
        }
    }

    pub fn set_tab_url_navigated(&mut self, id: u64, url: String, now: Instant) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            tab.url = url.clone(); tab.discarded = false; tab.status = TabLoadStatus::Loading;
            tab.loading_until = Some(now + Duration::from_millis(650));
            if id == self.active_tab_id && !self.url_focused { self.url_input = url; }
            self.animating = true;
        }
    }

    pub fn set_tab_title(&mut self, id: u64, title: String) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            if !title.trim().is_empty() { tab.title = title; }
            if matches!(tab.status, TabLoadStatus::Loading) { tab.status = TabLoadStatus::Loaded(200); tab.loading_until = None; }
            self.animating = true;
        }
    }

    pub fn set_tab_error(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            tab.status = TabLoadStatus::Error; tab.loading_until = None; self.animating = true;
        }
    }

    pub fn mark_tab_discarded(&mut self, id: u64) {
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            tab.discarded = true; tab.loading_until = None;
            if !matches!(tab.status, TabLoadStatus::Error) { tab.status = TabLoadStatus::Idle; }
            self.animating = true;
        }
    }

    pub fn focus_url_bar(&mut self, focused: bool) {
        if self.url_focused != focused { self.url_focused = focused; self.cursor_blink_phase = 0.0; self.animating = true; }
    }

    pub fn push_url_text(&mut self, text: &str) -> bool {
        if !self.url_focused { return false; }
        let mut changed = false;
        for ch in text.chars() {
            if !ch.is_control() { self.url_input.push(ch); changed = true; }
        }
        if changed { self.cursor_blink_phase = 0.0; self.animating = true; }
        changed
    }

    pub fn backspace_url(&mut self) -> bool {
        if self.url_focused && self.url_input.pop().is_some() { self.cursor_blink_phase = 0.0; self.animating = true; true } else { false }
    }

    pub fn clear_url_input(&mut self) -> bool {
        if self.url_focused && !self.url_input.is_empty() { self.url_input.clear(); self.cursor_blink_phase = 0.0; self.animating = true; true } else { false }
    }

    pub fn commit_url_input(&mut self, now: Instant) -> Option<(u64, String)> {
        let normalized = normalize_url_or_search(&self.url_input)?;
        let id = self.active_tab_id;
        if let Some(tab) = self.tabs.iter_mut().find(|t| t.id == id && !t.closing) {
            tab.url = normalized.clone(); tab.status = TabLoadStatus::Loading; tab.discarded = false;
            tab.last_active = now; tab.loading_until = Some(now + Duration::from_millis(850));
        }
        self.url_input = normalized.clone(); self.url_focused = false; self.animating = true;
        Some((id, normalized))
    }

    fn url_bar_rect(&self, viewport_w: f32) -> (f32, f32) {
        let w = (viewport_w - URL_MARGIN * 2.0 - BADGE_W - GAP).max(120.0);
        (URL_MARGIN, w)
    }

    fn hit_test_plus(&self, x: f32, y: f32) -> bool {
        (self.plus_anim_x..=self.plus_anim_x + PLUS_W).contains(&x) && (PLUS_Y..=PLUS_Y + PLUS_H).contains(&y)
    }

    fn hit_test_url_bar(&self, x: f32, y: f32, viewport_w: f32) -> bool {
        let (ux, uw) = self.url_bar_rect(viewport_w);
        (ux..=ux + uw).contains(&x) && (URL_BAR_Y..=URL_BAR_Y + URL_BAR_H).contains(&y)
    }

    fn close_btn_visible(&self, tab: &TabItem) -> bool {
        tab.anim_w >= 72.0 || tab.id == self.active_tab_id || self.hover_tab_id == Some(tab.id)
    }

    fn hit_test_tab(&self, x: f32, y: f32) -> (Option<u64>, Option<u64>) {
        if !(8.0..=TAB_BAR_H - 4.0).contains(&y) { return (None, None); }
        for tab in self.tabs.iter().filter(|t| !t.closing) {
            if (tab.anim_x..=tab.anim_x + tab.anim_w).contains(&x) {
                let show_close = self.close_btn_visible(tab);
                if show_close && x >= tab.anim_x + tab.anim_w - 28.0 && x <= tab.anim_x + tab.anim_w - 2.0 && (12.0..=42.0).contains(&y) {
                    return (Some(tab.id), Some(tab.id));
                }
                return (Some(tab.id), None);
            }
        }
        (None, None)
    }

    pub fn on_cursor_move(&mut self, x: f32, y: f32, viewport_w: f32) -> bool {
        self.cursor_pos = [x, y];
        let prev = (self.hover_tab_id, self.hover_close_id, self.hover_plus, self.hover_url_bar);
        self.hover_plus = self.hit_test_plus(x, y);
        if self.hover_plus { self.hover_tab_id = None; self.hover_close_id = None; }
        else { let (ht, hc) = self.hit_test_tab(x, y); self.hover_tab_id = ht; self.hover_close_id = hc; }
        self.hover_url_bar = self.hit_test_url_bar(x, y, viewport_w);
        let changed = prev != (self.hover_tab_id, self.hover_close_id, self.hover_plus, self.hover_url_bar);
        if changed { self.animating = true; }
        changed
    }

    pub fn on_click(&mut self, x: f32, y: f32, viewport_w: f32) -> ClickAction {
        self.cursor_pos = [x, y];
        if self.hit_test_plus(x, y) { self.animating = true; return ClickAction::NewTab; }
        let (ht, hc) = self.hit_test_tab(x, y);
        if let Some(cid) = hc { self.animating = true; return ClickAction::TabClose(cid); }
        if let Some(tid) = ht { self.url_focused = false; self.animating = true; return ClickAction::TabSwitched(tid); }
        if self.hit_test_url_bar(x, y, viewport_w) { self.focus_url_bar(true); return ClickAction::UrlBarFocused; }
        self.focus_url_bar(false);
        ClickAction::None
    }

    pub fn tick(&mut self, dt: f32, fps_budget: u32, viewport_w: f32, now: Instant) {
        if fps_budget == 0 { return; }
        let k_pos = 1.0 - (-18.0 * dt).exp();
        let k_fast = 1.0 - (-22.0 * dt).exp();
        let open_count = self.open_tab_count();
        let avail = (viewport_w - GAP * 2.0 - PLUS_W - GAP).max(80.0);
        let target_w = ((avail - GAP * (open_count.saturating_sub(1) as f32)) / open_count as f32).clamp(48.0, 240.0);
        let mut running_x = GAP;
        let mut active_tx = GAP;
        let mut active_tw = target_w;
        let mut still_anim = false;

        for tab in &mut self.tabs {
            if let Some(until) = tab.loading_until && now >= until {
                tab.loading_until = None;
                if matches!(tab.status, TabLoadStatus::Loading) { tab.status = TabLoadStatus::Loaded(200); }
            }
            if tab.closing {
                tab.anim_open += (0.0 - tab.anim_open) * k_fast;
                tab.anim_w += (0.0 - tab.anim_w) * k_fast;
                if tab.anim_open > 0.02 || tab.anim_w > 6.0 { still_anim = true; }
                continue;
            }
            let tx = running_x;
            running_x += target_w + GAP;
            if !tab.initialized { tab.anim_x = tx; tab.anim_w = (target_w * 0.15).max(16.0); tab.anim_open = 0.0; tab.initialized = true; }
            tab.anim_x += (tx - tab.anim_x) * k_pos;
            tab.anim_w += (target_w - tab.anim_w) * k_pos;
            tab.anim_open += (1.0 - tab.anim_open) * k_pos;
            let hover_target = if self.hover_tab_id == Some(tab.id) { 1.0 } else { 0.0 };
            let close_target = if self.hover_close_id == Some(tab.id) { 1.0 } else { 0.0 };
            tab.anim_hover += (hover_target - tab.anim_hover) * k_fast;
            tab.anim_close_hover += (close_target - tab.anim_close_hover) * k_fast;
            if (tx - tab.anim_x).abs() > 0.3 || (target_w - tab.anim_w).abs() > 0.3 || (1.0 - tab.anim_open).abs() > 0.01 || (hover_target - tab.anim_hover).abs() > 0.01 || (close_target - tab.anim_close_hover).abs() > 0.01 {
                still_anim = true;
            }
            if tab.id == self.active_tab_id { active_tx = tx; active_tw = target_w; }
        }

        self.tabs.retain(|t| !(t.closing && t.anim_open <= 0.02 && t.anim_w <= 6.0));
        self.active_pill_x += (active_tx - self.active_pill_x) * k_pos;
        self.active_pill_w += (active_tw - self.active_pill_w) * k_pos;
        let plus_target_x = running_x.min(viewport_w - GAP - PLUS_W);
        self.plus_anim_x += (plus_target_x - self.plus_anim_x) * k_pos;

        let ph_t = if self.hover_plus { 1.0 } else { 0.0 };
        let uh_t = if self.hover_url_bar { 1.0 } else { 0.0 };
        let uf_t = if self.url_focused { 1.0 } else { 0.0 };
        self.plus_hover_anim += (ph_t - self.plus_hover_anim) * k_fast;
        self.url_hover_anim += (uh_t - self.url_hover_anim) * k_fast;
        self.url_focus_anim += (uf_t - self.url_focus_anim) * k_fast;

        if (active_tx - self.active_pill_x).abs() > 0.3 || (active_tw - self.active_pill_w).abs() > 0.3 || (plus_target_x - self.plus_anim_x).abs() > 0.3 || (ph_t - self.plus_hover_anim).abs() > 0.01 || (uh_t - self.url_hover_anim).abs() > 0.01 || (uf_t - self.url_focus_anim).abs() > 0.01 {
            still_anim = true;
        }
        if self.url_focused { self.cursor_blink_phase = (self.cursor_blink_phase + dt) % 1.0; still_anim = true; } else { self.cursor_blink_phase = 0.0; }
        let active_loading = self.active_tab().is_some_and(|t| matches!(t.status, TabLoadStatus::Loading));
        if active_loading { self.loading_phase = (self.loading_phase + dt * 1.15) % 1.0; still_anim = true; } else { self.loading_phase = 0.0; }
        self.animating = still_anim;
    }

    pub fn build_ui_instances(&mut self, viewport_w: f32, live_count: usize) -> &[RectInstance] {
        self.rect_buf.clear();
        self.rect_buf.push(RectInstance { pos: [0.0, 0.0], size: [viewport_w, CHROME_H], radius: 0.0, _pad: 0.0, color: [0.07, 0.08, 0.11, 1.0] });
        self.rect_buf.push(RectInstance { pos: [0.0, CHROME_H - 1.0], size: [viewport_w, 1.0], radius: 0.0, _pad: 0.0, color: [0.18, 0.21, 0.29, 1.0] });

        for tab in &self.tabs {
            let a = tab.anim_open.clamp(0.0, 1.0);
            if a < 0.02 || tab.anim_w < 6.0 { continue; }
            let active = tab.id == self.active_tab_id && !tab.closing;
            let y = 8.0 + (1.0 - a) * 12.0;
            let h = TAB_BAR_H - 12.0;
            let base = if active { [0.16, 0.23, 0.34, a] }
                else if tab.discarded { [0.10 + tab.anim_hover * 0.05, 0.11 + tab.anim_hover * 0.05, 0.16 + tab.anim_hover * 0.06, a * 0.92] }
                else { [0.11 + tab.anim_hover * 0.06, 0.13 + tab.anim_hover * 0.06, 0.18 + tab.anim_hover * 0.08, a] };
            self.rect_buf.push(RectInstance { pos: [tab.anim_x, y], size: [tab.anim_w, h], radius: 10.0, _pad: 0.0, color: base });
            if tab.anim_w >= 36.0 {
                self.rect_buf.push(RectInstance { pos: [tab.anim_x + 11.0, y + 15.0], size: [10.0, 10.0], radius: 5.0, _pad: 0.0, color: status_color(tab.status, tab.discarded, a) });
            }
            if self.close_btn_visible(tab) && tab.anim_w >= 46.0 {
                let cb_a = a * (0.16 + tab.anim_hover * 0.22 + tab.anim_close_hover * 0.62).clamp(0.0, 1.0);
                let cb_col = [0.26 + tab.anim_close_hover * 0.56, 0.29 - tab.anim_close_hover * 0.07, 0.38 - tab.anim_close_hover * 0.10, cb_a];
                self.rect_buf.push(RectInstance { pos: [tab.anim_x + tab.anim_w - 26.0, y + 9.0], size: [20.0, 22.0], radius: 6.0, _pad: 0.0, color: cb_col });
            }
        }

        let pill_w = (self.active_pill_w - 24.0).max(8.0);
        self.rect_buf.push(RectInstance { pos: [self.active_pill_x + 12.0, TAB_BAR_H - 6.0], size: [pill_w, 3.0], radius: 1.5, _pad: 0.0, color: [0.28, 0.80, 0.72, 0.96] });

        let pb = 0.12 + self.plus_hover_anim * 0.10;
        self.rect_buf.push(RectInstance { pos: [self.plus_anim_x, PLUS_Y], size: [PLUS_W, PLUS_H], radius: 10.0, _pad: 0.0, color: [pb, pb + 0.02, pb + 0.07, 1.0] });
        let pc = [0.78 + self.plus_hover_anim * 0.22, 0.84 + self.plus_hover_anim * 0.16, 0.94 + self.plus_hover_anim * 0.06, 1.0];
        let cx = self.plus_anim_x + PLUS_W * 0.5;
        let cy = PLUS_Y + PLUS_H * 0.5;
        self.rect_buf.push(RectInstance { pos: [cx - 6.5, cy - 1.2], size: [13.0, 2.4], radius: 1.2, _pad: 0.0, color: pc });
        self.rect_buf.push(RectInstance { pos: [cx - 1.2, cy - 6.5], size: [2.4, 13.0], radius: 1.2, _pad: 0.0, color: pc });

        let (ux, uw) = self.url_bar_rect(viewport_w);
        if self.url_focus_anim > 0.01 {
            self.rect_buf.push(RectInstance { pos: [ux - 2.0, URL_BAR_Y - 2.0], size: [uw + 4.0, URL_BAR_H + 4.0], radius: 12.0, _pad: 0.0, color: [0.28, 0.78, 0.74, 0.78 * self.url_focus_anim] });
        }
        let ur = 0.11 + self.url_hover_anim * 0.03 + self.url_focus_anim * 0.05;
        let ug = 0.13 + self.url_hover_anim * 0.03 + self.url_focus_anim * 0.06;
        let ub = 0.19 + self.url_hover_anim * 0.04 + self.url_focus_anim * 0.09;
        self.rect_buf.push(RectInstance { pos: [ux, URL_BAR_Y], size: [uw, URL_BAR_H], radius: 10.0, _pad: 0.0, color: [ur, ug, ub, 1.0] });

        let (act_status, act_disc, act_loading) = self.active_tab().map(|t| (t.status, t.discarded, matches!(t.status, TabLoadStatus::Loading))).unwrap_or((TabLoadStatus::Idle, false, false));
        self.rect_buf.push(RectInstance { pos: [ux + 12.0, URL_BAR_Y + 14.0], size: [12.0, 12.0], radius: 6.0, _pad: 0.0, color: status_color(act_status, act_disc, 1.0) });

        if self.url_focused && self.cursor_blink_phase < 0.55 {
            let max_chars = ((uw - 48.0) / 12.0).floor().max(1.0) as usize;
            let shown_len = self.url_input.chars().count().min(max_chars);
            let caret_x = ux + 34.0 + shown_len as f32 * 12.0 + 1.0;
            self.rect_buf.push(RectInstance { pos: [caret_x, URL_BAR_Y + 10.0], size: [2.0, 20.0], radius: 1.0, _pad: 0.0, color: [0.42, 0.92, 0.86, 1.0] });
        }

        if act_loading {
            let beam_w = (uw * 0.28).max(48.0);
            let t = self.loading_phase % 1.0;
            let bx = ux + (uw + beam_w) * t - beam_w;
            let left = bx.max(ux + 6.0);
            let right = (bx + beam_w).min(ux + uw - 6.0);
            if right > left {
                self.rect_buf.push(RectInstance { pos: [left, URL_BAR_Y + URL_BAR_H - 3.0], size: [right - left, 2.5], radius: 1.25, _pad: 0.0, color: [0.30, 0.85, 0.78, 0.95] });
            }
        }

        let bx = ux + uw + GAP;
        let open_n = self.open_tab_count();
        let ram_color = if live_count < open_n { [0.14, 0.22, 0.26, 1.0] } else { [0.11, 0.14, 0.20, 1.0] };
        self.rect_buf.push(RectInstance { pos: [bx, URL_BAR_Y], size: [BADGE_W, URL_BAR_H], radius: 10.0, _pad: 0.0, color: ram_color });
        &self.rect_buf
    }

    pub fn build_glyph_instances(&mut self, viewport_w: f32, live_count: usize) -> &[GlyphInstance] {
        self.glyph_buf.clear();
        for tab in &self.tabs {
            let a = tab.anim_open.clamp(0.0, 1.0);
            if a < 0.08 || tab.anim_w < 38.0 { continue; }
            let y = 8.0 + (1.0 - a) * 12.0;
            let show_close = self.close_btn_visible(tab);
            let text_max = if show_close { tab.anim_w - 58.0 } else { tab.anim_w - 30.0 };
            if text_max >= 12.0 {
                let col = if tab.id == self.active_tab_id { [0.95, 0.98, 1.0, a] } else if tab.discarded { [0.64, 0.68, 0.78, a] } else { [0.82, 0.86, 0.93, a] };
                let label = if tab.title.trim().is_empty() { "TAB" } else { tab.title.as_str() };
                push_ascii_line(&mut self.glyph_buf, label, tab.anim_x + 28.0, y + 13.5, 1.85, text_max, col);
            }
            if show_close && tab.anim_w >= 46.0 {
                let x_col = [0.85 + tab.anim_close_hover * 0.15, 0.88 + tab.anim_close_hover * 0.12, 0.94 + tab.anim_close_hover * 0.06, a];
                push_ascii_line(&mut self.glyph_buf, "X", tab.anim_x + tab.anim_w - 20.5, y + 14.0, 1.7, 16.0, x_col);
            }
        }

        let (ux, uw) = self.url_bar_rect(viewport_w);
        let max_w = (uw - 48.0).max(60.0);
        let max_chars = (max_w / 12.0).floor().max(1.0) as usize;
        let shown: String = if self.url_focused {
            let count = self.url_input.chars().count();
            self.url_input.chars().skip(count.saturating_sub(max_chars)).collect()
        } else {
            self.url_input.chars().take(max_chars).collect()
        };
        push_ascii_line(&mut self.glyph_buf, &shown, ux + 34.0, URL_BAR_Y + 13.0, 2.0, max_w, [0.96, 0.98, 1.0, 1.0]);

        let bx = ux + uw + GAP;
        let open_n = self.open_tab_count();
        let badge = format!("{live_count}/{open_n} RAM");
        let b_col = if live_count < open_n { [0.45, 0.88, 0.82, 1.0] } else { [0.72, 0.78, 0.88, 1.0] };
        push_ascii_line(&mut self.glyph_buf, &badge, bx + 13.0, URL_BAR_Y + 14.5, 1.55, BADGE_W - 20.0, b_col);
        &self.glyph_buf
    }
}

fn push_ascii_line(out: &mut Vec<GlyphInstance>, text: &str, x: f32, y: f32, scale: f32, max_w: f32, color: [f32; 4]) {
    let cols = 16.0_f32;
    let rows = 6.0_f32;
    let gw = 5.0_f32;
    let gh = 7.0_f32;
    let adv = (gw + 1.0) * scale;
    let mut cx = x;
    for ch in text.bytes() {
        if cx + gw * scale > x + max_w { break; }
        let code = if (32..=127).contains(&ch) { ch } else { b'?' };
        let idx = (code - 32) as f32;
        let gx = idx % cols;
        let gy = (idx / cols).floor();
        out.push(GlyphInstance {
            pos: [cx, y],
            size: [gw * scale, gh * scale],
            uv_min: [(gx * gw) / (cols * gw), (gy * gh) / (rows * gh)],
            uv_max: [((gx + 1.0) * gw) / (cols * gw), ((gy + 1.0) * gh) / (rows * gh)],
            color,
        });
        cx += adv;
    }
}

fn status_color(status: TabLoadStatus, discarded: bool, alpha: f32) -> [f32; 4] {
    if discarded { return [0.55, 0.48, 0.86, alpha]; }
    match status {
        TabLoadStatus::Error => [0.88, 0.28, 0.32, alpha],
        TabLoadStatus::Loaded(_) => [0.24, 0.80, 0.64, alpha],
        TabLoadStatus::Loading => [0.94, 0.74, 0.24, alpha],
        TabLoadStatus::Idle => [0.46, 0.54, 0.68, alpha],
    }
}

fn normalize_url_or_search(raw: &str) -> Option<String> {
    let t = raw.trim();
    if t.is_empty() { return Some(GOOGLE_HOME.into()); }
    if t.starts_with("http://") || t.starts_with("https://") { return Some(t.into()); }
    if !t.contains(char::is_whitespace) && (t.contains('.') || t.eq_ignore_ascii_case("localhost")) {
        return Some(format!("https://{t}"));
    }
    let enc: String = t.bytes().flat_map(|b| match b {
        b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => vec![b as char],
        b' ' => vec!['+'],
        _ => format!("%{b:02X}").chars().collect(),
    }).collect();
    Some(format!("https://www.google.com/search?q={enc}"))
}