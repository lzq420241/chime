//! Tracks only the newest candidate job, not unrelated model/ghost activity.
use std::sync::Mutex;

#[derive(Debug, Default)]
pub(super) struct CandidateProgress {
    current: Mutex<Option<(u64, u64)>>,
    ready_callback: Mutex<Option<extern "C" fn(u64, u64)>>,
}

impl CandidateProgress {
    pub(super) fn begin(&self, session: u64, generation: u64) {
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((session, generation));
    }

    pub(super) fn pending(&self, session: u64, generation: u64) -> bool {
        *self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            == Some((session, generation))
    }

    pub(super) fn finish(&self, session: u64, generation: u64) {
        let mut current = self
            .current
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *current == Some((session, generation)) {
            *current = None;
            drop(current);
            self.notify_ready(session, generation);
        }
    }

    pub(super) fn set_ready_callback(&self, callback: Option<extern "C" fn(u64, u64)>) {
        *self
            .ready_callback
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = callback;
    }

    pub(super) fn notify_ready(&self, session: u64, generation: u64) {
        let callback = *self
            .ready_callback
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(callback) = callback {
            callback(session, generation);
        }
    }

    pub(super) fn guard(&self, key: Option<(u64, u64)>) -> Completion<'_> {
        Completion {
            progress: self,
            key,
        }
    }
}

#[derive(Debug)]
pub(super) struct Completion<'a> {
    progress: &'a CandidateProgress,
    key: Option<(u64, u64)>,
}

impl Drop for Completion<'_> {
    fn drop(&mut self) {
        if let Some((session, generation)) = self.key {
            self.progress.finish(session, generation);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intel_cpu_progress_tracks_queued_work_and_current_session_only() {
        let progress = CandidateProgress::default();
        assert!(!progress.pending(1, 7));
        progress.begin(1, 7);
        assert!(progress.pending(1, 7));
        assert!(!progress.pending(2, 7));
        assert!(!progress.pending(1, 8));
        progress.finish(1, 7);
        assert!(!progress.pending(1, 7));
    }

    #[test]
    fn intel_cpu_progress_old_completion_cannot_hide_new_request() {
        let progress = CandidateProgress::default();
        progress.begin(1, 7);
        let previous = progress.guard(Some((1, 7)));
        progress.begin(1, 8);
        drop(previous);
        assert!(progress.pending(1, 8));
        let previous = progress.guard(Some((1, 8)));
        progress.begin(2, 1);
        drop(previous);
        assert!(progress.pending(2, 1));
    }

    #[test]
    fn intel_cpu_progress_clears_on_completion_or_recovered_panic() {
        let progress = CandidateProgress::default();
        progress.begin(1, 7);
        let _ = std::panic::catch_unwind(|| {
            let _completion = progress.guard(Some((1, 7)));
            panic!("simulated worker failure");
        });
        assert!(!progress.pending(1, 7));
        progress.begin(1, 8);
        drop(progress.guard(None));
        assert!(progress.pending(1, 8));
        drop(progress.guard(Some((1, 8))));
        assert!(!progress.pending(1, 8));
    }
}

#[cfg(test)]
mod ready_tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[test]
    fn intel_cpu_ready_callback_receives_only_current_completion() {
        static SEEN: AtomicU64 = AtomicU64::new(0);
        extern "C" fn ready(session: u64, generation: u64) {
            SEEN.store(session * 100 + generation, Ordering::Relaxed);
        }

        let progress = CandidateProgress::default();
        progress.set_ready_callback(Some(ready));
        progress.begin(2, 3);
        progress.begin(2, 4);
        progress.finish(2, 3);
        assert_eq!(SEEN.load(Ordering::Relaxed), 0);
        progress.finish(2, 4);
        assert_eq!(SEEN.load(Ordering::Relaxed), 204);
        progress.set_ready_callback(None);
        progress.begin(2, 5);
        progress.finish(2, 5);
        assert_eq!(SEEN.load(Ordering::Relaxed), 204);
    }
}
