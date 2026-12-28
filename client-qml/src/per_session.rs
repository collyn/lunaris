//! Several sessions in one process (the tabs of a window).
//!
//! What a session keeps in a `static` is a [`PerSession`]: one value for
//! each session, and the code that uses it reads as it did with one. Which
//! session is meant is known by the thread: the threads and the runtime a
//! session starts are its own ([`spawn`], [`runtime`]), and what the
//! window calls (the bridge's functions, on the Qt thread) says whose it
//! is first ([`enter`]).
//!
//! Session 0 is the one of a process that shows a single session, and the
//! home's: a thread nobody told is in it.

use std::cell::Cell;
use std::ops::Deref;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

/// The most sessions a process holds, the home (0) included.
pub const MOST: usize = 17;

thread_local! {
    static CURRENT: Cell<usize> = const { Cell::new(0) };
}

/// The session this thread works for.
pub fn current() -> usize {
    CURRENT.with(Cell::get)
}

/// For the C++ side (the video items): the session of the thread that
/// hands a picture over.
#[no_mangle]
pub extern "C" fn lunaris_current_session() -> i32 {
    current() as i32
}

#[no_mangle]
pub extern "C" fn lunaris_enter_session(session: i32) -> i32 {
    let session = usize::try_from(session).ok().filter(|s| *s < MOST).unwrap_or(0);
    CURRENT.with(|c| c.replace(session)) as i32
}

#[no_mangle]
pub extern "C" fn lunaris_session_in_front() -> bool {
    in_front()
}

/// This thread works for `session` until the guard goes.
#[must_use = "the session is entered only while the guard lives"]
pub struct Entered(usize);

pub fn enter(session: usize) -> Entered {
    let session = if session < MOST { session } else { 0 };
    Entered(CURRENT.with(|c| c.replace(session)))
}

impl Drop for Entered {
    fn drop(&mut self) {
        CURRENT.with(|c| c.set(self.0));
    }
}

/// The session whose tab is shown: heard, and given the controllers. A
/// process with one session has it in front always.
static FRONT: AtomicUsize = AtomicUsize::new(0);

pub fn front() -> usize {
    FRONT.load(Ordering::Relaxed)
}

pub fn set_front(session: usize) {
    FRONT.store(if session < MOST { session } else { 0 }, Ordering::Relaxed);
}

/// This thread's session is the one in front.
pub fn in_front() -> bool {
    current() == front()
}

/// This thread is `session`'s for good (a runtime's, as it starts).
pub fn belongs_to(session: usize) {
    CURRENT.with(|c| c.set(session));
}

/// `work`, to be run on another thread for the session of this one.
pub fn carried<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let session = current();
    move || {
        let _session = enter(session);
        work()
    }
}

/// A thread of this session.
pub fn spawn<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> std::thread::JoinHandle<T> {
    std::thread::spawn(carried(work))
}

/// A runtime whose threads (the blocking ones too) are this session's.
pub fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    let session = current();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .on_thread_start(move || belongs_to(session))
        .build()
}

/// A value of its own for each session, made when first used. Reads as the
/// value of the current one.
pub struct PerSession<T> {
    make: fn() -> T,
    values: [OnceLock<T>; MOST],
}

impl<T> PerSession<T> {
    pub const fn new(make: fn() -> T) -> Self {
        Self { make, values: [const { OnceLock::new() }; MOST] }
    }
}

impl<T> Deref for PerSession<T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.values[current()].get_or_init(self.make)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU32;

    static VALUE: PerSession<AtomicU32> = PerSession::new(|| AtomicU32::new(7));

    #[test]
    fn each_session_has_its_own_value_on_every_thread_of_it() {
        let _one = enter(1);
        VALUE.store(1, Ordering::SeqCst);
        {
            let _two = enter(2);
            assert_eq!(VALUE.load(Ordering::SeqCst), 7);
            VALUE.store(2, Ordering::SeqCst);
            assert_eq!(spawn(|| VALUE.load(Ordering::SeqCst)).join().unwrap(), 2);
        }
        assert_eq!((current(), VALUE.load(Ordering::SeqCst)), (1, 1));
        let rt = runtime().unwrap();
        let seen = rt.block_on(async {
            let task = tokio::spawn(async { VALUE.load(Ordering::SeqCst) }).await.unwrap();
            let blocking = tokio::task::spawn_blocking(|| VALUE.load(Ordering::SeqCst)).await.unwrap();
            (task, blocking)
        });
        assert_eq!(seen, (1, 1));
        // A thread nobody told: the home's.
        assert_eq!(std::thread::spawn(current).join().unwrap(), 0);
    }

    #[test]
    fn a_number_out_of_range_is_the_home() {
        let _far = enter(MOST);
        assert_eq!(current(), 0);
    }
}
