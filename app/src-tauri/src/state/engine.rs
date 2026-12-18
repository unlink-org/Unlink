//! The streaming engine as the app sees it: a phase, the code to compare, and the last error.

use serde::Serialize;
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use unlink_server::engine::{self, Event, Handle};
use unlink_server::pair_cmd::Mode;

#[derive(Clone, Copy, Serialize, PartialEq, Eq, Debug)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Stopped,
    Starting,
    /// Advertising; the headset has not connected.
    Waiting,
    /// Pairing: a code is shown on both sides and the user decides.
    AwaitingConfirmation,
    /// A trusted or just-paired headset is setting up its streaming connection.
    Connecting,
    Streaming,
    /// The headset went away; the engine is waiting for it again.
    Reconnecting,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineView {
    pub phase: Phase,
    pub pairing: bool,
    pub code: Option<String>,
    pub error: Option<String>,
    pub log: Vec<String>,
}

struct Inner {
    phase: Phase,
    mode: Option<Mode>,
    code: Option<String>,
    error: Option<String>,
    log: VecDeque<String>,
    handle: Option<Arc<Handle>>,
    generation: u64,
    paired_this_run: bool,
}

type Ended = dyn Fn(Mode, bool, Option<String>) + Send + Sync;

pub struct Engine {
    inner: Arc<Mutex<Inner>>,
    on_ended: Mutex<Option<Arc<Ended>>>,
}

fn lock(m: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Lines that contain the pairing code are shown on screen only, never kept.
fn keep_line(line: &str) -> bool {
    !(line.starts_with("Confirm this code") || line.starts_with("Trusted headset: confirming"))
}

impl Default for Engine {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner {
                phase: Phase::Stopped,
                mode: None,
                code: None,
                error: None,
                log: VecDeque::new(),
                handle: None,
                generation: 0,
                paired_this_run: false,
            })),
            on_ended: Mutex::new(None),
        }
    }
}

impl Engine {
    /// Called (on the engine's thread) when a run ends: the mode, whether pairing completed in
    /// it, and the error if it was not a normal stop.
    pub fn set_on_ended(&self, f: impl Fn(Mode, bool, Option<String>) + Send + Sync + 'static) {
        *self.on_ended.lock().unwrap_or_else(|p| p.into_inner()) = Some(Arc::new(f));
    }

    pub fn view(&self) -> EngineView {
        let i = lock(&self.inner);
        EngineView {
            phase: i.phase,
            pairing: i.mode == Some(Mode::Pair) && i.phase != Phase::Stopped,
            code: i.code.clone(),
            error: i.error.clone(),
            log: i.log.iter().cloned().collect(),
        }
    }

    pub fn is_running(&self) -> bool {
        lock(&self.inner).phase != Phase::Stopped
    }

    pub fn start(&self, mode: Mode, args: unlink_server::cli::SessionArgs) -> Result<(), String> {
        let generation = {
            let mut i = lock(&self.inner);
            if i.phase != Phase::Stopped {
                return Err("already running".into());
            }
            i.generation += 1;
            i.phase = Phase::Starting;
            i.mode = Some(mode);
            i.code = None;
            i.error = None;
            i.paired_this_run = false;
            i.generation
        };
        let inner = Arc::clone(&self.inner);
        let on_ended = self
            .on_ended
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone();
        let report = Arc::new(move |event: Event| {
            let mut ended = None;
            {
                let mut i = lock(&inner);
                if i.generation != generation {
                    return;
                }
                match event {
                    Event::Waiting => i.phase = Phase::Waiting,
                    Event::Code { code, auto } => {
                        if auto {
                            i.phase = Phase::Connecting;
                        } else {
                            i.phase = Phase::AwaitingConfirmation;
                            i.code = Some(code);
                        }
                    }
                    Event::Paired { .. } => {
                        i.code = None;
                        i.paired_this_run = true;
                        i.phase = Phase::Connecting;
                    }
                    Event::Streaming => i.phase = Phase::Streaming,
                    Event::Disconnected => i.phase = Phase::Reconnecting,
                    Event::Log(line) => {
                        if keep_line(&line) {
                            i.log.push_back(line);
                            while i.log.len() > 120 {
                                i.log.pop_front();
                            }
                        }
                    }
                    Event::Ended { error } => {
                        i.phase = Phase::Stopped;
                        i.code = None;
                        i.handle = None;
                        i.error = error.clone();
                        ended = Some((i.mode.unwrap_or(Mode::Run), i.paired_this_run, error));
                    }
                }
            }
            if let (Some((mode, paired, error)), Some(f)) = (ended, &on_ended) {
                f(mode, paired, error);
            }
        });
        match engine::start(mode, args, report) {
            Ok(handle) => {
                let mut i = lock(&self.inner);
                if i.generation == generation && i.phase != Phase::Stopped {
                    i.handle = Some(Arc::new(handle));
                } else {
                    handle.cancel();
                }
                Ok(())
            }
            Err(e) => {
                let mut i = lock(&self.inner);
                if i.generation == generation {
                    i.phase = Phase::Stopped;
                    i.error = Some(e.clone());
                }
                Err(e)
            }
        }
    }

    fn handle(&self) -> Option<Arc<Handle>> {
        lock(&self.inner).handle.clone()
    }

    /// The user says the code matches. Only valid while a code is waiting for an answer.
    pub fn confirm(&self, typed: &str) -> Result<(), String> {
        let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>();
        let expected = {
            let i = lock(&self.inner);
            if i.phase != Phase::AwaitingConfirmation {
                return Err("no pairing is waiting for confirmation".into());
            }
            i.code.clone().unwrap_or_default()
        };
        if digits(typed) != digits(&expected) {
            return Err("the code does not match".into());
        }
        self.handle().ok_or("the engine is not running")?.confirm();
        Ok(())
    }

    /// Stops the engine and waits until it has let go of its ports (at most five seconds).
    pub fn stop(&self) {
        if let Some(h) = self.handle() {
            h.cancel();
        }
        let end = Instant::now() + Duration::from_secs(5);
        while self.is_running() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_with_the_code_are_not_kept() {
        assert!(!keep_line(
            "Confirm this code matches the one on the headset: 123"
        ));
        assert!(!keep_line(
            "Trusted headset: confirming on this PC automatically. Code on the headset: 1"
        ));
        assert!(keep_line("Launch: established."));
    }

    #[test]
    fn confirm_needs_a_waiting_code() {
        let e = Engine::default();
        assert!(e.confirm("123").is_err());
        assert_eq!(e.view().phase, Phase::Stopped);
    }

    #[test]
    fn starting_without_a_pairing_fails_and_returns_to_stopped() {
        let e = Engine::default();
        let mut args = unlink_server::cli::SessionArgs::for_app();
        args.refresh_hz = 33; // rejected before anything is opened
        assert!(e.start(Mode::Run, args).is_err());
        let v = e.view();
        assert_eq!(v.phase, Phase::Stopped);
        assert!(v.error.is_some());
    }
}
