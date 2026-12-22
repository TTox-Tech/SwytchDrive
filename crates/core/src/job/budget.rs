//! Google's limit on copies in 24 hours.
use super::*;

/// The run stopped before Google's 750 GB a day copy limit. `until` (Unix seconds) is when
/// the oldest copy in the last 24 hours leaves the window, so a resume then can copy again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyLimit {
    pub dest: String,
    pub until: u64,
}

impl std::fmt::Display for DailyLimit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let at = crate::audit::rfc3339(self.until).replace('T', " ");
        let at = at.trim_end_matches('Z').get(..16).unwrap_or_default();
        write!(f, "Paused at Google's 750 GB a day copy limit for {}. Resume after {at} UTC; the checkpoint is saved.", self.dest)
    }
}

impl std::error::Error for DailyLimit {}

/// Google's 750 GB a day copy limit for B, kept by the mover itself: copies that landed in
/// the last 24 hours plus copies in flight. A copy that would cross it waits, instead of
/// being refused by Google mid-move. Copies made outside this job are not counted.
pub(super) struct CopyBudget {
    pub(super) landed: std::collections::VecDeque<(u64, u64)>,
    pub(super) used: u64,
    pub(super) in_flight: u64,
}

impl CopyBudget {
    pub(super) fn new(entries: &[Entry], now: u64) -> CopyBudget {
        let mut landed: Vec<(u64, u64)> = entries.iter()
            .filter_map(|e| e.copied_at.filter(|t| now.saturating_sub(*t) < DAY_SECS).map(|t| (t, e.item.bytes)))
            .collect();
        landed.sort_unstable();
        let used = landed.iter().map(|x| x.1).fold(0, u64::saturating_add);
        CopyBudget { landed: landed.into(), used, in_flight: 0 }
    }

    pub(super) fn need(e: &Entry) -> u64 {
        if e.action == Action::Copy && e.dest_id.is_none() { e.item.bytes } else { 0 }
    }

    pub(super) fn expire(&mut self, now: u64) {
        while let Some(&(t, b)) = self.landed.front() {
            if now.saturating_sub(t) < DAY_SECS {
                break;
            }
            self.landed.pop_front();
            self.used -= b;
        }
    }

    /// Reserve this entry's bytes (the amount reserved), or None: it must wait. With nothing
    /// used, one copy may always start (the plan already skips files over the limit).
    pub(super) fn claim(&mut self, e: &Entry) -> Option<u64> {
        let need = Self::need(e);
        if need == 0 {
            return Some(0);
        }
        self.expire(unix_now());
        let busy = self.used.saturating_add(self.in_flight);
        if busy > 0 && busy.saturating_add(need) > DAILY_COPY_LIMIT {
            return None;
        }
        self.in_flight += need;
        Some(need)
    }

    /// Release the reservation; a copy that landed starts counting now.
    pub(super) fn settle(&mut self, e: &mut Entry, reserved: u64) {
        self.in_flight -= reserved;
        if reserved > 0 && e.dest_id.is_some() {
            let now = unix_now();
            e.copied_at = Some(now);
            self.landed.push_back((now, reserved));
            self.used = self.used.saturating_add(reserved);
        }
    }

    /// When the first open copy that doesn't fit today can start, if one is waiting.
    pub(super) fn blocked_until(&self, entries: &[Entry], open: impl Fn(&Entry) -> bool) -> Option<u64> {
        let smallest = entries.iter().filter(|e| open(e)).map(Self::need).filter(|n| *n > 0).min()?;
        if self.used == 0 || self.used.saturating_add(smallest) <= DAILY_COPY_LIMIT {
            return None;
        }
        // Free enough by letting the oldest copies age out of the 24 hours.
        let mut freed = 0u64;
        for &(t, b) in &self.landed {
            freed += b;
            if self.used - freed + smallest <= DAILY_COPY_LIMIT || self.used == freed {
                return Some(t + DAY_SECS);
            }
        }
        None
    }
}
