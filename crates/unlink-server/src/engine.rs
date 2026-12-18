//! The server as a library for a front end (the desktop app): the same pairing and streaming
//! code as `unlink pair` and `unlink run`, started on a thread, with structured events instead of
//! console text and cancel/confirm calls instead of Ctrl-C and stdin.
//!
//! Verification: the event plumbing is unit tested with a fake observer; the flows underneath are
//! the ones the CLI uses (see `pair_cmd`).

use std::io::Write;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use crate::cli::SessionArgs;
use crate::listener::NetEvent;
use crate::pair_cmd::{Embedded, Mode};

/// What a front end needs to know. Pairing codes appear only in [`Event::Code`], for display.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Advertising; waiting for the headset to connect.
    Waiting,
    /// The headset is connected and shows a code. `auto` is true for an already trusted headset
    /// (the PC confirms by itself); otherwise the user compares the codes and calls
    /// [`Handle::confirm`] or [`Handle::reject`].
    Code { code: String, auto: bool },
    /// Pairing finished; `id` is the short, non-secret headset id.
    Paired { id: String },
    /// The streaming connection is up.
    Streaming,
    /// The streaming connection ended (a new attempt may follow).
    Disconnected,
    /// One line of progress text.
    Log(String),
    /// The engine stopped. `error` is set when it was not a normal stop.
    Ended { error: Option<String> },
}

/// A running pairing or streaming engine.
#[derive(Debug)]
pub struct Handle {
    control: Sender<NetEvent>,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Handle {
    /// The user says the codes match.
    pub fn confirm(&self) {
        let _ = self.control.send(NetEvent::UserConfirmed);
    }
    /// The user says the codes do not match.
    pub fn reject(&self) {
        let _ = self.control.send(NetEvent::UserRejected);
    }
    /// Stop; [`Event::Ended`] follows.
    pub fn cancel(&self) {
        let _ = self.control.send(NetEvent::Cancel);
    }
    /// Wait for the engine thread to end (after `cancel`).
    pub fn join(&self) {
        let t = self.thread.lock().unwrap_or_else(|p| p.into_inner()).take();
        if let Some(t) = t {
            let _ = t.join();
        }
    }
}

/// Splits written bytes into lines and reports each as [`Event::Log`].
struct Lines {
    pending: Vec<u8>,
    report: Arc<dyn Fn(Event) + Send + Sync>,
}

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.pending.extend_from_slice(buf);
        while let Some(i) = self.pending.iter().position(|&b| b == b'\n') {
            let line: Vec<u8> = self.pending.drain(..=i).collect();
            let text = String::from_utf8_lossy(&line).trim().to_string();
            if !text.is_empty() {
                (self.report)(Event::Log(text));
            }
        }
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Start the engine on its own thread. `mode` `Pair` pairs a new headset and then serves it;
/// `Run` serves the stored pairing. Returns once the engine is listening (or has failed to).
pub fn start(
    mode: Mode,
    opts: SessionArgs,
    report: Arc<dyn Fn(Event) + Send + Sync>,
) -> Result<Handle, String> {
    let (ready_tx, ready_rx) = mpsc::channel::<Sender<NetEvent>>();
    let (failed_tx, failed_rx) = mpsc::channel::<String>();
    let thread_report = Arc::clone(&report);
    let thread = std::thread::spawn(move || {
        let embedded = Embedded {
            ready: ready_tx,
            report: Arc::clone(&thread_report),
        };
        let mut out = Lines {
            pending: Vec::new(),
            report: Arc::clone(&thread_report),
        };
        let mut err = Lines {
            pending: Vec::new(),
            report: Arc::clone(&thread_report),
        };
        let mut errors = ErrorText::default();
        let code = crate::pair_cmd::start_embedded(
            mode,
            &opts,
            &embedded,
            &mut out,
            &mut Tee {
                a: &mut err,
                b: &mut errors,
            },
        );
        let error = (code != 0).then(|| errors.last_error());
        if let Some(e) = &error {
            let _ = failed_tx.send(e.clone());
        }
        thread_report(Event::Ended { error });
    });
    match ready_rx.recv_timeout(Duration::from_secs(10)) {
        Ok(control) => Ok(Handle {
            control,
            thread: Mutex::new(Some(thread)),
        }),
        Err(_) => {
            // The thread ended before it was ready: it says why.
            let _ = thread.join();
            Err(failed_rx
                .try_recv()
                .unwrap_or_else(|_| "the server did not start".into()))
        }
    }
}

#[derive(Default)]
struct ErrorText(String);

impl ErrorText {
    fn last_error(&self) -> String {
        let line = self
            .0
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("the server stopped");
        line.trim_start_matches("error: ").to_string()
    }
}

impl Write for ErrorText {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.push_str(&String::from_utf8_lossy(buf));
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Tee<'a, A: Write, B: Write> {
    a: &'a mut A,
    b: &'a mut B,
}

impl<A: Write, B: Write> Write for Tee<'_, A, B> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = self.a.write(buf);
        self.b.write(buf)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split_and_blank_ones_dropped() {
        let got = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&got);
        let mut l = Lines {
            pending: Vec::new(),
            report: Arc::new(move |e| sink.lock().unwrap().push(e)),
        };
        l.write_all(b"one\n\ntw").unwrap();
        l.write_all(b"o\n").unwrap();
        assert_eq!(
            *got.lock().unwrap(),
            vec![Event::Log("one".into()), Event::Log("two".into())]
        );
    }

    #[test]
    fn the_last_error_line_is_reported_without_its_prefix() {
        let mut e = ErrorText::default();
        e.write_all(b"warning: x\nerror: cannot listen on port\n\n")
            .unwrap();
        assert_eq!(e.last_error(), "cannot listen on port");
    }

    #[test]
    fn a_run_with_no_pairing_fails_to_start_with_a_reason() {
        // Uses an in-memory-free path: an invalid refresh rate fails before anything is opened.
        let opts = crate::cli::SessionArgs::for_app();
        let mut bad = opts;
        bad.refresh_hz = 33;
        let r = start(Mode::Run, bad, Arc::new(|_| {}));
        match r {
            Err(e) => assert!(e.contains("refresh-hz"), "{e}"),
            Ok(_) => panic!("must not start"),
        }
    }
}
