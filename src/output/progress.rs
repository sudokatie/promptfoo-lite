//! Progress display with running cost

use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use crate::cost::tracker::CostTracker;

/// Progress tracker that displays running cost
pub struct Progress {
    total: usize,
    completed: AtomicUsize,
    cost_tracker: Arc<CostTracker>,
}

impl Progress {
    /// Create a new progress tracker
    pub fn new(total: usize, cost_tracker: Arc<CostTracker>) -> Self {
        Self {
            total,
            completed: AtomicUsize::new(0),
            cost_tracker,
        }
    }

    /// Update progress (called after each request completes)
    pub fn tick(&self) {
        let completed = self.completed.fetch_add(1, Ordering::SeqCst) + 1;
        let summary = self.cost_tracker.summary();

        // Format running cost
        let cost_str = if summary.total_cost_usd < 0.01 {
            format!("${:.4}", summary.total_cost_usd)
        } else {
            format!("${:.2}", summary.total_cost_usd)
        };

        // Print progress with carriage return to overwrite
        eprint!(
            "\rRunning... {}/{} [{}]    ",
            completed, self.total, cost_str
        );
        let _ = io::stderr().flush();
    }

    /// Finish progress display
    pub fn finish(&self) {
        let summary = self.cost_tracker.summary();
        let cost_str = if summary.total_cost_usd < 0.01 {
            format!("${:.4}", summary.total_cost_usd)
        } else {
            format!("${:.2}", summary.total_cost_usd)
        };
        eprintln!(
            "\rCompleted {}/{} [{}]      ",
            self.total, self.total, cost_str
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_progress_new() {
        let tracker = Arc::new(CostTracker::new());
        let progress = Progress::new(10, tracker);
        assert_eq!(progress.total, 10);
        assert_eq!(progress.completed.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn test_progress_tick() {
        let tracker = Arc::new(CostTracker::new());
        let progress = Progress::new(5, tracker);
        progress.tick();
        assert_eq!(progress.completed.load(Ordering::SeqCst), 1);
        progress.tick();
        assert_eq!(progress.completed.load(Ordering::SeqCst), 2);
    }
}
