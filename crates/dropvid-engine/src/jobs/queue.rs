//! Download queue: at most N jobs run at once, the rest wait in order (PRD DL-6).

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;

/// Concurrent downloads: fixed at 5 in the app (PRD DL-6); the range exists so
/// tests and the CLI can run with fewer.
pub const MIN_CONCURRENT: usize = 1;
pub const MAX_CONCURRENT: usize = 5;
pub const DEFAULT_CONCURRENT: usize = 5;

/// First-in, first-out limiter whose limit can change while jobs wait.
#[derive(Debug)]
pub struct Queue {
    state: Mutex<State>,
    changed: Notify,
}

#[derive(Debug)]
struct State {
    limit: usize,
    running: usize,
    next_ticket: u64,
    waiting: VecDeque<u64>,
}

impl Default for Queue {
    fn default() -> Self {
        Self::new(DEFAULT_CONCURRENT)
    }
}

impl Queue {
    pub fn new(limit: usize) -> Self {
        Self {
            state: Mutex::new(State {
                limit: clamp(limit),
                running: 0,
                next_ticket: 0,
                waiting: VecDeque::new(),
            }),
            changed: Notify::new(),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the limit (clamped to 1–5). Raising it starts waiting jobs at once;
    /// lowering it lets running jobs finish.
    pub fn set_limit(&self, limit: usize) {
        self.state().limit = clamp(limit);
        self.changed.notify_waiters();
    }

    pub fn limit(&self) -> usize {
        self.state().limit
    }

    /// Jobs currently holding a slot.
    pub fn running(&self) -> usize {
        self.state().running
    }

    /// Jobs waiting for a slot.
    pub fn waiting(&self) -> usize {
        self.state().waiting.len()
    }

    /// A slot if one is free and nobody is waiting ahead; otherwise a place in line.
    pub fn join(self: &Arc<Self>) -> Entry {
        let mut s = self.state();
        if s.waiting.is_empty() && s.running < s.limit {
            s.running += 1;
            return Entry::Ready(Slot {
                queue: Arc::clone(self),
            });
        }
        let ticket = s.next_ticket;
        s.next_ticket += 1;
        s.waiting.push_back(ticket);
        Entry::Waiting(Waiter {
            queue: Arc::clone(self),
            ticket,
            done: false,
        })
    }
}

fn clamp(limit: usize) -> usize {
    limit.clamp(MIN_CONCURRENT, MAX_CONCURRENT)
}

pub enum Entry {
    Ready(Slot),
    Waiting(Waiter),
}

/// A place in line. Dropping it (e.g. the job was cancelled) leaves the line.
#[derive(Debug)]
pub struct Waiter {
    queue: Arc<Queue>,
    ticket: u64,
    done: bool,
}

impl Waiter {
    /// Waits until this job is first in line and a slot is free.
    pub async fn ready(mut self) -> Slot {
        loop {
            // Register before checking so a release between check and wait isn't missed.
            let notified = self.queue.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut s = self.queue.state();
                if s.waiting.front() == Some(&self.ticket) && s.running < s.limit {
                    s.waiting.pop_front();
                    s.running += 1;
                    self.done = true;
                    drop(s);
                    // The next in line may also fit (limit raised, several free slots).
                    self.queue.changed.notify_waiters();
                    return Slot {
                        queue: Arc::clone(&self.queue),
                    };
                }
            }
            notified.await;
        }
    }
}

impl Drop for Waiter {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        let mut s = self.queue.state();
        s.waiting.retain(|t| *t != self.ticket);
        drop(s);
        self.queue.changed.notify_waiters();
    }
}

/// A running job's slot; dropping it lets the next job start.
#[derive(Debug)]
pub struct Slot {
    queue: Arc<Queue>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        let mut s = self.queue.state();
        s.running = s.running.saturating_sub(1);
        drop(s);
        self.queue.changed.notify_waiters();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    use tokio::time::timeout;

    const SHORT: Duration = Duration::from_millis(50);

    fn slot(e: Entry) -> Slot {
        match e {
            Entry::Ready(s) => s,
            Entry::Waiting(_) => panic!("expected a free slot"),
        }
    }

    fn waiter(e: Entry) -> Waiter {
        match e {
            Entry::Waiting(w) => w,
            Entry::Ready(_) => panic!("expected to wait"),
        }
    }

    #[tokio::test]
    async fn runs_up_to_the_limit_then_queues_in_order() {
        let q = Arc::new(Queue::new(2));
        let a = slot(q.join());
        let _b = slot(q.join());
        let c = waiter(q.join());
        let d = waiter(q.join());
        assert_eq!((q.running(), q.waiting()), (2, 2));

        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        for (name, w) in [("d", d), ("c", c)] {
            let tx = tx.clone();
            tokio::spawn(async move {
                let s = w.ready().await;
                tx.send(name).unwrap();
                // Hold the slot until the test ends.
                tokio::time::sleep(Duration::from_secs(5)).await;
                drop(s);
            });
        }
        assert!(timeout(SHORT, rx.recv()).await.is_err(), "nothing free yet");
        drop(a);
        assert_eq!(rx.recv().await, Some("c"), "first in line goes first");
        assert!(timeout(SHORT, rx.recv()).await.is_err(), "d still waits");
    }

    #[tokio::test]
    async fn new_jobs_dont_jump_the_line() {
        let q = Arc::new(Queue::new(1));
        let a = slot(q.join());
        let b = waiter(q.join());
        drop(a);
        // A slot is free, but b is waiting: a newcomer must queue behind it.
        let c = waiter(q.join());
        let b = timeout(SHORT, b.ready()).await.expect("b starts");
        assert!(timeout(SHORT, c.ready()).await.is_err());
        drop(b);
    }

    #[tokio::test]
    async fn cancelled_waiter_leaves_the_line() {
        let q = Arc::new(Queue::new(1));
        let a = slot(q.join());
        let b = waiter(q.join());
        let c = waiter(q.join());
        drop(b);
        assert_eq!(q.waiting(), 1);
        drop(a);
        timeout(SHORT, c.ready()).await.expect("c moves up");
    }

    #[tokio::test]
    async fn raising_the_limit_starts_waiting_jobs() {
        let q = Arc::new(Queue::new(1));
        let _a = slot(q.join());
        let b = waiter(q.join());
        let c = waiter(q.join());
        let started = tokio::spawn(async move {
            let b = b.ready().await;
            let c = c.ready().await;
            (b, c)
        });
        tokio::time::sleep(SHORT).await;
        q.set_limit(3);
        let _slots = timeout(SHORT * 4, started)
            .await
            .expect("both start")
            .unwrap();
        assert_eq!(q.running(), 3);
    }

    #[tokio::test]
    async fn lowering_the_limit_lets_running_jobs_finish() {
        let q = Arc::new(Queue::new(2));
        let a = slot(q.join());
        let b = slot(q.join());
        q.set_limit(1);
        let c = waiter(q.join());
        drop(a);
        // Still one running (b) and the limit is 1: c waits.
        let c = tokio::spawn(c.ready());
        tokio::time::sleep(SHORT).await;
        assert!(!c.is_finished());
        drop(b);
        timeout(SHORT * 4, c).await.expect("c starts").unwrap();
    }

    #[test]
    fn limit_is_clamped() {
        assert_eq!(Queue::new(0).limit(), 1);
        assert_eq!(Queue::new(9).limit(), 5);
        let q = Queue::default();
        assert_eq!(q.limit(), 5);
        q.set_limit(3);
        assert_eq!(q.limit(), 3);
    }
}
