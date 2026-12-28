pub mod glyph_batch;
pub mod font;
use bytemuck::{Pod, Zeroable};

pub const DEFAULT_URL: &str = "https://www.google.com";
pub const MAX_TABS: usize = 16;

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct RectInstance {
    pub pos: [f32; 2],
    pub size: [f32; 2],
    pub radius: f32,
    pub _pad: f32,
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

#[derive(Debug, Clone)]
pub struct TabEntry {
    pub url: String,
    pub status: TabLoadStatus,
    pub card_count: usize,
    pub scroll_y: f32,
    pub velocity_y: f32,
    pub open_anim: f32,
    pub progress: f32,
}

impl TabEntry {
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            status: TabLoadStatus::Idle,
            card_count: 6,
            scroll_y: 0.0,
            velocity_y: 0.0,
            open_anim: 0.0,
            progress: 0.15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    None,
    AddTab(usize),
    CloseTab,
    SwitchTab(usize),
    FocusAddressBar,
    Reload,
    GoHome,
}

#[derive(Debug)]
pub struct Compositor {
    pub tabs: Vec<TabEntry>,
    pub active_tab: usize,
    pub hover_tab: Option<usize>,
    pub hover_close: Option<usize>,
    pub hover_add: bool,
    pub hover_bar: bool,
    pub hover_reload: bool,
    pub hover_home: bool,
    pub address_focused: bool,
    pub address_text: String,
    pub cursor_pos: [f32; 2],
    pub indicator_x: f32,
    pub indicator_w: f32,
    pub pulse_phase: f32,
}

impl Default for Compositor {
    fn default() -> Self {
        Self {
            tabs: vec![TabEntry::new(DEFAULT_URL)],
            active_tab: 0,
            hover_tab: None,
            hover_close: None,
            hover_add: false,
            hover_bar: false,
            hover_reload: false,
            hover_home: false,
            address_focused: false,
            address_text: DEFAULT_URL.to_owned(),
            cursor_pos: [0.0, 0.0],
            indicator_x: 10.0,
            indicator_w: 220.0,
            pulse_phase: 0.0,
        }
    }
}

struct ChromeLayout {
    tab_bar_h: f32,
    nav_bar_h: f32,
    home_rect: [f32; 4],
    reload_rect: [f32; 4],
    address_rect: [f32; 4],
    add_rect: [f32; 4],
    tab_rects: Vec<[f32; 4]>,
    close_rects: Vec<[f32; 4]>,
}

pub fn normalize_navigation_input(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return DEFAULT_URL.to_owned();
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return trimmed.to_owned();
    }
    let has_space = trimmed.contains(char::is_whitespace);
    let looks_like_host = !has_space
        && (trimmed.contains('.') || trimmed.starts_with("localhost"))
        && !trimmed.starts_with('?');
    if looks_like_host {
        return format!("https://{trimmed}");
    }
    let encoded: String = trimmed
        .bytes()
        .flat_map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                vec![b as char]
            }
            b' ' => vec!['+'],
            _ => format!("%{b:02X}").chars().collect(),
        })
        .collect();
    format!("https://www.google.com/search?q={encoded}")
}

impl Compositor {
    pub fn active_url(&self) -> &str {
        self.tabs
            .get(self.active_tab)
            .map(|t| t.url.as_str())
            .unwrap_or(DEFAULT_URL)
    }

    pub fn sync_address_to_active(&mut self) {
        self.address_text = self.active_url().to_owned();
    }

    pub fn focus_address_bar(&mut self) {
        self.address_focused = true;
        self.address_text = self.active_url().to_owned();
    }

    pub fn commit_address_bar(&mut self) -> Option<(usize, String)> {
        let target = normalize_navigation_input(&self.address_text);
        self.address_focused = false;
        self.address_text = target.clone();
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.url = target.clone();
            tab.progress = 0.25;
            return Some((self.active_tab, target));
        }
        None
    }

    pub fn append_address_text(&mut self, text: &str) {
        if !self.address_focused {
            return;
        }
        for ch in text.chars() {
            if !ch.is_control() {
                self.address_text.push(ch);
            }
        }
    }

    pub fn backspace_address_text(&mut self) {
        if self.address_focused {
            self.address_text.pop();
        }
    }

    pub fn add_tab(&mut self, url: Option<&str>) -> usize {
        if self.tabs.len() >= MAX_TABS {
            return self.active_tab;
        }
        let target = url.unwrap_or(DEFAULT_URL);
        self.tabs.push(TabEntry::new(target));
        self.active_tab = self.tabs.len() - 1;
        self.address_focused = false;
        self.address_text = target.to_owned();
        self.active_tab
    }

    pub fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        if self.tabs.len() == 1 {
            self.tabs[0] = TabEntry::new(DEFAULT_URL);
            self.active_tab = 0;
            self.address_focused = false;
            self.address_text = DEFAULT_URL.to_owned();
            return true;
        }
        self.tabs.remove(index);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if index < self.active_tab {
            self.active_tab -= 1;
        }
        self.address_focused = false;
        self.address_text = self.active_url().to_owned();
        true
    }

    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active_tab = index;
            self.address_focused = false;
            self.address_text = self.active_url().to_owned();
            return true;
        }
        false
    }

    pub fn on_scroll(&mut self, delta_y: f32) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.velocity_y += delta_y * 30.0;
        }
    }

    pub fn is_animating(&self) -> bool {
        let any_vel = self.tabs.iter().any(|t| t.velocity_y.abs() > 0.15);
        let any_open = self.tabs.iter().any(|t| (t.open_anim - 1.0).abs() > 0.01);
        let any_loading = self.tabs.iter().any(|t| t.status == TabLoadStatus::Loading);
        any_vel || any_open || any_loading || self.address_focused
    }

    fn compute_chrome_layout(&self, viewport_w: f32) -> ChromeLayout {
        let tab_bar_h = 46.0;
        let nav_bar_h = 54.0;
        let gap = 8.0;
        let add_w = 38.0;
        let add_x = (viewport_w - gap - add_w).max(gap);
        let add_rect = [add_x, 7.0, add_w, tab_bar_h - 14.0];

        let count = self.tabs.len().max(1);
        let usable_w = (add_x - gap * (count as f32 + 1.0)).max(72.0);
        let tab_w = usable_w / count as f32;

        let mut tab_rects = Vec::with_capacity(count);
        let mut close_rects = Vec::with_capacity(count);
        for i in 0..count {
            let x = gap + i as f32 * (tab_w + gap);
            let y = 7.0;
            let h = tab_bar_h - 14.0;
            tab_rects.push([x, y, tab_w, h]);
            let close_size = 16.0;
            let close_x = (x + tab_w - close_size - 8.0).max(x);
            let close_y = y + (h - close_size) * 0.5;
            close_rects.push([close_x, close_y, close_size, close_size]);
        }

        let nav_y = tab_bar_h + 7.0;
        let btn_h = nav_bar_h - 14.0;
        let home_rect = [14.0, nav_y, 38.0, btn_h];
        let reload_rect = [60.0, nav_y, 38.0, btn_h];
        let addr_x = 108.0;
        let addr_w = (viewport_w - addr_x - 14.0).max(120.0);
        let address_rect = [addr_x, nav_y, addr_w, btn_h];

        ChromeLayout {
            tab_bar_h,
            nav_bar_h,
            home_rect,
            reload_rect,
            address_rect,
            add_rect,
            tab_rects,
            close_rects,
        }
    }

    fn point_in_rect(px: f32, py: f32, r: [f32; 4]) -> bool {
        px >= r[0] && px <= r[0] + r[2] && py >= r[1] && py <= r[1] + r[3]
    }

    pub fn on_cursor_move(&mut self, x: f32, y: f32, viewport_w: f32) {
        self.cursor_pos = [x, y];
        let layout = self.compute_chrome_layout(viewport_w);
        self.hover_add = Self::point_in_rect(x, y, layout.add_rect);
        self.hover_home = Self::point_in_rect(x, y, layout.home_rect);
        self.hover_reload = Self::point_in_rect(x, y, layout.reload_rect);
        self.hover_bar = Self::point_in_rect(x, y, layout.address_rect);
        self.hover_close = None;
        self.hover_tab = None;

        for (i, r) in layout.close_rects.iter().enumerate() {
            if Self::point_in_rect(x, y, *r) {
                self.hover_close = Some(i);
                return;
            }
        }
        for (i, r) in layout.tab_rects.iter().enumerate() {
            if Self::point_in_rect(x, y, *r) {
                self.hover_tab = Some(i);
                return;
            }
        }
    }

    pub fn on_click(&mut self, x: f32, y: f32, viewport_w: f32) -> ClickAction {
        self.cursor_pos = [x, y];
        let layout = self.compute_chrome_layout(viewport_w);

        if Self::point_in_rect(x, y, layout.add_rect) {
            let idx = self.add_tab(Some(DEFAULT_URL));
            return ClickAction::AddTab(idx);
        }
        if Self::point_in_rect(x, y, layout.home_rect) {
            self.address_focused = false;
            self.address_text = DEFAULT_URL.to_owned();
            if let Some(tab) = self.tabs.get_mut(self.active_tab) {
                tab.url = DEFAULT_URL.to_owned();
            }
            return ClickAction::GoHome;
        }
        if Self::point_in_rect(x, y, layout.reload_rect) {
            self.address_focused = false;
            return ClickAction::Reload;
        }
        if Self::point_in_rect(x, y, layout.address_rect) {
            self.focus_address_bar();
            return ClickAction::FocusAddressBar;
        }
        for (i, r) in layout.close_rects.iter().enumerate() {
            if Self::point_in_rect(x, y, *r) {
                self.close_tab(i);
                return ClickAction::CloseTab;
            }
        }
        for (i, r) in layout.tab_rects.iter().enumerate() {
            if Self::point_in_rect(x, y, *r) {
                self.select_tab(i);
                return ClickAction::SwitchTab(i);
            }
        }
        self.address_focused = false;
        ClickAction::None
    }

    pub fn tick(&mut self, dt: f32, fps_budget: u32, viewport_w: f32, viewport_h: f32) {
        if fps_budget == 0 {
            return;
        }
        let blend = (1.0 - (-18.0 * dt).exp()).clamp(0.0, 1.0);
        for tab in &mut self.tabs {
            tab.open_anim += (1.0 - tab.open_anim) * blend;
            tab.scroll_y += tab.velocity_y * dt;
            tab.velocity_y *= (-11.0 * dt).exp();
            if tab.velocity_y.abs() < 0.15 {
                tab.velocity_y = 0.0;
            }
            match tab.status {
                TabLoadStatus::Loading => {
                    tab.progress = (tab.progress + dt * 0.45).min(0.92);
                }
                TabLoadStatus::Loaded(_) => {
                    tab.progress += (1.0 - tab.progress) * blend;
                }
                _ => {}
            }
        }

        let layout = self.compute_chrome_layout(viewport_w);
        if let Some(r) = layout.tab_rects.get(self.active_tab) {
            self.indicator_x += (r[0] - self.indicator_x) * blend;
            self.indicator_w += (r[2] - self.indicator_w) * blend;
        }

        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            let chrome_h = layout.tab_bar_h + layout.nav_bar_h;
            let card_h = 112.0;
            let card_gap = 14.0;
            let total_cards = tab.card_count.max(1);
            let content_h = total_cards as f32 * (card_h + card_gap);
            let visible_h = (viewport_h - chrome_h - 32.0).max(card_h);
            let min_scroll = -(content_h - visible_h).max(0.0);
            if tab.scroll_y > 0.0 {
                tab.scroll_y = 0.0;
                tab.velocity_y = 0.0;
            } else if tab.scroll_y < min_scroll {
                tab.scroll_y = min_scroll;
                tab.velocity_y = 0.0;
            }
        }

        self.pulse_phase = (self.pulse_phase + dt * 3.4) % 62.83185;
    }

    pub fn set_tab_loading(&mut self, tab_index: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Loading;
            tab.progress = 0.2;
        }
    }

    pub fn apply_page_summary(&mut self, tab_index: usize, status: u16, card_count: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Loaded(status);
            tab.card_count = card_count.clamp(1, 24);
            tab.progress = 1.0;
        }
    }

    pub fn set_tab_error(&mut self, tab_index: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Error;
            tab.card_count = 1;
            tab.progress = 1.0;
        }
    }

    pub fn clear_inactive_tabs(&mut self) {
        for (i, tab) in self.tabs.iter_mut().enumerate() {
            if i != self.active_tab {
                tab.card_count = 0;
                tab.velocity_y = 0.0;
            }
        }
    }

    pub fn build_ui_instances(&self, viewport_w: f32, viewport_h: f32) -> Vec<RectInstance> {
        let mut rects = Vec::with_capacity(32);
        let layout = self.compute_chrome_layout(viewport_w);
        let chrome_h = layout.tab_bar_h + layout.nav_bar_h;

        rects.push(RectInstance {
            pos: [0.0, 0.0],
            size: [viewport_w, chrome_h],
            radius: 0.0,
            _pad: 0.0,
            color: [0.05, 0.06, 0.10, 1.0],
        });

        for (i, tab) in self.tabs.iter().enumerate() {
            let r = layout.tab_rects[i];
            let is_active = i == self.active_tab;
            let is_hover = self.hover_tab == Some(i);
            let scale = 0.94 + 0.06 * tab.open_anim;
            let w = r[2] * scale;
            let x = r[0] + (r[2] - w) * 0.5;
            let mut color = match tab.status {
                TabLoadStatus::Error => [0.58, 0.18, 0.24, 1.0],
                TabLoadStatus::Loaded(_) if is_active => [0.14, 0.36, 0.62, 1.0],
                TabLoadStatus::Loaded(_) => [0.11, 0.18, 0.29, 1.0],
                TabLoadStatus::Loading => [0.17, 0.30, 0.58, 1.0],
                TabLoadStatus::Idle if is_active => [0.16, 0.29, 0.52, 1.0],
                TabLoadStatus::Idle => [0.10, 0.13, 0.19, 1.0],
            };
            if is_hover && !is_active {
                color[0] = (color[0] + 0.07_f32).min(1.0_f32);
                color[1] = (color[1] + 0.07_f32).min(1.0_f32);
                color[2] = (color[2] + 0.09_f32).min(1.0_f32);
            }
            rects.push(RectInstance {
                pos: [x, r[1]],
                size: [w, r[3]],
                radius: 11.0,
                _pad: 0.0,
                color,
            });

            let c = layout.close_rects[i];
            rects.push(RectInstance {
                pos: [c[0], c[1]],
                size: [c[2], c[3]],
                radius: 6.0,
                _pad: 0.0,
                color: if self.hover_close == Some(i) {
                    [0.92, 0.30, 0.38, 1.0]
                } else {
                    [0.85, 0.90, 0.98, 0.28]
                },
            });
        }

        rects.push(RectInstance {
            pos: [self.indicator_x, layout.tab_bar_h - 3.0],
            size: [self.indicator_w, 3.0],
            radius: 1.5,
            _pad: 0.0,
            color: [0.32, 0.78, 1.0, 1.0],
        });

        let a = layout.add_rect;
        rects.push(RectInstance {
            pos: [a[0], a[1]],
            size: [a[2], a[3]],
            radius: 11.0,
            _pad: 0.0,
            color: if self.hover_add {
                [0.24, 0.62, 0.96, 1.0]
            } else {
                [0.14, 0.20, 0.30, 1.0]
            },
        });

        let h = layout.home_rect;
        rects.push(RectInstance {
            pos: [h[0], h[1]],
            size: [h[2], h[3]],
            radius: 11.0,
            _pad: 0.0,
            color: if self.hover_home {
                [0.22, 0.48, 0.78, 1.0]
            } else {
                [0.12, 0.16, 0.24, 1.0]
            },
        });

        let rl = layout.reload_rect;
        rects.push(RectInstance {
            pos: [rl[0], rl[1]],
            size: [rl[2], rl[3]],
            radius: 11.0,
            _pad: 0.0,
            color: if self.hover_reload {
                [0.22, 0.48, 0.78, 1.0]
            } else {
                [0.12, 0.16, 0.24, 1.0]
            },
        });

        let ad = layout.address_rect;
        rects.push(RectInstance {
            pos: [ad[0], ad[1]],
            size: [ad[2], ad[3]],
            radius: 13.0,
            _pad: 0.0,
            color: if self.address_focused {
                [0.14, 0.22, 0.36, 1.0]
            } else if self.hover_bar {
                [0.13, 0.18, 0.28, 1.0]
            } else {
                [0.09, 0.12, 0.19, 1.0]
            },
        });

        if let Some(tab) = self.tabs.get(self.active_tab) {
            let pw = (ad[2] * tab.progress).clamp(0.0, ad[2]);
            if pw > 1.0 {
                let p_color = match tab.status {
                    TabLoadStatus::Error => [0.95, 0.32, 0.40, 0.9],
                    TabLoadStatus::Loaded(_) => [0.25, 0.88, 0.72, 0.85],
                    _ => [0.36, 0.76, 1.0, 0.9],
                };
                rects.push(RectInstance {
                    pos: [ad[0], ad[1] + ad[3] - 3.0],
                    size: [pw, 3.0],
                    radius: 1.5,
                    _pad: 0.0,
                    color: p_color,
                });
            }

            if self.address_focused {
                let blink = 0.45 + 0.55 * (self.pulse_phase * 2.0).sin().abs();
                let caret_x = (ad[0] + 18.0 + (self.address_text.chars().count() as f32 * 7.2))
                    .min(ad[0] + ad[2] - 18.0);
                rects.push(RectInstance {
                    pos: [caret_x, ad[1] + 10.0],
                    size: [2.5, ad[3] - 20.0],
                    radius: 1.0,
                    _pad: 0.0,
                    color: [0.42, 0.86, 1.0, blink],
                });
            }

            let margin_x = 28.0;
            let card_w = (viewport_w - margin_x * 2.0).max(200.0);
            let card_h = 112.0;
            let card_gap = 14.0;
            let base_y = chrome_h + 22.0 + tab.scroll_y;
            let count = tab.card_count.max(1);

            for i in 0..count {
                let y = base_y + i as f32 * (card_h + card_gap);
                if y + card_h < chrome_h || y > viewport_h {
                    continue;
                }
                let enter = (tab.open_anim - i as f32 * 0.035).clamp(0.0, 1.0);
                let slide_x = (1.0 - enter) * 24.0;
                let shift = (i as f32 * 0.35 + self.pulse_phase * 0.14).sin() * 0.025;
                let color = match tab.status {
                    TabLoadStatus::Error => [0.34, 0.13, 0.18, enter],
                    TabLoadStatus::Loaded(_) => [
                        (0.11 + shift).clamp(0.0, 1.0),
                        (0.24 - shift * 0.5).clamp(0.0, 1.0),
                        (0.39 + shift).clamp(0.0, 1.0),
                        enter,
                    ],
                    TabLoadStatus::Loading => [
                        (0.14 + shift).clamp(0.0, 1.0),
                        (0.21 + shift).clamp(0.0, 1.0),
                        (0.34 + shift).clamp(0.0, 1.0),
                        enter,
                    ],
                    TabLoadStatus::Idle => [
                        (0.12 + shift).clamp(0.0, 1.0),
                        (0.16 - shift * 0.5).clamp(0.0, 1.0),
                        (0.26 + shift).clamp(0.0, 1.0),
                        enter,
                    ],
                };
                rects.push(RectInstance {
                    pos: [margin_x + slide_x, y],
                    size: [card_w, card_h],
                    radius: 16.0,
                    _pad: 0.0,
                    color,
                });
            }
        }

        rects
    }
}
