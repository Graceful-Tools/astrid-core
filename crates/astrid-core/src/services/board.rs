//! Changing a board's columns (task e5214fba).
//!
//! A board's columns are `Project.customStates`, and the web changes them through four writes —
//! add, rename, reorder, remove — whose rules (`lib/project-custom-states.ts`) are ported into
//! [`crate::board`] and locked by `contracts/fixtures/statuses.json`. This service is where those
//! rules meet the server:
//!
//! 1. The rule runs here first, against the board as the cache has it. A name the web would refuse
//!    is refused before any round trip, with the web's own message.
//! 2. The write goes to the server. Not through the Outbox: a column is shared board configuration
//!    rather than a personal edit, the server derives the role and clears the tasks a removed
//!    column held, and an optimistic column that later failed would have shown a state tasks were
//!    being dragged into. So, like membership, it needs a connection and says so.
//! 3. The cached project takes the rule's result at once — the server computes the same thing,
//!    by contract — and is then re-fetched, so the board redraws without waiting for the next
//!    sync.
//!
//! **The server's half is not there yet.** The web manages statuses at `/api/statuses`, which is
//! not under `/api/v1` and which this client's request guard refuses. The writes here go to the
//! versioned route specified in web task 58994c6c — `/api/v1/projects/{id}/statuses`, the same
//! four verbs, the bodies minus the project id — and until that route is deployed they answer
//! 404, which [`missing_route`] turns into a sentence rather than a code. Nothing here changes
//! when it lands.

use serde_json::json;

use super::{Context, Result, ServiceError};
use crate::api::endpoints;
use crate::board::{self, CustomState, ReorderDirection, StateError, StateWrite};
use crate::model::Project;
use crate::store::Store;

/// A 404 from the statuses route is the server not having it yet, and should read that way
/// rather than as "not found" beside a column somebody can see.
fn missing_route(error: crate::api::ApiError) -> ServiceError {
    match error {
        crate::api::ApiError::Http { status: 404, .. } => {
            ServiceError::Api(crate::api::ApiError::Refused(
                "This server does not manage board columns yet (astrid-web task 58994c6c)."
                    .to_string(),
            ))
        }
        other => ServiceError::Api(other),
    }
}

/// What a status write came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusOutcome {
    /// Written, on the server and in the cache.
    Written(CustomState),
    /// Refused by the rule, before any round trip, with the web's message.
    Refused(StateError),
}

/// A project board's saved rows, as [`BoardService::board_rows`] read them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedBoardRows {
    /// The server's `listIds`: `None` for nothing saved — the project's own lists.
    pub list_ids: Option<Vec<String>>,
    /// The person's saved project view (web ADEV-735, core ADEV-766): the server's `view` object —
    /// `viewMode`, `sortBy`, the `filter*` strings and `defaultListId`, each `null` when unset.
    /// `None` when the server sent none. The server validates the fields; the core passes them on.
    pub view: Option<serde_json::Map<String, serde_json::Value>>,
    /// The server could not be reached, and this is the last answer kept.
    pub from_cache: bool,
}

/// Where a project's last-read rows are kept. Metadata, so sign-out forgets them with the rest.
fn board_rows_key(project_id: &str) -> String {
    format!("project-board-rows.{project_id}")
}

/// Where a project's last-read view is kept, beside its rows (ADEV-766).
fn project_view_key(project_id: &str) -> String {
    format!("project-board-view.{project_id}")
}

/// The `view` of a board-rows answer: an object, or `None` when absent or not one.
fn read_project_view(
    answer: &serde_json::Value,
) -> Option<serde_json::Map<String, serde_json::Value>> {
    answer
        .get("view")
        .and_then(|view| view.as_object())
        .cloned()
}

/// The `listIds` of a board-rows answer: `null` or absent for nothing saved; anything else that is
/// not an array of ids is a response this client cannot read.
fn read_board_rows(answer: &serde_json::Value) -> Result<Option<Vec<String>>> {
    match answer.get("listIds") {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(ids) => serde_json::from_value(ids.clone())
            .map(Some)
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()).into()),
    }
}

/// Cache a projects read. When it is `whole`, a project it no longer includes goes. A read with a row
/// that would not decode is not: that row is not a deletion, so nothing is dropped on a guess.
pub(crate) fn keep_projects(store: &Store, projects: &[Project], whole: bool) -> Result<()> {
    if whole {
        let fetched: std::collections::HashSet<&str> =
            projects.iter().map(|project| project.id.as_str()).collect();
        for cached in store.projects()? {
            if !fetched.contains(cached.id.as_str()) {
                store.delete_project(&cached.id)?;
            }
        }
    }
    store.upsert_projects(projects)?;
    Ok(())
}

pub struct BoardService {
    context: Context,
}

impl BoardService {
    pub fn new(context: Context) -> Self {
        BoardService { context }
    }

    /// The board a list belongs to, as the cache has it.
    fn project_for_list(&self, list_id: &str) -> Result<Project> {
        let list = self
            .context
            .store
            .list(list_id)?
            .ok_or_else(|| ServiceError::NotFound {
                kind: "list",
                id: list_id.to_string(),
            })?;
        let project_id = list.project_id.ok_or_else(|| ServiceError::NotFound {
            kind: "board",
            id: list_id.to_string(),
        })?;
        self.context
            .store
            .projects()?
            .into_iter()
            .find(|project| project.id == project_id)
            .ok_or(ServiceError::NotFound {
                kind: "board",
                id: project_id,
            })
    }

    pub async fn add_status(&self, list_id: &str, name: &str) -> Result<StatusOutcome> {
        let project = self.project_for_list(list_id)?;
        let write = match board::add_custom_state(project.custom_states.as_ref(), name) {
            Ok(write) => write,
            Err(refused) => return Ok(StatusOutcome::Refused(refused)),
        };
        let request = self
            .context
            .client
            .post(endpoints::project_statuses(&project.id))
            .value(json!({ "name": name.trim() }));
        self.context
            .client
            .send(request)
            .await
            .map_err(missing_route)?;
        self.take(project, write).await
    }

    pub async fn rename_status(
        &self,
        list_id: &str,
        role: &str,
        name: &str,
    ) -> Result<StatusOutcome> {
        let project = self.project_for_list(list_id)?;
        let write = match board::rename_state(project.custom_states.as_ref(), role, name) {
            Ok(write) => write,
            Err(refused) => return Ok(StatusOutcome::Refused(refused)),
        };
        let request = self
            .context
            .client
            .patch(endpoints::project_statuses(&project.id))
            .value(json!({ "role": role, "name": name.trim() }));
        self.context
            .client
            .send(request)
            .await
            .map_err(missing_route)?;
        self.take(project, write).await
    }

    pub async fn reorder_status(
        &self,
        list_id: &str,
        role: &str,
        direction: ReorderDirection,
    ) -> Result<StatusOutcome> {
        let project = self.project_for_list(list_id)?;
        let write =
            match board::reorder_custom_state(project.custom_states.as_ref(), role, direction) {
                Ok(write) => write,
                Err(refused) => return Ok(StatusOutcome::Refused(refused)),
            };
        let request = self
            .context
            .client
            .put(endpoints::project_statuses(&project.id))
            .value(json!({ "role": role, "direction": direction }));
        self.context
            .client
            .send(request)
            .await
            .map_err(missing_route)?;
        self.take(project, write).await
    }

    pub async fn remove_status(&self, list_id: &str, role: &str) -> Result<StatusOutcome> {
        let project = self.project_for_list(list_id)?;
        let write = match board::remove_custom_state(project.custom_states.as_ref(), role) {
            Ok(write) => write,
            Err(refused) => return Ok(StatusOutcome::Refused(refused)),
        };
        let request = self
            .context
            .client
            .delete(endpoints::project_statuses(&project.id))
            .value(json!({ "role": role }));
        self.context
            .client
            .send(request)
            .await
            .map_err(missing_route)?;
        // The server clears `statusRole` on the tasks that carried the removed column. The cache
        // learns that on the next sync; until then those tasks draw in Inbox, which is where the
        // board puts a role no column has.
        self.take(project, write).await
    }

    /// The written state into the cache, then the server's own copy of the board.
    async fn take(&self, mut project: Project, write: StateWrite) -> Result<StatusOutcome> {
        project.custom_states = Some(board::states_to_json(&write.states));
        self.context.store.upsert_projects(&[project])?;
        // Best effort: the cache already says what the server will say, so a refresh that could
        // not happen changes nothing.
        let _ = self.refresh_projects().await;
        Ok(StatusOutcome::Written(write.state))
    }

    /// Fetch every board the account has and cache it. The answer is the whole set, so a board
    /// it no longer includes was deleted — on the web, or on another device — and goes.
    pub async fn refresh_projects(&self) -> Result<usize> {
        let projects = self
            .context
            .client
            .send_collection::<Project>(
                self.context.client.get(endpoints::PROJECTS),
                Some(endpoints::envelope::PROJECTS),
            )
            .await?;
        let whole = projects.skipped.is_empty();
        let items = projects.into_items();
        keep_projects(&self.context.store, &items, whole)?;
        Ok(items.len())
    }

    /// Create a board, and the status columns the server seeds for it. Online: a board is a
    /// shared structure the server numbers and seeds, not a local fact.
    pub async fn create_project(
        &self,
        name: &str,
        description: Option<&str>,
        color: Option<&str>,
        image_url: Option<&str>,
    ) -> Result<Project> {
        let request = self.context.client.post(endpoints::PROJECTS).value(json!({
            "name": name, "description": description, "color": color, "imageUrl": image_url,
        }));
        let project = self.read_project(self.context.client.send(request).await?)?;
        self.take_project(&project, None)?;
        Ok(project)
    }

    /// Edit a board's name, description, colour and task-id key (ADEV-69, ADEV-586). Only the
    /// fields given are sent. The cache is written first so the header redraws at once, and
    /// restored if the server refuses — 403 `PROJECT_RENAME_FORBIDDEN` (or the owner-only key
    /// 403), 400 `PROJECT_COLOR_INVALID` or `PROJECT_NAME_REQUIRED`, 409 for a taken key — or
    /// cannot be reached. An empty `description` clears it, here and on the server.
    pub async fn update_project(
        &self,
        project_id: &str,
        name: Option<&str>,
        description: Option<&str>,
        color: Option<&str>,
        key: Option<&str>,
    ) -> Result<Project> {
        let before = self
            .context
            .store
            .projects()?
            .into_iter()
            .find(|project| project.id == project_id);
        let mut body = serde_json::Map::new();
        for (field, value) in [
            ("name", name),
            ("description", description),
            ("color", color),
            ("key", key),
        ] {
            if let Some(value) = value {
                body.insert(field.into(), json!(value));
            }
        }
        let mut edited = before.clone();
        if let Some(project) = edited.as_mut() {
            if let Some(name) = name {
                project.name = name.trim().to_string();
            }
            if let Some(description) = description {
                let description = description.trim();
                project.description = (!description.is_empty()).then(|| description.to_string());
            }
            if let Some(color) = color {
                project.color = Some(color.to_string());
            }
            if let Some(key) = key {
                // The server upper-cases it (`normalizeProjectKey`); the refresh below settles
                // anything this guess gets wrong.
                project.key = Some(key.trim().to_uppercase());
            }
            self.context
                .store
                .upsert_projects(std::slice::from_ref(project))?;
        }
        let request = self
            .context
            .client
            .patch(endpoints::project(project_id))
            .value(serde_json::Value::Object(body));
        if let Err(error) = self.context.client.send(request).await {
            if let Some(before) = before {
                self.context
                    .store
                    .upsert_projects(std::slice::from_ref(&before))?;
            }
            return Err(error.into());
        }
        // Best effort, as after a status write: the cache already says what the server will say.
        let _ = self.refresh_projects().await;
        self.context
            .store
            .projects()?
            .into_iter()
            .find(|project| project.id == project_id)
            .ok_or_else(|| crate::api::ApiError::Decode("project not cached".into()).into())
    }

    /// Turn `list_id` into a board, in one request.
    pub async fn create_board_for_list(&self, list_id: &str) -> Result<Project> {
        let request = self
            .context
            .client
            .post(endpoints::PROJECTS_FROM_LIST)
            .value(json!({ "listId": list_id }));
        let project = self.read_project(self.context.client.send(request).await?)?;
        self.take_project(&project, Some(list_id))?;
        Ok(project)
    }

    /// Delete a board (owner only), and mirror the server's cascade: its lists are detached, kept.
    /// Status lists are the account's, shared by every board, and are not touched.
    ///
    /// A 404 is a delete that already happened — on the web or another device, before this cache
    /// heard (ADEV-58): the board goes here too and the delete succeeds, rather than refusing to
    /// remove something that no longer exists.
    pub async fn delete_project(&self, project_id: &str) -> Result<serde_json::Value> {
        let answer = match self
            .context
            .client
            .send(self.context.client.delete(endpoints::project(project_id)))
            .await
        {
            Ok(answer) => answer,
            Err(crate::api::ApiError::Http { status: 404, .. }) => {
                serde_json::json!({ "success": true, "alreadyDeleted": true })
            }
            Err(error) => return Err(error.into()),
        };
        self.context.store.delete_project(project_id)?;
        for mut list in self.context.store.lists()? {
            if list.project_id.as_deref() == Some(project_id) {
                list.set_project(None);
                self.context.store.upsert_list(&list)?;
            }
        }
        Ok(answer)
    }

    // ─── The multi-list board's rows (AWTD-1676) ────────────────────────────────────────────────
    //
    // Which lists one person's board for one project draws as rows, saved on the server so every
    // device shows the same rows (`GET|PUT /api/v1/projects/{id}/board-rows`). The rules that turn
    // the saved ids into rows are `crate::board_rows`; this is where they meet the server.

    /// Read the saved rows, and keep the answer for an offline open.
    ///
    /// When the server cannot be reached — a transport failure or a 5xx — the last answer kept
    /// comes back instead, with [`SavedBoardRows::from_cache`] set; with none kept, nothing saved,
    /// which draws the project's own lists. A refusal (Project Mode not granted, not a member) is
    /// an error: the cache is for a missing network, not for a server that said no.
    pub async fn board_rows(&self, project_id: &str) -> Result<SavedBoardRows> {
        let request = self
            .context
            .client
            .get(endpoints::project_board_rows(project_id));
        match self.context.client.send(request).await {
            Ok(answer) => {
                let list_ids = read_board_rows(&answer)?;
                let view = read_project_view(&answer);
                self.keep_board_rows(project_id, list_ids.as_deref())?;
                self.keep_project_view(project_id, view.as_ref())?;
                Ok(SavedBoardRows {
                    list_ids,
                    view,
                    from_cache: false,
                })
            }
            Err(error) if error.is_retryable() => Ok(SavedBoardRows {
                list_ids: self.cached_board_rows(project_id)?,
                view: self.cached_project_view(project_id)?,
                from_cache: true,
            }),
            Err(error) => Err(error.into()),
        }
    }

    /// The rows last read or saved for `project_id`, or `None` for nothing kept or nothing saved.
    pub fn cached_board_rows(&self, project_id: &str) -> Result<Option<Vec<String>>> {
        Ok(self
            .context
            .store
            .metadata(&board_rows_key(project_id))?
            .and_then(|kept| serde_json::from_str::<Option<Vec<String>>>(&kept).ok())
            .flatten())
    }

    /// The view last read or saved for `project_id`, or `None` for nothing kept (ADEV-766).
    pub fn cached_project_view(
        &self,
        project_id: &str,
    ) -> Result<Option<serde_json::Map<String, serde_json::Value>>> {
        Ok(self
            .context
            .store
            .metadata(&project_view_key(project_id))?
            .and_then(|kept| {
                serde_json::from_str::<Option<serde_json::Map<String, serde_json::Value>>>(&kept)
                    .ok()
            })
            .flatten())
    }

    /// Save the rows, in order, and/or part of the project view. Straight to the server and not
    /// through the Outbox, as web and the Mac do it: a view preference the server checks against
    /// what this person can see, which refuses the whole write (403) when one list is not. The
    /// kept answer changes only when the server took it. `list_ids` should already be
    /// [`crate::board_rows::normalize`]d; `None` leaves the rows as saved. `view` is a patch: a key
    /// left out stays as saved, `null` clears it (ADEV-766).
    pub async fn save_board_rows(
        &self,
        project_id: &str,
        list_ids: Option<&[String]>,
        view: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<SavedBoardRows> {
        let mut body = view.cloned().unwrap_or_default();
        if let Some(list_ids) = list_ids {
            body.insert("listIds".into(), json!(list_ids));
        }
        let request = self
            .context
            .client
            .put(endpoints::project_board_rows(project_id))
            .value(serde_json::Value::Object(body));
        let answer = self.context.client.send(request).await?;
        let saved = match (read_board_rows(&answer)?, list_ids) {
            (Some(saved), _) => Some(saved),
            (None, Some(sent)) => Some(sent.to_vec()),
            (None, None) => self.cached_board_rows(project_id)?,
        };
        self.keep_board_rows(project_id, saved.as_deref())?;
        let view = match read_project_view(&answer) {
            Some(view) => Some(view),
            None => {
                let mut kept = self.cached_project_view(project_id)?.unwrap_or_default();
                if let Some(patch) = view {
                    kept.extend(patch.clone());
                }
                (!kept.is_empty()).then_some(kept)
            }
        };
        self.keep_project_view(project_id, view.as_ref())?;
        Ok(SavedBoardRows {
            list_ids: saved,
            view,
            from_cache: false,
        })
    }

    fn keep_project_view(
        &self,
        project_id: &str,
        view: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Result<()> {
        let kept = serde_json::to_string(&view)
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()))?;
        Ok(self
            .context
            .store
            .set_metadata(&project_view_key(project_id), &kept)?)
    }

    fn keep_board_rows(&self, project_id: &str, list_ids: Option<&[String]>) -> Result<()> {
        let kept = serde_json::to_string(&list_ids)
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()))?;
        Ok(self
            .context
            .store
            .set_metadata(&board_rows_key(project_id), &kept)?)
    }

    fn read_project(&self, answer: serde_json::Value) -> Result<Project> {
        serde_json::from_value(answer.get("project").cloned().unwrap_or(answer))
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()).into())
    }

    /// Cache a board the server just made, with what came back beside it: the seeded status
    /// columns, and — for a board made from a list — that list, now attached. Without them the
    /// board has no columns until the next pass, which reads as "Create Board didn't work".
    fn take_project(&self, project: &Project, attached_list: Option<&str>) -> Result<()> {
        self.context
            .store
            .upsert_projects(std::slice::from_ref(project))?;
        for list in project.lists.iter().flatten() {
            if Some(list.id.as_str()) == attached_list {
                // The cached list is richer than the echo; it gains the link rather than being
                // replaced by a thinner copy.
                if let Some(mut cached) = self.context.store.list(&list.id)? {
                    cached.set_project(Some(project.id.clone()));
                    if list.list_type.is_some() {
                        cached.list_type = list.list_type.clone();
                    }
                    self.context.store.upsert_list(&cached)?;
                }
            } else if list.list_type.as_deref() == Some("status")
                && self.context.store.list(&list.id)?.is_none()
            {
                self.context.store.upsert_list(list)?;
            }
        }
        if let Some(list_id) = attached_list {
            if let Some(mut cached) = self.context.store.list(list_id)? {
                if cached.project_id.as_deref() != Some(project.id.as_str()) {
                    cached.set_project(Some(project.id.clone()));
                    self.context.store.upsert_list(&cached)?;
                }
            }
        }
        Ok(())
    }
}
