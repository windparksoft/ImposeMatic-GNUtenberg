// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 ImposeMatic-Mitwirkende

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, OnceLock};

#[cfg(target_os = "macos")]
mod appkit;
#[cfg(target_os = "macos")]
pub use appkit::{attach, install, preferred_languages};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    Open(Vec<PathBuf>),
    Quit,
}

pub fn next_request() -> Option<Request> {
    QUEUE.pop()
}

type Wake = Box<dyn Fn() + Send + Sync>;

struct Queue {
    pending: Mutex<Vec<Request>>,
    wake: OnceLock<Wake>,
}

static QUEUE: Queue = Queue::new();

impl Queue {
    const fn new() -> Self {
        Queue {
            pending: Mutex::new(Vec::new()),
            wake: OnceLock::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Request>> {
        self.pending.lock().unwrap_or_else(|e| e.into_inner())
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn push(&self, request: Request) {
        let mut pending = self.lock();
        match &request {
            Request::Open(paths) if paths.is_empty() => return,
            Request::Quit if pending.contains(&Request::Quit) => return,
            _ => {}
        }
        pending.push(request);
        drop(pending);
        if let Some(wake) = self.wake.get() {
            wake();
        }
    }

    fn pop(&self) -> Option<Request> {
        let mut pending = self.lock();
        (!pending.is_empty()).then(|| pending.remove(0))
    }

    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    fn set_wake(&self, wake: Wake) {
        let first = self.wake.set(wake).is_ok();
        let waiting = !self.lock().is_empty();
        if first
            && waiting
            && let Some(wake) = self.wake.get()
        {
            wake();
        }
    }
}

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const fn four_char_code(code: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*code)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn codes_wie_in_den_headern_von_apple() {
        assert_eq!(four_char_code(b"aevt"), 0x6165_7674);
        assert_eq!(four_char_code(b"odoc"), 0x6F64_6F63);
        assert_eq!(four_char_code(b"quit"), 0x7175_6974);
        assert_eq!(four_char_code(b"----"), 0x2D2D_2D2D);
    }

    #[test]
    fn anfragen_warten_in_ihrer_reihenfolge() {
        let queue = Queue::new();
        assert_eq!(queue.pop(), None);
        queue.push(Request::Open(vec!["a.impo".into()]));
        queue.push(Request::Open(Vec::new()));
        queue.push(Request::Quit);
        queue.push(Request::Quit);
        queue.push(Request::Open(vec!["b.pdf".into(), "c.pdf".into()]));
        assert_eq!(queue.pop(), Some(Request::Open(vec!["a.impo".into()])));
        assert_eq!(queue.pop(), Some(Request::Quit));
        assert_eq!(
            queue.pop(),
            Some(Request::Open(vec!["b.pdf".into(), "c.pdf".into()]))
        );
        assert_eq!(queue.pop(), None);
        queue.push(Request::Quit);
        assert_eq!(queue.pop(), Some(Request::Quit));
    }

    #[test]
    fn weckt_die_oberflaeche() {
        let queue = Queue::new();
        let woken = Arc::new(AtomicUsize::new(0));
        queue.push(Request::Open(vec!["start.impo".into()]));
        let counter = woken.clone();
        queue.set_wake(Box::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        }));
        assert_eq!(woken.load(Ordering::SeqCst), 1);
        queue.push(Request::Quit);
        assert_eq!(woken.load(Ordering::SeqCst), 2);
        queue.push(Request::Open(Vec::new()));
        queue.push(Request::Quit);
        assert_eq!(woken.load(Ordering::SeqCst), 2);
        queue.set_wake(Box::new(|| panic!("zweite Weckfunktion")));
        queue.push(Request::Open(vec!["x.pdf".into()]));
        assert_eq!(woken.load(Ordering::SeqCst), 3);
    }
}
