//! The focus timer. It runs here rather than in the UI so it stays exact while
//! the dock is hidden.

use std::{
    sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError},
    thread,
    time::{Duration, Instant},
};

use serde::{Deserialize, Serialize};

use crate::utils::Result;

pub const MAX_MINUTES: u32 = 180;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    Idle,
    Running {
        ends_at: Instant,
    },
    Paused {
        remaining: Duration,
    },
    /// Stays until acknowledged so it cannot be missed.
    Finished,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum TimerAction {
    Start { minutes: u32 },
    Pause,
    Resume,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TimerView {
    phase: &'static str,
    duration_ms: u64,
    remaining_ms: u64,
}

#[derive(Default)]
struct FocusTimer {
    phase: Phase,
    duration: Duration,
}

impl FocusTimer {
    /// Actions that make no sense in the current phase are ignored.
    fn apply(&mut self, action: TimerAction, now: Instant) {
        self.phase = match (action, self.phase) {
            (TimerAction::Start { minutes }, _) => {
                self.duration = Duration::from_secs(u64::from(minutes.clamp(1, MAX_MINUTES)) * 60);
                Phase::Running {
                    ends_at: now + self.duration,
                }
            }
            (TimerAction::Pause, Phase::Running { ends_at }) => Phase::Paused {
                remaining: ends_at.saturating_duration_since(now),
            },
            (TimerAction::Resume, Phase::Paused { remaining }) => Phase::Running {
                ends_at: now + remaining,
            },
            (TimerAction::Reset, _) => Phase::Idle,
            (_, phase) => phase,
        };
    }

    /// Returns true at the moment the timer runs out.
    fn finish_if_due(&mut self, now: Instant) -> bool {
        let due = matches!(self.phase, Phase::Running { ends_at } if ends_at <= now);
        if due {
            self.phase = Phase::Finished;
        }
        due
    }

    fn view(&self, now: Instant) -> TimerView {
        let (phase, remaining) = match self.phase {
            Phase::Idle => ("idle", Duration::ZERO),
            Phase::Running { ends_at } => ("running", ends_at.saturating_duration_since(now)),
            Phase::Paused { remaining } => ("paused", remaining),
            Phase::Finished => ("finished", Duration::ZERO),
        };
        TimerView {
            phase,
            duration_ms: self.duration.as_millis() as u64,
            remaining_ms: remaining.as_millis() as u64,
        }
    }
}

#[derive(Default)]
struct Shared {
    timer: Mutex<FocusTimer>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, FocusTimer> {
        self.timer.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub struct TimerService {
    shared: Arc<Shared>,
}

impl TimerService {
    /// `on_finish` runs on the timer's own thread.
    pub fn spawn(on_finish: impl Fn(TimerView) + Send + 'static) -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let worker = shared.clone();
        thread::Builder::new()
            .name("focus-timer".into())
            .spawn(move || {
                let mut timer = worker.lock();
                loop {
                    let now = Instant::now();
                    if timer.finish_if_due(now) {
                        on_finish(timer.view(now));
                    }
                    timer = if let Phase::Running { ends_at } = timer.phase {
                        let wait = ends_at.saturating_duration_since(now);
                        let woken = worker.changed.wait_timeout(timer, wait);
                        woken.unwrap_or_else(PoisonError::into_inner).0
                    } else {
                        let woken = worker.changed.wait(timer);
                        woken.unwrap_or_else(PoisonError::into_inner)
                    };
                }
            })?;
        Ok(Self { shared })
    }

    pub fn apply(&self, action: TimerAction) -> TimerView {
        let mut timer = self.shared.lock();
        let now = Instant::now();
        timer.apply(action, now);
        self.shared.changed.notify_one();
        timer.view(now)
    }

    pub fn view(&self) -> TimerView {
        self.shared.lock().view(Instant::now())
    }

    /// Waiting does not count time spent asleep, so look again after waking.
    pub fn recheck(&self) {
        self.shared.changed.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    #[test]
    fn pausing_keeps_the_remaining_time() {
        let start = Instant::now();
        let mut timer = FocusTimer::default();
        timer.apply(TimerAction::Start { minutes: 25 }, start);
        timer.apply(TimerAction::Pause, start + MINUTE * 10);
        assert!(!timer.finish_if_due(start + MINUTE * 60));
        timer.apply(TimerAction::Resume, start + MINUTE * 60);
        let view = timer.view(start + MINUTE * 65);
        assert_eq!((view.phase, view.remaining_ms), ("running", 600_000));
        assert_eq!(view.duration_ms, 1_500_000);
    }

    #[test]
    fn finishes_once_and_waits_to_be_acknowledged() {
        let start = Instant::now();
        let mut timer = FocusTimer::default();
        timer.apply(TimerAction::Start { minutes: 1 }, start);
        assert!(!timer.finish_if_due(start + MINUTE / 2));
        assert!(timer.finish_if_due(start + MINUTE));
        assert!(!timer.finish_if_due(start + MINUTE * 2));
        timer.apply(TimerAction::Resume, start + MINUTE * 2);
        assert_eq!(timer.view(start).phase, "finished");
        timer.apply(TimerAction::Reset, start + MINUTE * 2);
        assert_eq!(timer.view(start).phase, "idle");
    }

    #[test]
    fn duration_is_limited() {
        let mut timer = FocusTimer::default();
        timer.apply(TimerAction::Start { minutes: 0 }, Instant::now());
        assert_eq!(timer.duration, MINUTE);
        timer.apply(TimerAction::Start { minutes: u32::MAX }, Instant::now());
        assert_eq!(timer.duration, MINUTE * MAX_MINUTES);
    }
}
