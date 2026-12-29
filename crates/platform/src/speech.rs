//! Headless WinRT speech dictation — zero Windows OS popup, streams live text directly into Smooth.
use crate::util::thread;
use crate::Post;
use std::sync::mpsc::{channel, Sender};
use windows::Foundation::TypedEventHandler;
use windows::Media::SpeechRecognition::*;
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};

#[derive(Clone, Debug)]
pub enum Event {
    Started,
    /// Live hypothesis while the user is still speaking.
    Partial(String),
    /// Committed phrase.
    Final(String),
    Stopped,
    Error(String),
}

/// Handle to a running continuous dictation session; calling `stop` or dropping it releases the mic.
pub struct Dictation {
    tx: Sender<()>,
}

impl Dictation {
    pub fn start(post: Post<Event>) -> Self {
        let (tx, rx) = channel::<()>();
        let done_tx = tx.clone();
        thread("speech", move || {
            let com = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
            if let Err(msg) = run(post.clone(), rx, done_tx) {
                post(Event::Error(msg));
            }
            post(Event::Stopped);
            if com {
                unsafe { CoUninitialize() };
            }
        });
        Self { tx }
    }

    pub fn stop(&self) {
        let _ = self.tx.send(());
    }
}

/// Nobody could stop it any more after that, and the microphone would stay on.
impl Drop for Dictation {
    fn drop(&mut self) {
        self.stop();
    }
}

fn status_error(st: SpeechRecognitionResultStatus) -> Option<String> {
    match st {
        SpeechRecognitionResultStatus::Success | SpeechRecognitionResultStatus::UserCanceled => None,
        SpeechRecognitionResultStatus::MicrophoneUnavailable => Some("There is no microphone, or it is in use".into()),
        SpeechRecognitionResultStatus::NetworkFailure => Some("Dictating needs the internet".into()),
        SpeechRecognitionResultStatus::TimeoutExceeded | SpeechRecognitionResultStatus::PauseLimitExceeded => None,
        _ => Some("Dictating stopped. Look at the speech privacy settings of Windows".into()),
    }
}

fn run(post: Post<Event>, stop_rx: std::sync::mpsc::Receiver<()>, done_tx: Sender<()>) -> Result<(), String> {
    let rec = SpeechRecognizer::new().map_err(|e| format!("Speech recognition is not available: {}", e.message()))?;
    let compiled = rec.CompileConstraintsAsync().and_then(|op| op.join()).map_err(|e| format!("Dictating could not be set up: {}", e.message()))?;
    if compiled.Status().ok() != Some(SpeechRecognitionResultStatus::Success) {
        return Err("Speech recognition is not installed for this language".into());
    }

    let p_hyp = post.clone();
    let hyp_tok = rec
        .HypothesisGenerated(&TypedEventHandler::<SpeechRecognizer, SpeechRecognitionHypothesisGeneratedEventArgs>::new(move |_, args| {
            if let Some(a) = args.as_ref() {
                if let Ok(h) = a.Hypothesis() {
                    if let Ok(t) = h.Text() {
                        let s = t.to_string();
                        if !s.trim().is_empty() {
                            p_hyp(Event::Partial(s));
                        }
                    }
                }
            }
            Ok(())
        }))
        .map_err(|e| e.message())?;

    let session = rec.ContinuousRecognitionSession().map_err(|e| e.message())?;

    let p_res = post.clone();
    let res_tok = session
        .ResultGenerated(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionResultGeneratedEventArgs>::new(move |_, args| {
            if let Some(a) = args.as_ref() {
                if let Ok(r) = a.Result() {
                    if let Ok(t) = r.Text() {
                        let s = t.to_string();
                        if !s.trim().is_empty() {
                            p_res(Event::Final(s));
                        }
                    }
                }
            }
            Ok(())
        }))
        .map_err(|e| e.message())?;

    let p_done = post.clone();
    let comp_tok = session
        .Completed(&TypedEventHandler::<SpeechContinuousRecognitionSession, SpeechContinuousRecognitionCompletedEventArgs>::new(move |_, args| {
            if let Some(a) = args.as_ref() {
                if let Ok(st) = a.Status() {
                    if let Some(err) = status_error(st) {
                        p_done(Event::Error(err));
                    }
                }
            }
            let _ = done_tx.send(());
            Ok(())
        }))
        .map_err(|e| e.message())?;

    session.StartAsync().and_then(|op| op.join()).map_err(|e| {
        let code = e.code().0 as u32;
        if code == 0x8004_5509 {
            "Turn on online speech recognition in the privacy settings of Windows first".into()
        } else {
            format!("The microphone could not be started: {}", e.message())
        }
    })?;

    post(Event::Started);

    // Wait until the user clicks Stop, sends the message, closes the drawer, or Windows ends the session.
    let _ = stop_rx.recv();

    let _ = session.StopAsync().and_then(|op| op.join());
    let _ = session.RemoveResultGenerated(res_tok);
    let _ = session.RemoveCompleted(comp_tok);
    let _ = rec.RemoveHypothesisGenerated(hyp_tok);
    let _ = rec.Close();
    Ok(())
}
