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
        }
    }
}

#[derive(Debug)]
pub struct Compositor {
    pub tabs: Vec<TabEntry>,
    pub active_tab: usize,
    pub hover_tab: Option<usize>,
    pub hover_close: Option<usize>,
    pub hover_add: bool,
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
            cursor_pos: [0.0, 0.0],
            indicator_x: 8.0,
            indicator_w: 220.0,
            pulse_phase: 0.0,
        }
    }
}

struct BarLayout {
    add_rect: [f32; 4],
    tab_rects: Vec<[f32; 4]>,
    close_rects: Vec<[f32; 4]>,
}

impl Compositor {
    pub fn active_url(&self) -> &str {
        self.tabs
            .get(self.active_tab)
            .map(|t| t.url.as_str())
            .unwrap_or(DEFAULT_URL)
    }

    pub fn add_tab(&mut self, url: Option<&str>) -> usize {
        if self.tabs.len() >= MAX_TABS {
            return self.active_tab;
        }
        self.tabs.push(TabEntry::new(url.unwrap_or(DEFAULT_URL)));
        self.active_tab = self.tabs.len() - 1;
        self.active_tab
    }

    pub fn close_tab(&mut self, index: usize) -> bool {
        if index >= self.tabs.len() {
            return false;
        }
        if self.tabs.len() == 1 {
            self.tabs[0] = TabEntry::new(DEFAULT_URL);
            self.active_tab = 0;
            return true;
        }
        self.tabs.remove(index);
        if self.active_tab >= self.tabs.len() {
            self.active_tab = self.tabs.len() - 1;
        } else if index < self.active_tab {
            self.active_tab -= 1;
        }
        true
    }

    pub fn select_tab(&mut self, index: usize) -> bool {
        if index < self.tabs.len() {
            self.active_tab = index;
            return true;
        }
        false
    }

    pub fn on_scroll(&mut self, delta_y: f32) {
        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            tab.velocity_y += delta_y * 28.0;
        }
    }

    pub fn is_animating(&self) -> bool {
        let any_vel = self.tabs.iter().any(|t| t.velocity_y.abs() > 0.15);
        let any_open = self.tabs.iter().any(|t| (t.open_anim - 1.0).abs() > 0.01);
        let any_loading = self.tabs.iter().any(|t| t.status == TabLoadStatus::Loading);
        any_vel || any_open || any_loading
    }

    fn compute_bar_layout(&self, viewport_w: f32) -> BarLayout {
        let bar_h = 52.0;
        let gap = 8.0;
        let add_w = 40.0;
        let add_x = (viewport_w - gap - add_w).max(gap);
        let add_rect = [add_x, 8.0, add_w, bar_h - 16.0];

        let count = self.tabs.len().max(1);
        let usable_w = (add_x - gap * (count as f32 + 1.0)).max(64.0);
        let tab_w = usable_w / count as f32;

        let mut tab_rects = Vec::with_capacity(count);
        let mut close_rects = Vec::with_capacity(count);
        for i in 0..count {
            let x = gap + i as f32 * (tab_w + gap);
            let y = 8.0;
            let h = bar_h - 16.0;
            tab_rects.push([x, y, tab_w, h]);
            let close_size = 18.0;
            let close_x = (x + tab_w - close_size - 8.0).max(x);
            let close_y = y + (h - close_size) * 0.5;
            close_rects.push([close_x, close_y, close_size, close_size]);
        }

        BarLayout {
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
        let layout = self.compute_bar_layout(viewport_w);
        self.hover_add = Self::point_in_rect(x, y, layout.add_rect);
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
        let layout = self.compute_bar_layout(viewport_w);

        if Self::point_in_rect(x, y, layout.add_rect) {
            let idx = self.add_tab(Some(DEFAULT_URL));
            return ClickAction::AddTab(idx);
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
        }

        let layout = self.compute_bar_layout(viewport_w);
        if let Some(r) = layout.tab_rects.get(self.active_tab) {
            self.indicator_x += (r[0] - self.indicator_x) * blend;
            self.indicator_w += (r[2] - self.indicator_w) * blend;
        }

        if let Some(tab) = self.tabs.get_mut(self.active_tab) {
            let bar_h = 52.0;
            let card_h = 124.0;
            let card_gap = 16.0;
            let total_cards = tab.card_count.max(1);
            let content_h = total_cards as f32 * (card_h + card_gap);
            let visible_h = (viewport_h - bar_h - 28.0).max(card_h);
            let min_scroll = -(content_h - visible_h).max(0.0);
            if tab.scroll_y > 0.0 {
                tab.scroll_y = 0.0;
                tab.velocity_y = 0.0;
            } else if tab.scroll_y < min_scroll {
                tab.scroll_y = min_scroll;
                tab.velocity_y = 0.0;
            }
        }

        self.pulse_phase = (self.pulse_phase + dt * 3.0) % 62.83185;
    }

    pub fn set_tab_loading(&mut self, tab_index: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Loading;
        }
    }

    pub fn apply_page_summary(&mut self, tab_index: usize, status: u16, card_count: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Loaded(status);
            tab.card_count = card_count.clamp(1, 24);
        }
    }

    pub fn set_tab_error(&mut self, tab_index: usize) {
        if let Some(tab) = self.tabs.get_mut(tab_index) {
            tab.status = TabLoadStatus::Error;
            tab.card_count = 1;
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
        let mut rects = Vec::with_capacity(24);
        let bar_h = 52.0;
        let layout = self.compute_bar_layout(viewport_w);

        rects.push(RectInstance {
            pos: [0.0, 0.0],
            size: [viewport_w, bar_h],
            radius: 0.0,
            _pad: 0.0,
            color: [0.07, 0.08, 0.11, 1.0],
        });

        for (i, tab) in self.tabs.iter().enumerate() {
            let r = layout.tab_rects[i];
            let is_active = i == self.active_tab;
            let is_hover = self.hover_tab == Some(i);
            let scale = 0.92 + 0.08 * tab.open_anim;
            let w = r[2] * scale;
            let x = r[0] + (r[2] - w) * 0.5;
            let mut color = match tab.status {
                TabLoadStatus::Error => [0.55, 0.18, 0.22, 1.0],
                TabLoadStatus::Loaded(_) if is_active => [0.16, 0.44, 0.68, 1.0],
                TabLoadStatus::Loaded(_) => [0.13, 0.22, 0.34, 1.0],
                TabLoadStatus::Loading => {
                    let wave = 0.08 * self.pulse_phase.sin().abs();
                    [0.26 + wave, 0.42 + wave, 0.78, 1.0]
                }
                TabLoadStatus::Idle if is_active => [0.22, 0.38, 0.66, 1.0],
                TabLoadStatus::Idle => [0.13, 0.16, 0.22, 1.0],
            };
            if is_hover && !is_active {
                color[0] = f32::min(color[0] + 0.07, 1.0);
                color[1] = f32::min(color[1] + 0.07, 1.0);
                color[2] = f32::min(color[2] + 0.09, 1.0);
            }
            rects.push(RectInstance {
                pos: [x, r[1]],
                size: [w, r[3]],
                radius: 10.0,
                _pad: 0.0,
                color,
            });

            let c = layout.close_rects[i];
            let close_color = if self.hover_close == Some(i) {
                [0.85, 0.28, 0.32, 1.0]
            } else {
                [0.92, 0.94, 0.98, 0.45]
            };
            rects.push(RectInstance {
                pos: [c[0], c[1]],
                size: [c[2], c[3]],
                radius: 6.0,
                _pad: 0.0,
                color: close_color,
            });
        }

        rects.push(RectInstance {
            pos: [self.indicator_x, bar_h - 4.0],
            size: [self.indicator_w, 3.0],
            radius: 1.5,
            _pad: 0.0,
            color: [0.38, 0.72, 1.0, 1.0],
        });

        let a = layout.add_rect;
        let add_color = if self.hover_add {
            [0.24, 0.54, 0.86, 1.0]
        } else {
            [0.16, 0.22, 0.32, 1.0]
        };
        rects.push(RectInstance {
            pos: [a[0], a[1]],
            size: [a[2], a[3]],
            radius: 10.0,
            _pad: 0.0,
            color: add_color,
        });

        if let Some(tab) = self.tabs.get(self.active_tab) {
            let margin_x = 32.0;
            let card_w = (viewport_w - margin_x * 2.0).max(180.0);
            let card_h = 124.0;
            let card_gap = 16.0;
            let base_y = bar_h + 24.0 + tab.scroll_y;
            let count = tab.card_count.max(1);

            for i in 0..count {
                let y = base_y + i as f32 * (card_h + card_gap);
                if y + card_h < bar_h || y > viewport_h {
                    continue;
                }
                let enter = ((tab.open_anim - i as f32 * 0.04).clamp(0.0, 1.0));
                let slide_x = (1.0 - enter) * 28.0;
                let shift = (i as f32 * 0.35 + self.pulse_phase * 0.15).sin() * 0.03;
                let color = match tab.status {
                    TabLoadStatus::Error => [0.36, 0.14, 0.18, enter],
                    TabLoadStatus::Loaded(_) => [
                        (0.12 + shift).clamp(0.0, 1.0),
                        (0.28 - shift * 0.5).clamp(0.0, 1.0),
                        (0.42 + shift).clamp(0.0, 1.0),
                        enter,
                    ],
                    TabLoadStatus::Loading => [
                        (0.16 + shift).clamp(0.0, 1.0),
                        (0.22 + shift).clamp(0.0, 1.0),
                        (0.36 + shift).clamp(0.0, 1.0),
                        enter,
                    ],
                    TabLoadStatus::Idle => [
                        (0.14 + shift).clamp(0.0, 1.0),
                        (0.18 - shift * 0.5).clamp(0.0, 1.0),
                        (0.28 + shift).clamp(0.0, 1.0),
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickAction {
    None,
    AddTab(usize),
    CloseTab,
    SwitchTab(usize),
}
