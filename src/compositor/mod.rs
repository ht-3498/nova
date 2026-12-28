use bytemuck::{Pod, Zeroable};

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

#[derive(Debug, Default)]
pub struct Compositor {
    pub scroll_y: f32,
    pub velocity_y: f32,
    pub animation_phase: f32,
    pub active_tab: usize,
    pub hover_tab: Option<usize>,
    pub cursor_pos: [f32; 2],
    pub tab_statuses: [TabLoadStatus; 4],
    pub tab_card_counts: [usize; 4],
}

impl Compositor {
    pub fn on_scroll(&mut self, delta_y: f32) {
        self.velocity_y += delta_y * 24.0;
    }

    pub fn is_animating(&self) -> bool {
        self.velocity_y.abs() > 0.1
    }

    pub fn on_cursor_move(&mut self, x: f32, y: f32, viewport_w: f32) {
        self.cursor_pos = [x, y];
        self.hover_tab = self.hit_test_tab(x, y, viewport_w);
    }

    pub fn on_click(&mut self, x: f32, y: f32, viewport_w: f32) -> Option<usize> {
        self.cursor_pos = [x, y];
        if let Some(tab) = self.hit_test_tab(x, y, viewport_w) {
            self.active_tab = tab;
            self.scroll_y = 0.0;
            self.velocity_y = 0.0;
            return Some(tab);
        }
        None
    }

    fn hit_test_tab(&self, x: f32, y: f32, viewport_w: f32) -> Option<usize> {
        let tab_bar_h = 52.0;
        if !(8.0..=tab_bar_h - 4.0).contains(&y) {
            return None;
        }
        let tab_count = 4usize;
        let gap = 8.0;
        let usable_w = (viewport_w - gap * (tab_count as f32 + 1.0)).max(120.0);
        let tab_w = usable_w / tab_count as f32;

        for i in 0..tab_count {
            let left = gap + i as f32 * (tab_w + gap);
            let right = left + tab_w;
            if (left..=right).contains(&x) {
                return Some(i);
            }
        }
        None
    }

    pub fn tick(&mut self, dt: f32, fps_budget: u32, viewport_h: f32) {
        if fps_budget == 0 {
            return;
        }
        self.scroll_y += self.velocity_y * dt;
        self.velocity_y *= (-10.0 * dt).exp();
        if self.velocity_y.abs() < 0.1 {
            self.velocity_y = 0.0;
        }

        let tab_bar_h = 52.0;
        let card_h = 132.0;
        let card_gap = 18.0;
        let total_cards = self.tab_card_counts[self.active_tab].max(6);
        let content_h = total_cards as f32 * (card_h + card_gap);
        let visible_h = (viewport_h - tab_bar_h - 24.0).max(card_h);
        let min_scroll = -(content_h - visible_h).max(0.0);

        if self.scroll_y > 0.0 {
            self.scroll_y = 0.0;
            self.velocity_y = 0.0;
        } else if self.scroll_y < min_scroll {
            self.scroll_y = min_scroll;
            self.velocity_y = 0.0;
        }

        self.animation_phase = (self.animation_phase + dt) % 1000.0;
    }

    pub fn set_tab_loading(&mut self, tab_index: usize) {
        if tab_index < 4 {
            self.tab_statuses[tab_index] = TabLoadStatus::Loading;
        }
    }

    pub fn apply_page_summary(&mut self, tab_index: usize, status: u16, card_count: usize) {
        if tab_index < 4 {
            self.tab_statuses[tab_index] = TabLoadStatus::Loaded(status);
            self.tab_card_counts[tab_index] = card_count.clamp(1, 24);
        }
    }

    pub fn set_tab_error(&mut self, tab_index: usize) {
        if tab_index < 4 {
            self.tab_statuses[tab_index] = TabLoadStatus::Error;
            self.tab_card_counts[tab_index] = 1;
        }
    }

    pub fn clear_inactive_tabs(&mut self) {
        for i in 0..4 {
            if i != self.active_tab {
                self.tab_card_counts[i] = 0;
            }
        }
    }

    pub fn build_ui_instances(&self, viewport_w: f32, viewport_h: f32) -> Vec<RectInstance> {
        let mut rects = Vec::with_capacity(32);

        let tab_bar_h = 52.0;
        rects.push(RectInstance {
            pos: [0.0, 0.0],
            size: [viewport_w, tab_bar_h],
            radius: 0.0,
            _pad: 0.0,
            color: [0.08, 0.09, 0.13, 1.0],
        });

        let tab_count = 4usize;
        let gap = 8.0;
        let usable_w = (viewport_w - gap * (tab_count as f32 + 1.0)).max(120.0);
        let tab_w = usable_w / tab_count as f32;
        for i in 0..tab_count {
            let is_active = i == self.active_tab;
            let is_hover = self.hover_tab == Some(i);
            let mut color = match self.tab_statuses[i] {
                TabLoadStatus::Error => [0.58, 0.18, 0.22, 1.0],
                TabLoadStatus::Loaded(_) if is_active => [0.18, 0.48, 0.42, 1.0],
                TabLoadStatus::Loaded(_) => [0.14, 0.28, 0.28, 1.0],
                TabLoadStatus::Loading if is_active => [0.52, 0.40, 0.14, 1.0],
                TabLoadStatus::Loading => [0.24, 0.20, 0.12, 1.0],
                TabLoadStatus::Idle if is_active => [0.24, 0.34, 0.56, 1.0],
                TabLoadStatus::Idle => [0.14, 0.16, 0.22, 1.0],
            };
            if is_hover && !is_active {
                color[0] = f32::min(color[0] + 0.06, 1.0);
                color[1] = f32::min(color[1] + 0.06, 1.0);
                color[2] = f32::min(color[2] + 0.08, 1.0);
            }
            rects.push(RectInstance {
                pos: [gap + i as f32 * (tab_w + gap), 8.0],
                size: [tab_w, tab_bar_h - 12.0],
                radius: 10.0,
                _pad: 0.0,
                color,
            });
        }

        let card_margin_x = 32.0;
        let card_w = (viewport_w - card_margin_x * 2.0).max(200.0);
        let card_h = 132.0;
        let card_gap = 18.0;
        let base_y = tab_bar_h + 24.0 + self.scroll_y;

        let total_cards = self.tab_card_counts[self.active_tab].max(6);
        let tab_status = self.tab_statuses[self.active_tab];

        for i in 0..total_cards {
            let y = base_y + i as f32 * (card_h + card_gap);
            if y + card_h < tab_bar_h || y > viewport_h {
                continue;
            }

            let color = match tab_status {
                TabLoadStatus::Error => [0.34, 0.13, 0.16, 1.0],
                TabLoadStatus::Loaded(_) => {
                    let shift = (i as f32 * 0.3).sin() * 0.04;
                    [
                        (0.12 + shift).clamp(0.0, 1.0),
                        (0.24 - shift * 0.5).clamp(0.0, 1.0),
                        (0.28 + shift).clamp(0.0, 1.0),
                        1.0,
                    ]
                }
                _ => {
                    let shift = (i as f32 * 0.35 + self.active_tab as f32 * 0.8).sin() * 0.05;
                    [
                        (0.16 + shift).clamp(0.0, 1.0),
                        (0.19 - shift * 0.5).clamp(0.0, 1.0),
                        (0.28 + shift).clamp(0.0, 1.0),
                        1.0,
                    ]
                }
            };

            rects.push(RectInstance {
                pos: [card_margin_x, y],
                size: [card_w, card_h],
                radius: 16.0,
                _pad: 0.0,
                color,
            });
        }

        rects
    }
}
