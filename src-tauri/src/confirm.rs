//! Confirmation for destructive actions, drawn in Lumen's own style in a separate webview ("confirm")
//! laid over the window that asked.
//!
//! The chat page cannot answer it. `confirm_request` and `confirm_answer` accept calls only from the
//! confirm webview, which only Rust creates (the page's capabilities cannot create windows) and which
//! loads no chat or model content. The asking window is disabled until the confirmation closes.
//! See docs/security.md.

use crate::commands::{new_id, AppState};
use lumen_core::api::{ConfirmRequest, Tone};
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use tokio::sync::oneshot;

pub const LABEL: &str = "confirm";

type Res<T> = Result<T, String>;
type Outcome = oneshot::Sender<Res<()>>;

enum Stage {
    /// Waiting for the person. Sends the outcome channel on "yes"; dropping it means "no".
    Asking(oneshot::Sender<Outcome>),
    Working,
    Failed,
}

struct Pending {
    request: ConfirmRequest,
    owner: String,
    stage: Stage,
}

/// At most one confirmation is open at a time, app-wide.
#[derive(Default)]
pub struct Confirms(Mutex<Option<Pending>>);

pub struct Ask<'a> {
    pub title: &'a str,
    pub message: &'a str,
    pub ok: &'a str,
    pub tone: Tone,
    pub wide: bool,
}

/// The person chose the destructive action. Hand the operation's result to `finish`, which closes the
/// confirmation on success or shows the error in it.
pub struct Confirmed {
    app: Option<AppHandle>,
    outcome: Option<Outcome>,
}

impl Confirmed {
    pub fn finish<T>(mut self, r: Res<T>) -> Res<T> {
        if let (Some(app), Some(tx)) = (self.app.take(), self.outcome.take()) {
            match &r {
                Ok(_) => {
                    close(&app);
                    let _ = tx.send(Ok(()));
                }
                Err(e) => {
                    failed(&app);
                    let _ = tx.send(Err(e.clone()));
                }
            }
        }
        r
    }
}

impl Drop for Confirmed {
    fn drop(&mut self) {
        if let (Some(app), Some(tx)) = (self.app.take(), self.outcome.take()) {
            failed(&app);
            let _ = tx.send(Err("Lumen could not finish this.".into()));
        }
    }
}

/// Asks in the confirmation window over `owner`. None when the person cancels, presses Escape, closes
/// it, or another confirmation is already open.
pub async fn ask(app: &AppHandle, owner: &WebviewWindow, a: Ask<'_>) -> Option<Confirmed> {
    // Debug builds only: lets the end-to-end test run without a person at the dialog.
    if cfg!(debug_assertions) && std::env::var("LUMEN_E2E_CONFIRM").is_ok_and(|v| v == "yes") {
        return Some(Confirmed {
            app: None,
            outcome: None,
        });
    }
    let appearance = app
        .state::<AppState>()
        .store
        .lock()
        .unwrap()
        .settings
        .appearance
        .clone();
    let (tx, rx) = oneshot::channel();
    {
        let confirms = app.state::<Confirms>();
        let mut pending = confirms.0.lock().unwrap();
        if pending.is_some() {
            return None;
        }
        *pending = Some(Pending {
            request: ConfirmRequest {
                id: new_id("c"),
                title: a.title.into(),
                message: a.message.into(),
                ok: a.ok.into(),
                tone: a.tone,
                wide: a.wide,
                appearance,
            },
            owner: owner.label().into(),
            stage: Stage::Asking(tx),
        });
    }
    if open(app, owner, a.title).is_err() {
        close(app);
        return None;
    }
    let outcome = rx.await.ok()?;
    Some(Confirmed {
        app: Some(app.clone()),
        outcome: Some(outcome),
    })
}

/// A transparent, borderless window covering the owner; the page draws the backdrop and the dialog.
fn open(app: &AppHandle, owner: &WebviewWindow, title: &str) -> tauri::Result<()> {
    let mut b = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("confirm.html".into()))
        .title(title)
        .parent(owner)?
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .visible(false);
    // WebView2 windows share one browser process, which needs the same arguments everywhere.
    if let Some(args) = app
        .config()
        .app
        .windows
        .first()
        .and_then(|w| w.additional_browser_args.clone())
    {
        b = b.additional_browser_args(&args);
    }
    let w = b.build()?;
    w.set_position(owner.inner_position()?)?;
    w.set_size(owner.inner_size()?)?;
    owner.set_enabled(false)?;
    w.show()?;
    w.set_focus()?;
    Ok(())
}

fn failed(app: &AppHandle) {
    if let Some(p) = app.state::<Confirms>().0.lock().unwrap().as_mut() {
        p.stage = Stage::Failed;
    }
}

/// Closes the confirmation and gives control back to the window that asked.
fn close(app: &AppHandle) {
    let owner = app
        .state::<Confirms>()
        .0
        .lock()
        .unwrap()
        .take()
        .map(|p| p.owner);
    if let Some(w) = owner.and_then(|l| app.get_webview_window(&l)) {
        let _ = w.set_enabled(true);
        let _ = w.set_focus();
    }
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

/// The confirmation window was closed some other way (Alt+F4): that is a "no".
pub fn closed(app: &AppHandle) {
    close(app);
}

/// While the action runs, the window stays open so it can show the result.
pub fn busy(app: &AppHandle) -> bool {
    matches!(
        app.state::<Confirms>()
            .0
            .lock()
            .unwrap()
            .as_ref()
            .map(|p| &p.stage),
        Some(Stage::Working)
    )
}

fn only_confirm_window(label: &str) -> Res<()> {
    if label == LABEL {
        Ok(())
    } else {
        Err("Only Lumen's confirmation window can answer a confirmation.".into())
    }
}

enum Next {
    /// "Yes": wait for the action's result.
    Run(oneshot::Receiver<Res<()>>),
    /// "No", or closing after a failure.
    Close,
}

/// Applies an answer to the open confirmation. Rejects a stale id and a second "yes".
fn answer(pending: &mut Option<Pending>, id: &str, accept: bool) -> Res<Next> {
    let p = pending
        .as_mut()
        .filter(|p| p.request.id == id)
        .ok_or("This confirmation is no longer open.")?;
    Ok(match std::mem::replace(&mut p.stage, Stage::Working) {
        Stage::Asking(tx) if accept => {
            let (otx, orx) = oneshot::channel();
            let _ = tx.send(otx);
            Next::Run(orx)
        }
        // A repeated "yes" while the action runs never runs it twice.
        Stage::Working => return Err("Already working on it.".into()),
        // Dropping an Asking sender tells the asker "no".
        _ => Next::Close,
    })
}

#[tauri::command]
pub fn confirm_request(window: WebviewWindow, confirms: State<Confirms>) -> Res<ConfirmRequest> {
    only_confirm_window(window.label())?;
    let pending = confirms.0.lock().unwrap();
    pending
        .as_ref()
        .map(|p| p.request.clone())
        .ok_or_else(|| "There is nothing to confirm.".into())
}

/// The person's answer. On "yes" it returns once the action is done, or with its error.
#[tauri::command]
pub async fn confirm_answer(
    app: AppHandle,
    window: WebviewWindow,
    confirms: State<'_, Confirms>,
    id: String,
    accept: bool,
) -> Res<()> {
    only_confirm_window(window.label())?;
    let next = answer(&mut confirms.0.lock().unwrap(), &id, accept)?;
    match next {
        Next::Run(rx) => rx
            .await
            .unwrap_or_else(|_| Err("Lumen could not finish this.".into())),
        Next::Close => {
            close(&app);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumen_core::config::Appearance;

    fn open(id: &str) -> (Option<Pending>, oneshot::Receiver<Outcome>) {
        let (tx, rx) = oneshot::channel();
        let request = ConfirmRequest {
            id: id.into(),
            title: "Remove saved keys".into(),
            message: "m".into(),
            ok: "Remove keys".into(),
            tone: Tone::Danger,
            wide: false,
            appearance: Appearance::default(),
        };
        let p = Pending {
            request,
            owner: "main".into(),
            stage: Stage::Asking(tx),
        };
        (Some(p), rx)
    }

    #[test]
    fn only_the_confirm_window_may_answer() {
        assert!(only_confirm_window("confirm").is_ok());
        for page in ["main", "w1", "Confirm", ""] {
            assert!(only_confirm_window(page).is_err(), "{page}");
        }
    }

    #[test]
    fn no_and_stale_answers_never_run_the_action() {
        let (mut p, mut asker) = open("c1");
        assert!(
            answer(&mut p, "c0", true).is_err(),
            "a stale id is rejected"
        );
        assert!(asker.try_recv().is_err(), "nothing was sent yet");
        assert!(matches!(answer(&mut p, "c1", false), Ok(Next::Close)));
        // The asker sees a closed channel, which ask() turns into None (cancelled).
        assert!(matches!(
            asker.try_recv(),
            Err(oneshot::error::TryRecvError::Closed)
        ));
        assert!(answer(&mut None, "c1", true).is_err(), "nothing open");
    }

    #[test]
    fn yes_runs_once_and_reports_the_result() {
        let (mut p, mut asker) = open("c1");
        let Ok(Next::Run(mut result)) = answer(&mut p, "c1", true) else {
            panic!("expected Run")
        };
        let outcome = asker.try_recv().expect("the asker is told to go ahead");
        assert!(
            answer(&mut p, "c1", true).is_err(),
            "a repeated yes is refused"
        );
        assert!(
            answer(&mut p, "c1", false).is_err(),
            "cancel is refused while the action runs"
        );
        outcome.send(Err("disk full".into())).unwrap();
        assert_eq!(result.try_recv().unwrap(), Err("disk full".to_string()));
        p.as_mut().unwrap().stage = Stage::Failed;
        assert!(
            matches!(answer(&mut p, "c1", true), Ok(Next::Close)),
            "after a failure only Close remains"
        );
    }
}
