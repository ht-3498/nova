use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabState {
    Active,
    Throttled,
    Frozen,
}

impl TabState {
    pub fn target_fps(self) -> u32 {
        match self {
            TabState::Active => 120,
            TabState::Throttled => 30,
            TabState::Frozen => 0,
        }
    }

    pub fn frame_interval(self) -> Option<Duration> {
        let fps = self.target_fps();
        if fps == 0 {
            None
        } else {
            Some(Duration::from_secs_f64(1.0 / fps as f64))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeSchedule {
    WaitForever,
    WaitUntil(Instant),
}

pub struct TabScheduler {
    pub state: TabState,
    pub last_activity: Instant,
    pub freeze_after: Duration,
}

impl Default for TabScheduler {
    fn default() -> Self {
        Self {
            state: TabState::Active,
            last_activity: Instant::now(),
            freeze_after: Duration::from_secs(60),
        }
    }
}

impl TabScheduler {
    pub fn on_focus(&mut self, focused: bool, now: Instant) {
        if focused {
            self.state = TabState::Active;
            self.last_activity = now;
        } else if self.state == TabState::Active {
            self.state = TabState::Throttled;
        }
    }

    pub fn on_user_input(&mut self, now: Instant) {
        self.state = TabState::Active;
        self.last_activity = now;
    }

    pub fn on_occluded(&mut self, occluded: bool, focused: bool, now: Instant) {
        if occluded {
            self.state = TabState::Frozen;
        } else {
            self.on_focus(focused, now);
        }
    }

    pub fn poll_freeze(&mut self, now: Instant) -> bool {
        if self.state == TabState::Throttled
            && now.saturating_duration_since(self.last_activity) >= self.freeze_after
        {
            self.state = TabState::Frozen;
            return true;
        }
        false
    }

    pub fn next_wake(&self, now: Instant, last_render: Instant, animating: bool) -> WakeSchedule {
        match self.state {
            TabState::Frozen => WakeSchedule::WaitForever,
            TabState::Throttled => {
                let freeze_deadline = self.last_activity + self.freeze_after;
                let next_frame = match self.state.frame_interval() {
                    Some(interval) => last_render + interval,
                    None => freeze_deadline,
                };
                WakeSchedule::WaitUntil(next_frame.min(freeze_deadline).max(now))
            }
            TabState::Active => {
                if !animating {
                    return WakeSchedule::WaitForever;
                }
                match self.state.frame_interval() {
                    Some(interval) => WakeSchedule::WaitUntil((last_render + interval).max(now)),
                    None => WakeSchedule::WaitForever,
                }
            }
        }
    }
}
