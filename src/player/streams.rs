//! Per-session stream URLs. Prefetch and playback can join the same lookup.
use crate::{config::now, json::Value};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

const CAPACITY: usize = 100;

#[derive(Clone, Default)]
pub(crate) struct Streams(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    // Least recently used first. Keep unfinished work separate from eviction.
    ready: VecDeque<(String, Value)>,
    pending: HashMap<String, Arc<OnceLock<Option<Value>>>>,
}

impl Streams {
    pub(crate) fn get_or_resolve(
        &self,
        key: &str,
        resolve: impl FnOnce() -> Option<Value>,
    ) -> Option<Value> {
        let slot = {
            let mut state = self.0.lock().ok()?;
            if let Some(pos) = state.ready.iter().position(|(k, _)| k == key) {
                let entry = state.ready.remove(pos)?;
                if entry.1["expires_at"].num() > now() + 120 {
                    let value = entry.1.clone();
                    state.ready.push_back(entry);
                    return Some(value);
                }
            }
            Arc::clone(state.pending.entry(key.to_owned()).or_default())
        };

        // No session lock during I/O. Existing waiters also share failures,
        // but a new request after completion can retry immediately.
        let result = slot.get_or_init(resolve).clone();
        let mut state = self.0.lock().ok()?;
        // A delayed waiter must not overwrite a newer lookup or an eviction.
        if state
            .pending
            .get(key)
            .is_some_and(|s| Arc::ptr_eq(s, &slot))
        {
            state.pending.remove(key);
            let cutoff = now() + 120;
            if let Some(value) = result.as_ref().filter(|v| v["expires_at"].num() > cutoff) {
                state.ready.retain(|(_, v)| v["expires_at"].num() > cutoff);
                if state.ready.len() >= CAPACITY {
                    state.ready.pop_front();
                }
                state.ready.push_back((key.to_owned(), value.clone()));
            }
        }
        result
    }

    pub(crate) fn evict(&self, key: &str, failed: &Value) {
        if let Ok(mut state) = self.0.lock() {
            state.ready.retain(|(k, v)| k != key || v != failed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    fn entry(url: &str) -> Value {
        obj!("video_url" => url, "expires_at" => now() + 3600)
    }

    #[test]
    fn simultaneous_requests_share_success_and_failure() {
        for expected in [Some(entry("first")), None] {
            let cache = Streams::default();
            let calls = AtomicUsize::new(0);
            let lookup = || {
                cache.get_or_resolve("video", || {
                    calls.fetch_add(1, Ordering::Relaxed);
                    // Wait for both callers to hold the slot before publishing.
                    let deadline = Instant::now() + Duration::from_secs(5);
                    while Arc::strong_count(&cache.0.lock().unwrap().pending["video"]) < 3 {
                        assert!(Instant::now() < deadline, "second lookup did not join");
                        thread::yield_now();
                    }
                    // An unrelated key can be resolved while this one is busy.
                    cache.get_or_resolve("audio", || Some(entry("other")))?;
                    expected.clone()
                })
            };
            thread::scope(|scope| {
                let first = scope.spawn(lookup);
                assert_eq!(lookup(), expected);
                assert_eq!(first.join().unwrap(), expected);
            });
            assert_eq!(calls.load(Ordering::Relaxed), 1);
            let retry = entry("retry");
            assert_eq!(
                cache.get_or_resolve("video", || Some(retry.clone())),
                expected.or(Some(retry))
            );
        }
    }

    #[test]
    fn live_and_near_expiry_urls_are_returned_once() {
        let cache = Streams::default();
        for expiry in [0, now(), now() + 120] {
            let stream = obj!("expires_at" => expiry);
            assert_eq!(
                cache.get_or_resolve("key", || Some(stream.clone())),
                Some(stream)
            );
            assert_eq!(cache.get_or_resolve("key", || None), None);
        }
    }

    #[test]
    fn evict_only_the_failed_version() {
        let cache = Streams::default();
        let old = entry("expired");
        let new = entry("fresh");
        cache.get_or_resolve("video", || Some(old.clone()));
        cache.evict("video", &old);
        cache.get_or_resolve("video", || Some(new.clone()));
        cache.evict("video", &old);
        assert_eq!(cache.get_or_resolve("video", || None), Some(new));
    }

    #[test]
    fn capacity_evicts_the_least_recently_used_stream() {
        let cache = Streams::default();
        for i in 0..CAPACITY {
            cache.get_or_resolve(&i.to_string(), || Some(entry("cached")));
        }
        assert!(cache.get_or_resolve("0", || None).is_some());
        cache.get_or_resolve("new", || Some(entry("new")));
        assert!(cache.get_or_resolve("0", || None).is_some());
        assert!(cache.get_or_resolve("1", || None).is_none());
        assert_eq!(cache.0.lock().unwrap().ready.len(), CAPACITY);
    }
}
