//! Reading a list when it is opened, for what no other read sends (ADEV-1630).
//!
//! `GET /api/v1/lists` never carries `boardStates`, and the server sends a project only to its
//! members. So somebody on one list, who is not in its project, learns the board's columns only
//! from the single-list read. No shell sends a command that means "this list was opened": it draws
//! the list. So the commands that draw one name it here, and [`opened_lists_loop`] does the
//! reading behind them. The drawing never waits for it, and stays a cache read.

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::time::Instant;

use super::{background, App, Command};
use crate::realtime::Change;

/// How long one read stands before opening the list asks again. A shell draws a list many times
/// while it is open, and the live event brings a change to its columns in between.
pub const OPENED_LIST_FRESH: Duration = Duration::from_secs(300);

/// The lists drawn since the loop last looked.
#[derive(Default)]
pub(crate) struct OpenedLists {
    waiting: Mutex<BTreeSet<String>>,
    bell: tokio::sync::Notify,
}

impl OpenedLists {
    /// A command drew this list. Costs no cache read: whether there is anything to ask for is the
    /// loop's question.
    pub(crate) fn note(&self, list_id: String) {
        if let Ok(mut waiting) = self.waiting.lock() {
            waiting.insert(list_id);
            self.bell.notify_one();
        }
    }

    fn take(&self) -> BTreeSet<String> {
        self.waiting
            .lock()
            .map(|mut waiting| std::mem::take(&mut *waiting))
            .unwrap_or_default()
    }
}

/// The list a command draws, if it draws one.
pub(crate) fn drawn_list(command: &Command) -> Option<&str> {
    match command {
        Command::Board { list_id, .. } => list_id.as_deref(),
        Command::RowsForList { list_id, .. }
        | Command::ListMembers { list_id }
        | Command::RefreshListMembers { list_id } => Some(list_id),
        _ => None,
    }
}

/// When each list was last read, and in whose session: somebody else signing in starts over.
type Asked = HashMap<String, (u64, Instant)>;

/// Read each opened list whose board's columns this account cannot get another way, and tell the
/// shell when they moved.
pub async fn opened_lists_loop(app: Arc<App>, should_continue: impl Fn() -> bool + Send) {
    let mut asked = Asked::new();
    while should_continue() {
        tokio::select! {
            _ = app.opened_lists.bell.notified() => {}
            // Only so that a stopped app is noticed.
            _ = tokio::time::sleep(background::default_sync_interval()) => {}
        }
        if !should_continue() {
            return;
        }
        let epoch = app.store.session().epoch();
        asked.retain(|_, (session, at)| *session == epoch && at.elapsed() < OPENED_LIST_FRESH);
        let due: Vec<String> = app
            .opened_lists
            .take()
            .into_iter()
            .filter(|id| !asked.contains_key(id) && needs_board_states(&app, id))
            .collect();
        if due.is_empty() || !app.auth.is_signed_in().await {
            continue;
        }
        app.as_account(async {
            for id in due {
                match app.context.lists().refresh_board_states(&id).await {
                    Ok(changed) => {
                        asked.insert(id.clone(), (epoch, Instant::now()));
                        if changed {
                            app.realtime().publish(Change::Synced {
                                task_ids: Vec::new(),
                                list_ids: vec![id],
                            });
                        }
                    }
                    // Not an answer, so the next drawing asks again.
                    Err(error) => tracing::debug!(%error, "an opened list could not be read"),
                }
            }
        })
        .await;
    }
}

/// Whether this list is on a board whose project this account was not sent. With the project held,
/// its own `customStates` answer ([`crate::board::custom_states_of`]).
fn needs_board_states(app: &App, list_id: &str) -> bool {
    if crate::model::is_temp_id(list_id) {
        return false;
    }
    let Ok(Some(list)) = app.store.list(list_id) else {
        return false;
    };
    let Some(project_id) = list.project_id else {
        return false;
    };
    app.store
        .projects()
        .is_ok_and(|projects| projects.iter().all(|project| project.id != project_id))
}
