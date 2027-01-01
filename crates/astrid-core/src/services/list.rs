//! Lists: creating, editing, deleting, and answering what the signed-in user may do with one.
//!
//! Ported from `astrid-ios/Astrid App/Core/Services/ListService.swift` and
//! `ListMemberService.swift`.
//!
//! The permission questions live here rather than in the shell, and they are questions rather than
//! roles: the shell asks "may this person delete this list?" and renders the answer. A
//! `role == "admin"` written in XAML is the bug shape where a control appears for someone who
//! cannot use it — which is what happened on Mac before `ListPermissions.swift` existed. The rules
//! themselves are in [`crate::permissions`], locked against web's own by a fixture.

use serde_json::{json, Value};

use super::{Context, Result, ServiceError};
use crate::api::endpoints;
use crate::model::{ListDefaultView, ListMember, Privacy, Project, TaskList};
use crate::outbox::{self, journal, kind};
use crate::permissions::{self, access_in, access_of, ListRole};
use crate::store::Store;

/// An edit to a list. Doubly optional where clearing is possible, for the reason given on
/// [`super::TaskChanges`].
#[derive(Debug, Clone, Default)]
pub struct ListChanges {
    pub name: Option<String>,
    pub color: Option<Option<String>>,
    pub description: Option<Option<String>>,
    pub privacy: Option<Privacy>,
    /// The list's picture, as the web stores it: a site path such as
    /// `/api/v1/secure-files/{id}` or a placeholder, or an absolute address. `Some(None)` clears
    /// it (task 3a913e52).
    pub image_url: Option<Option<String>>,
    pub is_favorite: Option<bool>,
    pub favorite_order: Option<Option<i64>>,
    pub sort_by: Option<Option<String>>,
    pub manual_sort_order: Option<Vec<String>>,
    pub show_subtasks: Option<bool>,
    pub default_assignee_id: Option<Option<String>>,
    pub default_priority: Option<Option<i64>>,
    pub default_due_time: Option<Option<String>>,
    /// `never`, `daily`, `weekly`, `monthly`, `yearly` or `custom` (task c4102c67).
    pub default_repeating: Option<Option<String>>,
    /// `none`, `today`, `tomorrow` or `next_week`.
    pub default_due_date: Option<Option<String>>,
    /// Which agent picks up this list's tasks; `Some(None)` is the account's default
    /// (task f44b4a0c). Travels as `aiAgentConfig.defaultAgentId`, beside the enabled types the
    /// list already has, because that is the shape the server prefers.
    pub default_agent_id: Option<Option<String>>,
    /// `owner/name` of the repository a coding agent commits to; `Some(None)` is none.
    pub github_repository_id: Option<Option<String>>,
    pub filter_completion: Option<Option<String>>,
    /// The other six saved filters. Every one of them was already applied by
    /// [`crate::filters`] and settable by nothing, so a filter set on web could be read here and
    /// never changed.
    pub filter_priority: Option<Option<String>>,
    pub filter_due_date: Option<Option<String>>,
    pub filter_assignee: Option<Option<String>>,
    pub filter_repeating: Option<Option<String>>,
    pub filter_assigned_by: Option<Option<String>>,
    pub filter_in_lists: Option<Option<String>>,
    /// The board states the list view hides, comma-separated (web ADEV-397, ADEV-993); `Some(None)`
    /// shows them all. The person's own: the server keeps it on their view of the list only.
    pub filter_hidden_statuses: Option<Option<String>>,
    pub recently_completed_window: Option<Option<crate::model::RecentlyCompletedWindow>>,
    /// Whether a task made here is private unless said otherwise; `Some(None)` is the account's.
    pub default_is_private: Option<Option<bool>>,
    /// `copy_only` or `collaborative`, for a public list.
    pub public_list_type: Option<Option<String>>,
    /// A saved filter view ("smart list") rather than somewhere tasks are filed.
    pub is_virtual: Option<bool>,
    pub virtual_list_type: Option<Option<String>>,
    /// The project (board) the list belongs to; `Some(None)` takes it out of one.
    pub project_id: Option<Option<String>>,
    /// The agent settings as a whole, for a shell that writes them wholesale — the server replaces
    /// the stored config, so the caller carries the enabled types through itself.
    pub ai_agent_config: Option<Option<serde_json::Value>>,
}

impl ListChanges {
    pub fn name(name: impl Into<String>) -> Self {
        ListChanges {
            name: Some(name.into()),
            ..Default::default()
        }
    }

    /// Does this edit change the person's own view of the list — its sort or any saved filter?
    fn changes_view(&self) -> bool {
        self.sort_by.is_some()
            || self.filter_completion.is_some()
            || self.filter_priority.is_some()
            || self.filter_due_date.is_some()
            || self.filter_assignee.is_some()
            || self.filter_repeating.is_some()
            || self.filter_assigned_by.is_some()
            || self.filter_in_lists.is_some()
            || self.filter_hidden_statuses.is_some()
    }

    pub fn apply(&self, list: &mut TaskList) {
        // The moment a person changes anything they have a view of their own (ADEV-694). Only
        // where the list said they were following: a list that says nothing stays as it was.
        if self.changes_view() && list.follows_default_view == Some(true) {
            list.follows_default_view = Some(false);
        }
        if let Some(value) = &self.name {
            list.name = value.clone();
        }
        if let Some(value) = &self.color {
            list.color = value.clone();
        }
        if let Some(value) = &self.description {
            list.description = value.clone();
        }
        if let Some(value) = self.privacy {
            list.privacy = Some(value);
        }
        if let Some(value) = &self.image_url {
            list.image_url = value.clone();
        }
        if let Some(value) = self.is_favorite {
            list.is_favorite = Some(value);
        }
        if let Some(value) = self.favorite_order {
            list.favorite_order = value;
        }
        if let Some(value) = &self.sort_by {
            list.sort_by = value.clone();
        }
        if let Some(value) = &self.manual_sort_order {
            list.manual_sort_order = Some(value.clone());
        }
        if let Some(value) = self.show_subtasks {
            list.show_subtasks = Some(value);
        }
        if let Some(value) = &self.default_assignee_id {
            list.default_assignee_id = value.clone();
            if value.is_none() {
                list.default_assignee = None;
            }
        }
        if let Some(value) = self.default_priority {
            list.default_priority = value;
        }
        if let Some(value) = &self.default_due_time {
            list.default_due_time = value.clone();
        }
        if let Some(value) = &self.default_repeating {
            list.default_repeating = value.clone();
        }
        if let Some(value) = &self.default_due_date {
            list.default_due_date = value.clone();
        }
        if let Some(value) = &self.default_agent_id {
            let mut config = list.ai_agent_config.clone().unwrap_or_default();
            config.default_agent_id = value.clone();
            list.ai_agent_config = Some(config);
        }
        if let Some(value) = &self.github_repository_id {
            list.github_repository_id = value.clone();
        }
        if let Some(value) = &self.filter_priority {
            list.filter_priority = value.clone();
        }
        if let Some(value) = &self.filter_due_date {
            list.filter_due_date = value.clone();
        }
        if let Some(value) = &self.filter_assignee {
            list.filter_assignee = value.clone();
        }
        if let Some(value) = &self.filter_repeating {
            list.filter_repeating = value.clone();
        }
        if let Some(value) = &self.filter_assigned_by {
            list.filter_assigned_by = value.clone();
        }
        if let Some(value) = &self.filter_in_lists {
            list.filter_in_lists = value.clone();
        }
        if let Some(value) = &self.filter_hidden_statuses {
            list.filter_hidden_statuses = value.clone();
        }
        if let Some(value) = &self.filter_completion {
            list.filter_completion = value.clone();
        }
        if let Some(value) = &self.recently_completed_window {
            list.recently_completed_window = value.clone();
        }
        if let Some(value) = self.default_is_private {
            list.default_is_private = value;
        }
        if let Some(value) = &self.public_list_type {
            list.public_list_type = value.clone();
        }
        if let Some(value) = self.is_virtual {
            list.is_virtual = Some(value);
        }
        if let Some(value) = &self.virtual_list_type {
            list.virtual_list_type = value.clone();
        }
        if let Some(value) = &self.project_id {
            list.set_project(value.clone());
        }
        if let Some(value) = &self.ai_agent_config {
            list.ai_agent_config = value
                .as_ref()
                .and_then(|config| serde_json::from_value(config.clone()).ok());
        }
    }

    pub fn to_body(&self) -> serde_json::Value {
        let mut body = serde_json::Map::new();
        let mut set = |key: &str, value: serde_json::Value| {
            body.insert(key.to_string(), value);
        };
        if let Some(value) = &self.name {
            set("name", json!(value));
        }
        if let Some(value) = &self.color {
            set("color", json!(value));
        }
        if let Some(value) = &self.description {
            set("description", json!(value));
        }
        if let Some(value) = self.privacy {
            set("privacy", json!(value));
        }
        if let Some(value) = &self.image_url {
            set("imageUrl", json!(value));
        }
        if let Some(value) = self.is_favorite {
            set("isFavorite", json!(value));
        }
        if let Some(value) = self.favorite_order {
            set("favoriteOrder", json!(value));
        }
        if let Some(value) = &self.sort_by {
            set("sortBy", json!(value));
        }
        if let Some(value) = &self.manual_sort_order {
            set("manualSortOrder", json!(value));
        }
        if let Some(value) = self.show_subtasks {
            set("showSubtasks", json!(value));
        }
        if let Some(value) = &self.default_assignee_id {
            set("defaultAssigneeId", json!(value));
        }
        if let Some(value) = self.default_priority {
            set("defaultPriority", json!(value));
        }
        if let Some(value) = &self.default_due_time {
            set("defaultDueTime", json!(value));
        }
        if let Some(value) = &self.default_repeating {
            set("defaultRepeating", json!(value));
        }
        if let Some(value) = &self.default_due_date {
            set("defaultDueDate", json!(value));
        }
        if let Some(value) = &self.github_repository_id {
            set("githubRepositoryId", json!(value));
        }
        if let Some(value) = &self.filter_priority {
            set("filterPriority", json!(value));
        }
        if let Some(value) = &self.filter_due_date {
            set("filterDueDate", json!(value));
        }
        if let Some(value) = &self.filter_assignee {
            set("filterAssignee", json!(value));
        }
        if let Some(value) = &self.filter_repeating {
            set("filterRepeating", json!(value));
        }
        if let Some(value) = &self.filter_assigned_by {
            set("filterAssignedBy", json!(value));
        }
        if let Some(value) = &self.filter_in_lists {
            set("filterInLists", json!(value));
        }
        if let Some(value) = &self.filter_hidden_statuses {
            set("filterHiddenStatuses", json!(value));
        }
        if let Some(value) = &self.filter_completion {
            set("filterCompletion", json!(value));
        }
        if let Some(value) = &self.recently_completed_window {
            set("recentlyCompletedWindow", json!(value));
        }
        if let Some(value) = self.default_is_private {
            set("defaultIsPrivate", json!(value));
        }
        if let Some(value) = &self.public_list_type {
            set("publicListType", json!(value));
        }
        if let Some(value) = self.is_virtual {
            set("isVirtual", json!(value));
        }
        if let Some(value) = &self.virtual_list_type {
            set("virtualListType", json!(value));
        }
        if let Some(value) = &self.project_id {
            set("projectId", json!(value));
        }
        if let Some(value) = &self.ai_agent_config {
            set("aiAgentConfig", json!(value));
        }
        serde_json::Value::Object(body)
    }
}

/// Keep a list's member read on the cached list, with the project people it names. Answers the list's
/// own members.
pub(crate) fn keep_roster(store: &Store, list_id: &str, answer: &Value) -> Result<Vec<ListMember>> {
    let (members, invitations) = super::members::read_roster(
        list_id,
        answer.get(endpoints::envelope::MEMBERS).unwrap_or(answer),
    );
    if let Some(mut list) = store.list(list_id)? {
        list.list_members = Some(members.clone());
        list.invitations = Some(invitations);
        let list = super::members::with_pending_applied(store, list);
        store.upsert_list(&list)?;
        super::project_members::keep_list_people(store, &list, answer)?;
    }
    Ok(members)
}

pub struct ListService {
    context: Context,
}

/// The insight windows the server offers, in the order a picker shows them
/// (`INSIGHT_WINDOW_DAYS` in astrid-web's `lib/list-insights.ts`).
pub const INSIGHT_WINDOW_DAYS: [u32; 3] = [7, 30, 90];

/// The window a picker starts on, and the one the route assumes when asked for none.
pub const DEFAULT_INSIGHT_WINDOW_DAYS: u32 = 30;

/// `days` as the route will accept it: anything it does not offer becomes the default.
///
/// Here rather than in each client so that three pickers cannot disagree about which windows
/// exist — and so that a stale shell asking for 14 shows the 30-day answer instead of an error.
pub fn insight_window_days(days: u32) -> u32 {
    if INSIGHT_WINDOW_DAYS.contains(&days) {
        days
    } else {
        DEFAULT_INSIGHT_WINDOW_DAYS
    }
}

/// One of the public lists anybody may browse and copy (task f6bc59e8), as the v1 projection
/// answers it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicListSummary {
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub image_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<PublicListOwner>,
    #[serde(default)]
    pub task_count: i64,
    #[serde(default)]
    pub member_count: i64,
    /// `collaborative` (anyone may add) or `copy_only` (read and copy): which sidebar section, and
    /// whether "View & Add" or only "Copy" is offered (iOS PublicListSections, AATD-46).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub public_list_type: Option<String>,
}

/// Where the last public catalogue is kept (ADEV-1076).
const PUBLIC_CATALOGUE_KEY: &str = "public_lists.catalogue";

impl PublicListSummary {
    /// This summary as the public list the sidebar's rule reads: `PUBLIC`, owned by its owner,
    /// with no members, so nobody but the owner manages it.
    pub fn to_list(&self) -> TaskList {
        let mut list = TaskList::new(self.id.clone(), self.name.clone());
        list.description = self.description.clone();
        list.color = self.color.clone();
        list.image_url = self.image_url.clone();
        list.task_count = Some(self.task_count);
        list.privacy = Some(Privacy::Public);
        list.public_list_type = self.public_list_type.clone();
        list.owner_id = self.owner.as_ref().map(|owner| owner.id.clone());
        list.owner = self.owner.as_ref().and_then(|owner| {
            serde_json::from_value(json!({
                "id": owner.id, "name": owner.name, "email": owner.email,
            }))
            .ok()
        });
        list
    }
}

/// Who a public list belongs to.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicListOwner {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email: Option<String>,
}

/// Where a list's picture can be drawn from (task 3a913e52): a cached local path for a secure
/// file, or an absolute address.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListImage {
    pub source: String,
    pub is_local: bool,
}

impl ListService {
    pub fn new(context: Context) -> Self {
        ListService { context }
    }

    // ─── Reads ────────────────────────────────────────────────────────────────────────────────

    pub fn list(&self, id: &str) -> Result<Option<TaskList>> {
        Ok(self.context.store.list(id)?)
    }

    /// Every list, as cached.
    pub fn all(&self) -> Result<Vec<TaskList>> {
        Ok(self.context.store.lists()?)
    }

    /// The My Tasks entry: the view the app opens on, above the lists.
    ///
    /// Not in the list collection and never will be — it has no row on the server, its filters
    /// belong to the account rather than to a list, and its scope ("mine or nobody's") is not
    /// something a list filter can express. It is answered here so the id and the name are the
    /// core's, the same way the two virtual board columns are named in `astrid_core::board`.
    pub fn my_tasks(&self) -> TaskList {
        let mut entry = TaskList::new(crate::filters::my_tasks::VIRTUAL_ID, "My Tasks");
        entry.is_virtual = Some(true);
        entry.virtual_list_type = Some("my-tasks".into());
        entry
    }

    /// The lists a task can be filed in: every list but a virtual one.
    ///
    /// A virtual list ("Today", "Not in a List") is somewhere to look, not somewhere a task can
    /// live. Board columns and labels are offered, as iOS's list picker offers them
    /// (`docs/CONTRACTS.md` D28); the rule is `rows::list_picks::is_destination`.
    pub fn destinations(&self) -> Result<Vec<TaskList>> {
        Ok(self
            .context
            .store
            .lists()?
            .into_iter()
            .filter(crate::rows::list_picks::is_destination)
            .collect())
    }

    /// Favourites, in the order the user arranged them. Ties fall back to the name, so a set of
    /// favourites saved before ordering existed still has a stable order rather than SQLite's.
    pub fn favorites(&self) -> Result<Vec<TaskList>> {
        let mut favorites: Vec<TaskList> = self
            .context
            .store
            .lists()?
            .into_iter()
            .filter(|list| list.is_favorite.unwrap_or(false) && list.is_domain_list())
            .collect();
        favorites.sort_by(|a, b| {
            a.favorite_order
                .unwrap_or(i64::MAX)
                .cmp(&b.favorite_order.unwrap_or(i64::MAX))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(favorites)
    }

    // ─── What the signed-in user may do ───────────────────────────────────────────────────────

    /// The user's role, or `None` for no access.
    pub fn role(&self, user_id: &str, list: &TaskList) -> Option<ListRole> {
        permissions::role_in_list(user_id, &access_of(list))
    }

    pub fn can_view(&self, user_id: &str, list: &TaskList) -> bool {
        permissions::can_view_list(user_id, &access_of(list))
    }

    /// Whether the user may add or edit tasks in this list, by a seat on it or by its project,
    /// found in `projects` (ADEV-1514).
    pub fn can_edit_tasks(&self, user_id: &str, list: &TaskList, projects: &[Project]) -> bool {
        permissions::can_edit_tasks(user_id, &access_in(list, projects))
    }

    /// Whether the user may edit one particular task in it — which also depends on who wrote it,
    /// and on the list's project, found in `projects` (ADEV-1507).
    pub fn can_edit_task(
        &self,
        user_id: &str,
        task_creator_id: Option<&str>,
        list: &TaskList,
        projects: &[Project],
    ) -> bool {
        permissions::can_edit_task(user_id, task_creator_id, &access_in(list, projects))
    }

    /// Whether the user may change the list's own settings: asked with the list's project, found in
    /// `projects`, whose owner and admins are admins of every list in it (ADEV-1625).
    pub fn can_manage(&self, user_id: &str, list: &TaskList, projects: &[Project]) -> bool {
        permissions::can_manage_list(user_id, &access_in(list, projects))
    }

    /// Whether the user may change who is on the list: asked with its project, as
    /// [`Self::can_manage`] is (ADEV-1579).
    pub fn can_manage_members(&self, user_id: &str, list: &TaskList, projects: &[Project]) -> bool {
        permissions::can_manage_members(user_id, &access_in(list, projects))
    }

    pub fn can_delete(&self, user_id: &str, list: &TaskList) -> bool {
        permissions::can_delete_list(user_id, &access_of(list))
    }

    /// Whether the user may make their view this list's default for everyone (ADEV-694): one of the
    /// list's settings, so asked with its project, as [`Self::can_manage`] is (ADEV-1625).
    pub fn can_set_default_view(
        &self,
        user_id: &str,
        list: &TaskList,
        projects: &[Project],
    ) -> bool {
        permissions::can_set_list_default_view(user_id, &access_in(list, projects))
    }

    // ─── Writes ───────────────────────────────────────────────────────────────────────────────

    pub fn create(&self, name: &str, color: Option<String>) -> Result<TaskList> {
        self.create_with(name, color, None)
    }

    /// Create a list, saying what privacy it has.
    ///
    /// `None` leaves that to the server, as [`Self::create`] always has. A list made from a
    /// task's own editor names one — the privacy its sibling lists have (task d3f3b111) — so a
    /// task in a shared list does not quietly gain a private one nobody else can see.
    pub fn create_with(
        &self,
        name: &str,
        color: Option<String>,
        privacy: Option<crate::model::Privacy>,
    ) -> Result<TaskList> {
        self.create_in(name, color, privacy, None)
    }

    /// Create a list, born in `project_id` when one is named (astrid-ios AITD-680): the project
    /// rides on the create's own body, so the list is never seen outside it. Whether the person
    /// may is the caller's question (`list_project_moves::can_create_in`).
    pub fn create_in(
        &self,
        name: &str,
        color: Option<String>,
        privacy: Option<crate::model::Privacy>,
        project_id: Option<String>,
    ) -> Result<TaskList> {
        let now = self.context.clock.now();
        let temp_id = outbox::new_temp_id();

        let mut list = TaskList::new(temp_id.clone(), name);
        list.color = color.clone();
        list.privacy = privacy;
        list.project_id = project_id.clone();
        // Yours from the moment you make it, so its creator can add to it before the server
        // answers (ADEV-881). Only in the cache: the body below names no owner, the server decides.
        list.owner_id = crate::services::account::current_user_id_in(&self.context.store);
        list.created_at = Some(now);
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;

        let mut body = json!({ "name": name, "color": color });
        if let Some(privacy) = privacy {
            body["privacy"] = json!(privacy);
        }
        if let Some(project_id) = project_id {
            body["projectId"] = json!(project_id);
        }
        let entry = outbox::build(kind::CREATE_LIST, json!({ "body": body }), &temp_id, now)
            .for_temp_id(&temp_id);
        journal::enqueue(&self.context.store, &entry)?;

        Ok(list)
    }

    /// Give `user_id` the lists this device made that still have no owner and no answer from the
    /// server (ADEV-903). A list made before [`Self::create_in`] stamped its maker (ADEV-881) was
    /// cached ownerless, and signed out its create never lands, so its maker could not add to it.
    /// Only the cache changes: nothing is sent, and the server still decides when the create lands.
    /// Returns how many lists were adopted.
    pub fn adopt_unanswered(&self, user_id: &str) -> Result<usize> {
        let mut adopted = 0;
        for mut list in self.context.store.lists()? {
            if list.owner_id.is_none() && crate::model::is_temp_id(&list.id) {
                list.owner_id = Some(user_id.to_string());
                self.context.store.upsert_list(&list)?;
                adopted += 1;
            }
        }
        Ok(adopted)
    }

    pub fn update(&self, id: &str, changes: &ListChanges) -> Result<TaskList> {
        let now = self.context.clock.now();
        let mut list = self.require(id)?;
        changes.apply(&mut list);
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;

        let mut body = changes.to_body();
        // The agent travels inside `aiAgentConfig` with the enabled types the list already has,
        // which is why it is assembled here where the list is known rather than in `to_body`.
        if changes.default_agent_id.is_some() {
            let config = list.ai_agent_config.clone().unwrap_or_default();
            body["aiAgentConfig"] = json!({
                "enabledTypes": config.enabled_types,
                "defaultAgentId": config.default_agent_id,
            });
        }
        let entry = outbox::build(
            kind::UPDATE_LIST,
            json!({ "listId": id, "body": body }),
            &outbox::new_temp_id(),
            now,
        );
        let entry = match crate::model::is_temp_id(id) {
            true => entry.for_temp_id(id),
            false => entry,
        };
        journal::enqueue(&self.context.store, &entry)?;
        Ok(list)
    }

    /// Move a list into a project, or out of one with `None` (astrid-ios AITD-680).
    ///
    /// The cache changes at once and the move is journalled as the list's own PUT. The entry also
    /// carries `previousProjectId`, outside the body, so a refusal can put the list back
    /// (`outbox::handlers::update_list`). Whether the person may is the caller's question
    /// (`list_project_moves::can_move`).
    pub fn set_project(&self, id: &str, project_id: Option<String>) -> Result<TaskList> {
        let now = self.context.clock.now();
        let mut list = self.require(id)?;
        let previous = list.project_id.clone();
        list.set_project(project_id.clone());
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;

        let entry = outbox::build(
            kind::UPDATE_LIST,
            json!({
                "listId": id,
                "body": { "projectId": project_id },
                "previousProjectId": previous,
            }),
            &outbox::new_temp_id(),
            now,
        );
        let entry = match crate::model::is_temp_id(id) {
            true => entry.for_temp_id(id),
            false => entry,
        };
        journal::enqueue(&self.context.store, &entry)?;
        Ok(list)
    }

    /// Make my current sort and filters the list's default view (ADEV-694).
    ///
    /// The values are read from the cached list, which holds what this person sees, and travel
    /// in the body as `defaultView` rather than as "copy whatever my row holds when this arrives",
    /// so an entry replayed a week later still writes what was chosen. The server writes them to
    /// the list's own columns and drops this person's row, so they follow the default they just
    /// set. Whether the person may is the caller's question (`can_set_list_default_view`).
    pub fn set_default_view(&self, id: &str) -> Result<TaskList> {
        let now = self.context.clock.now();
        let mut list = self.require(id)?;
        let view = ListDefaultView::of(&list);
        list.list_default_view = Some(view.clone().chosen());
        list.follows_default_view = Some(true);
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;
        self.enqueue_update(id, json!({ "defaultView": view }), now)?;
        Ok(list)
    }

    /// Give up my own view and follow the list's default again (ADEV-694).
    ///
    /// The server deletes this person's row, and the cache shows the default at once (ADEV-1713).
    /// On a list with no default that is no sort and no filters, which is what clearing them has
    /// always meant. A server that did not say what the default is leaves the old view on screen
    /// until the write's answer replaces the list.
    pub fn return_to_default_view(&self, id: &str) -> Result<TaskList> {
        let list = self.require(id)?;
        self.follow_default_view(id, list)
    }

    /// The same, from Clear on the "Filtered" line (ADEV-1706): the filters go from the cache at
    /// once even where the server did not say what the default is, so the tasks come back without
    /// waiting for the write.
    pub fn clear_to_default_view(&self, id: &str) -> Result<TaskList> {
        let mut list = self.require(id)?;
        ListChanges {
            filter_completion: Some(None),
            filter_priority: Some(None),
            filter_due_date: Some(None),
            filter_assignee: Some(None),
            filter_repeating: Some(None),
            filter_assigned_by: Some(None),
            filter_in_lists: Some(None),
            filter_hidden_statuses: Some(None),
            ..Default::default()
        }
        .apply(&mut list);
        self.follow_default_view(id, list)
    }

    fn follow_default_view(&self, id: &str, mut list: TaskList) -> Result<TaskList> {
        let now = self.context.clock.now();
        if let Some(default) = list.list_default_view.clone() {
            default.unwrap_or_default().show_on(&mut list);
        }
        list.follows_default_view = Some(true);
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;
        self.enqueue_update(id, json!({ "resetView": true }), now)?;
        Ok(list)
    }

    fn enqueue_update(&self, id: &str, body: Value, now: jiff::Timestamp) -> Result<()> {
        let entry = outbox::build(
            kind::UPDATE_LIST,
            json!({ "listId": id, "body": body }),
            &outbox::new_temp_id(),
            now,
        );
        let entry = match crate::model::is_temp_id(id) {
            true => entry.for_temp_id(id),
            false => entry,
        };
        journal::enqueue(&self.context.store, &entry)?;
        Ok(())
    }

    // ─── Public lists (task f6bc59e8) ──────────────────────────────────────────────────────
    //
    // Both online-only, like Share: the server keeps the catalogue and does the copying, and a
    // browser drawn from a cache would show lists that were made private a week ago.

    /// The public lists anybody may browse, most copied first — the v1 projection, which is
    /// what this client can speak.
    pub async fn public_lists(&self) -> Result<Vec<PublicListSummary>> {
        let request = self
            .context
            .client
            .get(endpoints::PUBLIC_LISTS)
            .query("sortBy", Some("popular".to_string()))
            .query("limit", Some("50".to_string()));
        let answer = self.context.client.send(request).await?;
        let lists = answer
            .get("lists")
            .cloned()
            .unwrap_or_else(|| serde_json::Value::Array(Vec::new()));
        let lists: Vec<PublicListSummary> = serde_json::from_value(lists).map_err(|error| {
            ServiceError::Api(crate::api::ApiError::Decode(format!(
                "the public lists could not be read: {error}"
            )))
        })?;
        // Kept for the sidebar (ADEV-1076): it reads the last catalogue instead of asking again.
        // Best effort, since a failed write must not fail a browse that worked.
        if let Ok(whole) = serde_json::to_string(&lists) {
            let _ = self
                .context
                .store
                .set_metadata(PUBLIC_CATALOGUE_KEY, &whole);
        }
        Ok(lists)
    }

    /// The last [`Self::public_lists`] answer, or `None` when none has been fetched yet
    /// (ADEV-1076). Never a network call.
    pub fn cached_public_lists(&self) -> Option<Vec<PublicListSummary>> {
        let whole = self.context.store.metadata(PUBLIC_CATALOGUE_KEY).ok()??;
        serde_json::from_str(&whole).ok()
    }

    /// One public list, by its id, for somebody who is not a member of it (task c5f7d870).
    ///
    /// [`Self::public_lists`] is the catalogue and [`Self::copy`] takes a copy; neither opens a
    /// *named* list, which is what `Command::FeedbackListId` left every client unable to act on.
    /// The route is the ordinary one — `GET /api/v1/lists/:id` admits a non-member when the list
    /// is `PUBLIC` (astrid-web `app/api/v1/lists/[id]/route.ts`, the `privacy: 'PUBLIC'` arm of
    /// its `where`) — so there is no public-by-id endpoint to add and none is wanted.
    ///
    /// **Deliberately not cached**, like [`Self::public_list_tasks`]. Report an Issue must not
    /// leave the Bugs & Feedback list in somebody's sidebar, and a cached copy of a list this
    /// account is not in would be swept into My Tasks, search and the next sync's diff. Online
    /// only, for the same reason the catalogue is: a list made private last week should stop
    /// opening.
    ///
    /// The exception is a list the cache **already** holds: it takes the `boardStates` from this
    /// read, and nothing else (ADEV-1335). The list collection never sends them, so for a member
    /// of the list who is not in its project this is the read that names the board's columns.
    pub async fn public_list(&self, id: &str) -> Result<TaskList> {
        let list = self.read_one(id).await?;
        self.keep_board_states(&list)?;
        Ok(list)
    }

    /// Ask the server for a cached list's `boardStates` and keep them, and nothing else from the
    /// answer (ADEV-1630). Answers whether they changed.
    pub async fn refresh_board_states(&self, id: &str) -> Result<bool> {
        let list = self.read_one(id).await?;
        self.keep_board_states(&list)
    }

    /// Put the answer's `boardStates` on the cached copy of the list, if there is one and it is
    /// still on that board. Answers whether they changed.
    fn keep_board_states(&self, list: &TaskList) -> Result<bool> {
        if list.board_states.is_none() {
            return Ok(false);
        }
        // Read and written in one transaction: this runs behind the person's own edits.
        let kept = self.context.store.transaction(|connection| {
            let Some(mut cached) = crate::store::list_in(connection, &list.id)? else {
                return Ok(false);
            };
            if cached.project_id != list.project_id || cached.board_states == list.board_states {
                return Ok(false);
            }
            cached.board_states = list.board_states.clone();
            crate::store::upsert_list_in(connection, &cached)?;
            Ok(true)
        })?;
        Ok(kept)
    }

    /// `GET /api/v1/lists/:id`, decoded and not cached.
    async fn read_one(&self, id: &str) -> Result<TaskList> {
        let request = self.context.client.get(endpoints::list(id));
        let answer = self.context.client.send(request).await?;
        let list = answer.get("list").cloned().unwrap_or(answer);
        serde_json::from_value(list).map_err(|error| {
            ServiceError::Api(crate::api::ApiError::Decode(format!(
                "the list could not be read: {error}"
            )))
        })
    }

    // ─── Insights (web AWTD-1329, AWTD-1333) ──────────────────────────────────────────────────

    /// What the list has been doing over the last `days`, as the server computed it.
    ///
    /// Fetched, never counted here, and never cached. The series, the medians and the
    /// contributors are read from task events and completions across the whole account, and a
    /// client totalling its own rows would answer with whatever it happened to have synced —
    /// two devices looking at one list would then disagree about it. The same reasoning as
    /// [`crate::services::AccountService::stats`].
    ///
    /// `days` is normalised to a window the server offers rather than passed through: the
    /// route answers 400 for anything else, and a picker that could 400 is a picker with a
    /// broken option in it.
    pub async fn insights(&self, list_id: &str, days: u32, time_zone: &str) -> Result<Value> {
        let request = self
            .context
            .client
            .get(endpoints::list_insights(list_id))
            .query("days", Some(insight_window_days(days).to_string()))
            .query("tz", Some(time_zone.to_string()));
        let answer = self.context.client.send(request).await?;
        Ok(answer.get("insights").cloned().unwrap_or(answer))
    }

    /// A public list's tasks, straight from the server and not into the cache: somebody else's
    /// tasks are shown while the list is open, never mixed into My Tasks or search (iOS's
    /// featuredListTasks, AATD-46).
    pub async fn public_list_tasks(&self, id: &str) -> Result<Vec<crate::model::Task>> {
        let request = self
            .context
            .client
            .get(endpoints::TASKS)
            .query("listId", Some(id.to_string()))
            .query("limit", Some("200".to_string()));
        let answer = self.context.client.send(request).await?;
        let tasks = answer.get("tasks").cloned().unwrap_or(answer);
        serde_json::from_value(tasks).map_err(|error| {
            ServiceError::Api(crate::api::ApiError::Decode(format!(
                "the list's tasks could not be read: {error}"
            )))
        })
    }

    /// Copy a public list, with its tasks, into this account. The server makes the copy and
    /// answers with the new list; it is cached at once, and its tasks with it when the answer
    /// carries them, so the sidebar and the list can draw before the next sync pass.
    pub async fn copy(&self, id: &str) -> Result<TaskList> {
        let request = self
            .context
            .client
            .post(endpoints::copy_list(id))
            .value(json!({ "includeTasks": true }));
        let answer = self.context.client.send(request).await?;
        let copied = answer.get("list").cloned().unwrap_or(answer);
        let list: TaskList = serde_json::from_value(copied.clone()).map_err(|error| {
            ServiceError::Api(crate::api::ApiError::Decode(format!(
                "the copied list could not be read: {error}"
            )))
        })?;
        self.context.store.upsert_list(&list)?;
        if let Some(tasks) = copied.get("tasks").and_then(|tasks| tasks.as_array()) {
            for task in tasks {
                if let Ok(task) = serde_json::from_value::<crate::model::Task>(task.clone()) {
                    self.context.store.upsert_task(&task)?;
                }
            }
        }
        Ok(list)
    }

    // ─── The list's picture (task 3a913e52) ────────────────────────────────────────────────

    /// Put a picture from this machine on the list: send the file, then write its address as an
    /// ordinary edit.
    ///
    /// The file goes straight to the secure-upload route the web's own picker posts to, with the
    /// list as its context — the route the Outbox's attachment handler uses, and the multipart it
    /// builds — and not through the Outbox, for the reason the profile photo does not: a picture
    /// is chosen while somebody watches, and one queued to appear later would change the list
    /// unbidden. The address the upload answers is what the web stores
    /// (`/api/v1/secure-files/{id}`); writing it on the list is the usual update, which does go
    /// through the Outbox.
    pub async fn set_image(&self, id: &str, path: &std::path::Path) -> Result<TaskList> {
        let bytes =
            std::fs::read(path).map_err(|error| ServiceError::LocalFile(error.to_string()))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("image");
        let mime = super::attachment::mime_for(path);
        let boundary = format!("astrid-list-image-{}", crate::outbox::new_temp_id());
        let context = json!({ "listId": id }).to_string();
        let body = super::attachment::multipart(&boundary, name, &mime, &bytes, &context);
        let request = self
            .context
            .client
            .post(endpoints::REQUEST_UPLOAD)
            .bytes(format!("multipart/form-data; boundary={boundary}"), body);
        let answer = self.context.client.send(request).await?;
        let file_id = answer
            .get("fileId")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| {
                ServiceError::Api(crate::api::ApiError::Decode(
                    "the upload answered without a file id".into(),
                ))
            })?;
        self.update(
            id,
            &ListChanges {
                image_url: Some(Some(endpoints::secure_file(file_id))),
                ..Default::default()
            },
        )
    }

    /// Where the list's picture can be drawn from, if it has one.
    ///
    /// The web resolves it as `imageUrl || coverImageUrl` (`lib/default-images.ts`). A secure
    /// file sits behind the session, so an image control could not fetch it: it is fetched here
    /// with the signed-in client, once, into the attachment cache, and answered as a local path.
    /// Any other site path — the web's placeholders — is made absolute against the API's base,
    /// and an absolute address is passed through. A list without a picture answers none; the
    /// web draws a hashed default icon then, which this client does not (CONTRACTS.md D14).
    pub async fn image(&self, id: &str, cache_dir: &std::path::Path) -> Result<Option<ListImage>> {
        let list = self.require(id)?;
        match list.image_url.clone().or(list.cover_image_url.clone()) {
            Some(address) => self.image_at(&address, cache_dir).await,
            None => Ok(None),
        }
    }

    /// The same, for an address the caller holds rather than a list in this store — a public
    /// list's `imageUrl`, whose secure file needs the session as much as one of the reader's own
    /// (AATD-39: iOS draws the Bugs list's bug in the public sections too).
    pub async fn image_at(
        &self,
        address: &str,
        cache_dir: &std::path::Path,
    ) -> Result<Option<ListImage>> {
        let address = address.trim().to_string();
        if address.is_empty() {
            return Ok(None);
        }
        if address.starts_with("http://") || address.starts_with("https://") {
            return Ok(Some(ListImage {
                source: address,
                is_local: false,
            }));
        }
        // The legacy `/api/secure-files/` path is a secure file too: older lists still carry it,
        // and iOS's ListImageHelper accepts both (AATD-39).
        if let Some(rest) = address
            .strip_prefix("/api/v1/secure-files/")
            .or_else(|| address.strip_prefix("/api/secure-files/"))
        {
            let file_id: String = rest
                .split(['?', '#'])
                .next()
                .unwrap_or(rest)
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
                .collect();
            if file_id.is_empty() {
                return Ok(None);
            }
            let dir = cache_dir.join("list-images");
            // Keyed by the file rather than the list, so a changed picture is fetched and an
            // unchanged one is not.
            let cached = std::fs::read_dir(&dir).ok().and_then(|entries| {
                entries.flatten().map(|entry| entry.path()).find(|path| {
                    path.file_stem().and_then(|stem| stem.to_str()) == Some(file_id.as_str())
                })
            });
            let path = match cached {
                Some(path) => path,
                None => {
                    let request = self.context.client.get(endpoints::secure_file(&file_id));
                    let response = self.context.client.send_raw(request).await?;
                    let extension = match response.header("content-type") {
                        Some(kind) if kind.contains("png") => "png",
                        Some(kind) if kind.contains("jpeg") || kind.contains("jpg") => "jpg",
                        Some(kind) if kind.contains("gif") => "gif",
                        Some(kind) if kind.contains("webp") => "webp",
                        Some(kind) if kind.contains("svg") => "svg",
                        _ => "img",
                    };
                    std::fs::create_dir_all(&dir)
                        .map_err(|error| ServiceError::LocalFile(error.to_string()))?;
                    let path = dir.join(format!("{file_id}.{extension}"));
                    // Beside and rename, as the attachment cache does, so an interrupted fetch
                    // does not leave a truncated file that looks cached.
                    let temporary = path.with_extension("part");
                    std::fs::write(&temporary, &response.body)
                        .map_err(|error| ServiceError::LocalFile(error.to_string()))?;
                    std::fs::rename(&temporary, &path)
                        .map_err(|error| ServiceError::LocalFile(error.to_string()))?;
                    path
                }
            };
            return Ok(Some(ListImage {
                source: path.to_string_lossy().into_owned(),
                is_local: true,
            }));
        }
        Ok(Some(ListImage {
            source: format!(
                "{}/{}",
                self.context.client.base_url(),
                address.trim_start_matches('/')
            ),
            is_local: false,
        }))
    }

    /// Delete a list. The tasks in it are the server's business — it decides what happens to a task
    /// that was only in this list, and guessing here would show the user an answer the next sync
    /// contradicts.
    /// Delete a list.
    ///
    /// If it mirrored a remote one, the remote list is written down as excluded first — in an
    /// all-lists mode the next pass would see an unlinked remote list and helpfully make this one
    /// again, and again after that.
    pub fn delete(&self, id: &str) -> Result<()> {
        let now = self.context.clock.now();
        self.exclude_mirrored_list(id);
        self.context.store.delete_list(id)?;

        let entry = outbox::build(
            kind::DELETE_LIST,
            json!({ "listId": id }),
            &outbox::new_temp_id(),
            now,
        );
        let entry = match crate::model::is_temp_id(id) {
            true => entry.for_temp_id(id),
            false => entry,
        };
        journal::enqueue(&self.context.store, &entry)?;
        Ok(())
    }

    /// Say no to the remote list this one mirrored, if it mirrored one.
    ///
    /// Best effort, and for the same reasons as the task ledger: the link is gone by the time a
    /// pass could look it up, and a list somebody asked to delete has to go whatever happens here.
    fn exclude_mirrored_list(&self, id: &str) {
        use crate::external::ledger;
        let store = &self.context.store;
        if let Some((container_id, _)) = ledger::twin(store, "google.lists", id) {
            let _ = ledger::exclude(store, "google", &container_id);
            let _ = ledger::forget_link(store, "google.lists", id);
        }
    }

    /// Arrange the list by hand (task 7883f710).
    ///
    /// `displayed` is the order of the rows the shell showed — a filtered window, not the list.
    /// The whole order is completed here ([`crate::manual_order::arranged`]) so the list redraws
    /// in it at once, offline, and journalled whole; the server reconciles it again and its
    /// answer is what the cache keeps.
    pub fn set_manual_order(&self, id: &str, displayed: &[String]) -> Result<TaskList> {
        let now = self.context.clock.now();
        let mut list = self.require(id)?;
        let mut in_list = self.context.store.tasks_in_list(id)?;
        in_list.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        let by_creation: Vec<String> = in_list.into_iter().map(|task| task.id).collect();
        let order = crate::manual_order::arranged(
            displayed,
            list.manual_sort_order.as_deref(),
            &by_creation,
        );
        list.manual_sort_order = Some(order.clone());
        list.updated_at = Some(now);
        self.context.store.upsert_list(&list)?;

        let entry = outbox::build(
            kind::SET_MANUAL_ORDER,
            json!({ "listId": id, "order": order }),
            &outbox::new_temp_id(),
            now,
        );
        let entry = match crate::model::is_temp_id(id) {
            true => entry.for_temp_id(id),
            false => entry,
        };
        journal::enqueue(&self.context.store, &entry)?;
        Ok(list)
    }

    pub fn set_favorite(&self, id: &str, favorite: bool) -> Result<TaskList> {
        self.update(
            id,
            &ListChanges {
                is_favorite: Some(favorite),
                ..Default::default()
            },
        )
    }

    // ─── Membership ───────────────────────────────────────────────────────────────────────────
    //
    // Changing who is on a list — inviting, a role, removing — is `services::members`: sent at
    // once, and queued only when the network is what failed.

    /// The roster, from the server, and kept on the cached list afterwards — the same place the
    /// lists payload puts it — so the next open draws it at once and the permission helpers read
    /// the roster the screen shows.
    pub async fn members(&self, list_id: &str) -> Result<Vec<ListMember>> {
        Ok(self.roster(list_id).await?.0)
    }

    /// [`Self::members`], with this account's relationship to the list as the server states it
    /// (`user_role`). "viewer" is a non-member looking at a public list, where the roster comes
    /// back EMPTY rather than refused — so an empty roster means "not shown to you", not "nobody
    /// here" (Apple task 4a338b53). Absent from older servers.
    pub async fn roster(&self, list_id: &str) -> Result<(Vec<ListMember>, Option<String>)> {
        let request = self.context.client.get(endpoints::list_members(list_id));
        let answer = self.context.client.send(request).await?;
        let viewer_role = answer
            .get("user_role")
            .and_then(|role| role.as_str())
            .map(str::to_string);
        let members = keep_roster(&self.context.store, list_id, &answer)?;
        Ok((members, viewer_role))
    }

    /// The roster as last seen — from the lists payload, or from the last [`Self::members`].
    ///
    /// What the flyout opens with. It may be a sync old, which is why the flyout asks
    /// [`Self::members`] straight after; but a roster a minute stale beats an empty panel with a
    /// spinner, and beats a panel that refuses to open on a train with the list's own name,
    /// colour and privacy — none of which need a connection to draw.
    pub fn cached_members(&self, list_id: &str) -> Result<Vec<ListMember>> {
        Ok(self
            .context
            .store
            .list(list_id)?
            .and_then(|list| list.list_members)
            .unwrap_or_default())
    }

    pub async fn leave(&self, list_id: &str) -> Result<()> {
        let request = self.context.client.post(endpoints::leave_list(list_id));
        self.context.client.send(request).await?;
        self.context.store.delete_list(list_id)?;
        Ok(())
    }

    /// Who this list may be handed to.
    ///
    /// The server decides: it excludes AI agents (an agent cannot stand as a list's billing
    /// authority), people with a pending invitation (not members yet) and the owner themself, so
    /// no client re-derives the rule from the roster, where three copies would drift. An empty
    /// list is a 200 — "nobody to hand it to yet" — and is told apart from a refusal by
    /// [`transfer_availability`].
    pub async fn eligible_new_owners(&self, list_id: &str) -> Result<Vec<crate::model::User>> {
        let request = self
            .context
            .client
            .get(endpoints::transfer_ownership(list_id));
        let answer: serde_json::Value = self.context.client.send(request).await?;
        Ok(answer
            .get("eligibleOwners")
            .and_then(serde_json::Value::as_array)
            .map(|owners| {
                owners
                    .iter()
                    .filter_map(|owner| serde_json::from_value(owner.clone()).ok())
                    .collect()
            })
            .unwrap_or_default())
    }

    /// Hand the list to `new_owner_id` and leave it, in ONE call.
    ///
    /// The server does both in one transaction — `ownerId` moves, the new owner's member row
    /// goes, the caller's row goes — so there is no window where the transfer landed and the
    /// leave did not, and no `leave` afterwards against a list the caller is no longer on. The
    /// cache drops the list as [`leave`](Self::leave) does. Online-only, like every membership
    /// write: an optimistic owner change would fool every permission check until it was undone.
    pub async fn transfer_ownership(&self, list_id: &str, new_owner_id: &str) -> Result<()> {
        let request = self
            .context
            .client
            .post(endpoints::transfer_ownership(list_id))
            .value(json!({ "newOwnerId": new_owner_id }));
        self.context.client.send(request).await?;
        self.context.store.delete_list(list_id)?;
        Ok(())
    }

    fn require(&self, id: &str) -> Result<TaskList> {
        self.context
            .store
            .list(id)?
            .ok_or_else(|| ServiceError::NotFound {
                kind: "list",
                id: id.to_string(),
            })
    }
}

/// What the leave control offers an owner right now (Apple `ListOwnershipTransfer`, AITD-392).
///
/// The probe has four meaningfully different answers, and the point of this type is that they
/// stay four rather than collapsing into "worked" and "didn't":
///
/// - people came back → offer the picker;
/// - the list came back EMPTY → "you may, but there is nobody yet" — a 200, not an error;
/// - 403 → not the owner. The server, not the client, decides this; show nothing;
/// - 404 or unreachable → the route is not deployed, or the network failed. astrid-web does not
///   auto-deploy, so a build can reach a server that has never heard of the endpoint, and the
///   honest thing to show is "use the web app" rather than a broken button.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "availability")]
pub enum TransferAvailability {
    Unavailable,
    NotPermitted,
    NoEligibleOwners,
    Available { owners: Vec<crate::model::User> },
}

/// Read the probe. Takes the result rather than performing it, so the mapping — the whole
/// decision, and the part that is easy to get wrong — can be asserted without a server.
pub fn transfer_availability(result: Result<Vec<crate::model::User>>) -> TransferAvailability {
    match result {
        Ok(owners) if owners.is_empty() => TransferAvailability::NoEligibleOwners,
        Ok(owners) => TransferAvailability::Available { owners },
        Err(ServiceError::Api(crate::api::ApiError::Http { status: 403, .. })) => {
            TransferAvailability::NotPermitted
        }
        Err(_) => TransferAvailability::Unavailable,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ApiClient, StubTransport};
    use crate::platform::{FixedClock, MemorySecureStore};
    use crate::store::Store;
    use std::sync::Arc;

    struct Fixture {
        service: ListService,
        store: Arc<Store>,
    }

    fn fixture() -> Fixture {
        fixture_with(StubTransport::new())
    }

    /// Deleting a mirrored list has to be remembered here, because the link is gone the moment
    /// the list is — and in an all-lists mode the next pass would make the list again.
    #[test]
    fn deleting_a_mirrored_list_says_no_to_the_remote_one() {
        let fixture = fixture();
        crate::external::ledger::remember_links(
            &fixture.store,
            "google.lists",
            "google",
            [("l1".to_string(), "c1".to_string())],
        )
        .expect("remembers");
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Groceries"))
            .expect("writes");

        fixture.service.delete("l1").expect("deletes");

        assert_eq!(
            crate::external::ledger::excluded(&fixture.store, "google"),
            vec!["c1".to_string()]
        );
    }

    /// A list nobody mirrored has no remote counterpart to refuse, and excluding one would have
    /// auto-link quietly skipping a list the person never asked it to.
    #[test]
    fn deleting_an_unmirrored_list_excludes_nothing() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Groceries"))
            .expect("writes");

        fixture.service.delete("l1").expect("deletes");

        assert!(crate::external::ledger::excluded(&fixture.store, "google").is_empty());
    }

    fn fixture_with(transport: StubTransport) -> Fixture {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let context = Context::new(
            Arc::new(ApiClient::new(
                "https://astrid.cc",
                Arc::new(transport),
                Arc::new(MemorySecureStore::new()),
            )),
            store.clone(),
            Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z")),
        );
        Fixture {
            service: context.lists(),
            store,
        }
    }

    fn list_json(value: serde_json::Value) -> TaskList {
        serde_json::from_value(value).expect("decodes")
    }

    #[test]
    fn a_created_list_is_usable_before_it_is_sent() {
        let fixture = fixture();
        let created = fixture
            .service
            .create("Home", Some("#ff0000".into()))
            .expect("creates");

        assert!(crate::model::is_temp_id(&created.id));
        assert_eq!(fixture.service.all().expect("reads").len(), 1);
        let entries = journal::all(&fixture.store).expect("reads");
        assert_eq!(entries[0].kind, kind::CREATE_LIST);
        assert_eq!(entries[0].payload["body"]["name"], "Home");
    }

    /// ADEV-881: a list you just made is yours before the server answers. It was stored with no
    /// owner and no members, so its own creator could not add to it: the Apple apps hid quick-add
    /// and list settings on every list made offline or with no account. The server still decides
    /// ownership: the create's body names no owner.
    #[test]
    fn adev_881_a_created_list_belongs_to_its_creator() {
        let fixture = fixture();
        fixture
            .store
            .set_metadata(
                crate::services::account::CURRENT_USER_KEY,
                r#"{"id":"local_me","name":"Me"}"#,
            )
            .expect("remembers");

        let created = fixture.service.create("Home", None).expect("creates");

        assert_eq!(created.owner_id.as_deref(), Some("local_me"));
        let stored = fixture
            .store
            .list(&created.id)
            .expect("reads")
            .expect("stored");
        assert!(fixture.service.can_edit_tasks("local_me", &stored, &[]));
        assert!(fixture.service.can_manage("local_me", &stored, &[]));
        let entries = journal::all(&fixture.store).expect("reads");
        assert!(entries[0].payload["body"].get("ownerId").is_none());
    }

    /// ADEV-903: a list made on this device before ADEV-881 was cached with no owner, and signed
    /// out its create never lands. Recording the person on this device makes it theirs, as the
    /// server would. A list the server has answered for, or one with an owner, is left alone.
    #[test]
    fn adev_903_adopting_gives_ownerless_unanswered_lists_to_the_person_here() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&TaskList::new("temp_old", "Groceries"))
            .expect("writes");
        fixture
            .store
            .upsert_list(&TaskList::new("l-real", "Synced"))
            .expect("writes");
        let mut theirs = TaskList::new("temp_theirs", "Theirs");
        theirs.owner_id = Some("someone".into());
        fixture.store.upsert_list(&theirs).expect("writes");

        assert_eq!(
            fixture
                .service
                .adopt_unanswered("local_me")
                .expect("adopts"),
            1
        );

        let owner = |id: &str| {
            fixture
                .store
                .list(id)
                .expect("reads")
                .expect("stored")
                .owner_id
        };
        assert_eq!(owner("temp_old").as_deref(), Some("local_me"));
        assert_eq!(owner("l-real"), None);
        assert_eq!(owner("temp_theirs").as_deref(), Some("someone"));
        let stored = fixture
            .store
            .list("temp_old")
            .expect("reads")
            .expect("stored");
        assert!(fixture.service.can_edit_tasks("local_me", &stored, &[]));
        assert!(
            journal::all(&fixture.store).expect("reads").is_empty(),
            "nothing is sent"
        );
    }

    /// ADEV-881: with nobody recorded, a created list stays ownerless rather than guessing.
    #[test]
    fn adev_881_a_list_made_with_nobody_recorded_names_no_owner() {
        let fixture = fixture();
        let created = fixture.service.create("Home", None).expect("creates");
        assert_eq!(created.owner_id, None);
    }

    #[test]
    fn an_edit_sends_only_what_changed() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Home"))
            .expect("stores");

        fixture
            .service
            .update("l1", &ListChanges::name("House"))
            .expect("updates");
        assert_eq!(
            fixture
                .store
                .list("l1")
                .expect("reads")
                .expect("present")
                .name,
            "House"
        );
        let body = &journal::all(&fixture.store).expect("reads")[0].payload["body"];
        assert_eq!(body.as_object().expect("an object").len(), 1);
        assert_eq!(body["name"], "House");
    }

    /// ADEV-694: setting the list default sends the view I see, whole, and leaves the person
    /// following it; nothing else on the list rides along.
    #[test]
    fn adev_694_setting_the_default_view_sends_my_view_whole() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&list_json(json!({
                "id": "l1", "name": "Home", "followsDefaultView": false,
                "sortBy": "dueDate", "filterCompletion": "open", "filterPriority": "high"
            })))
            .expect("stores");

        let list = fixture.service.set_default_view("l1").expect("sets");
        assert!(list.follows_default_view());
        assert!(fixture
            .store
            .list("l1")
            .unwrap()
            .unwrap()
            .follows_default_view());

        let entries = journal::all(&fixture.store).expect("reads");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].kind, kind::UPDATE_LIST);
        let body = &entries[0].payload["body"];
        assert_eq!(body.as_object().expect("an object").len(), 1);
        assert_eq!(body["defaultView"]["sortBy"], "dueDate");
        assert_eq!(body["defaultView"]["filterCompletion"], "open");
        assert_eq!(body["defaultView"]["filterPriority"], "high");
        assert_eq!(
            body["defaultView"]["filterDueDate"],
            serde_json::Value::Null
        );
    }

    /// ADEV-694: returning to the default writes nothing but the reset, and changing the view
    /// again — sort or any filter — takes the person off the default.
    #[test]
    fn adev_694_returning_to_the_default_and_leaving_it_again() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&list_json(
                json!({ "id": "l1", "name": "Home", "followsDefaultView": false, "sortBy": "title" }),
            ))
            .expect("stores");

        let back = fixture
            .service
            .return_to_default_view("l1")
            .expect("returns");
        assert!(back.follows_default_view());
        let entries = journal::all(&fixture.store).expect("reads");
        assert_eq!(entries[0].payload["body"], json!({ "resetView": true }));

        // A rename is not a view change: still following.
        fixture
            .service
            .update("l1", &ListChanges::name("House"))
            .expect("updates");
        assert!(fixture
            .store
            .list("l1")
            .unwrap()
            .unwrap()
            .follows_default_view());

        for changes in [
            ListChanges {
                sort_by: Some(Some("priority".into())),
                ..Default::default()
            },
            ListChanges {
                filter_due_date: Some(Some("today".into())),
                ..Default::default()
            },
            ListChanges {
                filter_in_lists: Some(None),
                ..Default::default()
            },
        ] {
            fixture
                .service
                .return_to_default_view("l1")
                .expect("returns");
            fixture.service.update("l1", &changes).expect("updates");
            assert!(
                !fixture
                    .store
                    .list("l1")
                    .unwrap()
                    .unwrap()
                    .follows_default_view(),
                "{changes:?} gives the person a view of their own"
            );
        }
    }

    /// ADEV-1713: returning shows the default's sort and filters at once. A list with no default
    /// shows none; a server that did not say leaves the old view until its answer comes.
    #[test]
    fn adev_1713_returning_shows_the_default_before_the_server_answers() {
        let set = json!({ "sortBy": "priority", "filterPriority": "3" });
        for (default, sort, priority, due, hidden) in [
            (Some(set), Some("priority"), Some("3"), None, None),
            (Some(Value::Null), None, None, None, None),
            (None, Some("when"), None, Some("today"), Some("waiting")),
        ] {
            let fixture = fixture();
            let mut mine = json!({
                "id": "l1", "name": "Home", "followsDefaultView": false, "sortBy": "when",
                "filterDueDate": "today", "filterHiddenStatuses": "waiting"
            });
            if let Some(default) = &default {
                mine["listDefaultView"] = default.clone();
            }
            fixture.store.upsert_list(&list_json(mine)).expect("stores");
            fixture
                .service
                .return_to_default_view("l1")
                .expect("returns");
            let list = fixture.store.list("l1").unwrap().unwrap();
            assert!(list.follows_default_view());
            assert_eq!(list.sort_by.as_deref(), sort, "{default:?}");
            assert_eq!(list.filter_priority.as_deref(), priority, "{default:?}");
            assert_eq!(list.filter_due_date.as_deref(), due, "{default:?}");
            assert_eq!(
                list.filter_hidden_statuses.as_deref(),
                hidden,
                "{default:?}"
            );
        }
    }

    /// ADEV-1713: what an admin sets is the cached default too, so leaving it and returning works
    /// before the server answers. A view that chooses nothing is no default, as the server says it.
    #[test]
    fn adev_1713_setting_the_default_updates_the_cached_one() {
        for (sort, priority, expected) in [
            (
                "when",
                "3",
                json!({
                    "sortBy": "when", "filterPriority": "3", "filterAssignee": null,
                    "filterDueDate": null, "filterCompletion": null, "filterRepeating": null,
                    "filterAssignedBy": null, "filterInLists": null
                }),
            ),
            ("auto", "all", Value::Null),
        ] {
            let fixture = fixture();
            fixture
                .store
                .upsert_list(&list_json(json!({
                    "id": "l1", "name": "Home", "followsDefaultView": false,
                    "sortBy": sort, "filterPriority": priority,
                    "listDefaultView": { "sortBy": "manual" }
                })))
                .expect("stores");
            fixture.service.set_default_view("l1").expect("sets");
            let list = fixture.store.list("l1").unwrap().unwrap();
            let cached = serde_json::to_value(&list).expect("encodes");
            assert_eq!(cached.get("listDefaultView"), Some(&expected), "{sort}");
        }
    }

    /// ADEV-694: a list that never says it is following stays as it was when its sort changes —
    /// the flag is not invented for a server that does not send it.
    #[test]
    fn adev_694_a_silent_list_stays_silent_when_its_view_changes() {
        let fixture = fixture();
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Home"))
            .expect("stores");
        fixture
            .service
            .update(
                "l1",
                &ListChanges {
                    sort_by: Some(Some("title".into())),
                    ..Default::default()
                },
            )
            .expect("updates");
        assert_eq!(
            fixture
                .store
                .list("l1")
                .unwrap()
                .unwrap()
                .follows_default_view,
            None
        );
    }

    /// Virtual lists are not destinations: a picker that offered "Today" would be offering a view.
    /// A board column is, as on iOS (D28).
    #[test]
    fn virtual_lists_are_not_offered_as_destinations() {
        let fixture = fixture();
        fixture
            .store
            .upsert_lists(&[
                TaskList::new("l1", "Home"),
                list_json(json!({ "id": "s1", "name": "Doing", "listType": "status" })),
                list_json(json!({ "id": "v1", "name": "Today", "isVirtual": true })),
            ])
            .expect("stores");
        let destinations: Vec<String> = fixture
            .service
            .destinations()
            .expect("reads")
            .into_iter()
            .map(|list| list.id)
            .collect();
        assert!(destinations.contains(&"l1".to_string()));
        assert!(destinations.contains(&"s1".to_string()));
        assert!(!destinations.contains(&"v1".to_string()));
    }

    /// Favourites saved before ordering existed have no order at all. Falling back to the name
    /// keeps the sidebar stable instead of reshuffling on every launch.
    #[test]
    fn favourites_are_ordered_and_ties_fall_back_to_the_name() {
        let fixture = fixture();
        fixture
            .store
            .upsert_lists(&[
                list_json(json!({ "id": "a", "name": "Zebra", "isFavorite": true })),
                list_json(json!({ "id": "b", "name": "Apple", "isFavorite": true })),
                list_json(
                    json!({ "id": "c", "name": "Middle", "isFavorite": true, "favoriteOrder": 1 }),
                ),
                list_json(json!({ "id": "d", "name": "Not one" })),
            ])
            .expect("stores");

        let order: Vec<String> = fixture
            .service
            .favorites()
            .expect("reads")
            .into_iter()
            .map(|list| list.id)
            .collect();
        assert_eq!(order, vec!["c", "b", "a"]);
    }

    /// The shell asks a question and renders the answer. These are the questions.
    #[test]
    fn permission_questions_are_answered_here_rather_than_in_the_shell() {
        let fixture = fixture();
        let list = list_json(json!({
            "id": "l1",
            "name": "Shared",
            "privacy": "SHARED",
            "ownerId": "owner",
            "listMembers": [
                { "userId": "admin", "role": "admin" },
                { "userId": "member", "role": "member" }
            ]
        }));

        assert_eq!(fixture.service.role("owner", &list), Some(ListRole::Owner));
        assert_eq!(fixture.service.role("admin", &list), Some(ListRole::Admin));
        assert_eq!(
            fixture.service.role("member", &list),
            Some(ListRole::Member)
        );
        assert_eq!(fixture.service.role("stranger", &list), None);

        assert!(fixture.service.can_delete("owner", &list));
        assert!(!fixture.service.can_delete("admin", &list));
        assert!(fixture.service.can_manage_members("admin", &list, &[]));
        assert!(!fixture.service.can_manage_members("member", &list, &[]));
        assert!(fixture.service.can_edit_tasks("member", &list, &[]));
        assert!(!fixture.service.can_view("stranger", &list));
    }

    /// A list with no privacy on it — the thinner responses omit it — must not read as public.
    #[test]
    fn a_list_with_no_stated_privacy_is_treated_as_private() {
        let fixture = fixture();
        let list = list_json(json!({ "id": "l1", "name": "Home", "ownerId": "owner" }));
        assert!(!fixture.service.can_view("stranger", &list));
        assert!(fixture.service.can_view("owner", &list));
    }

    #[tokio::test]
    async fn leaving_a_list_removes_it_from_the_cache_once_the_server_agrees() {
        let fixture = fixture_with(StubTransport::new().push_json(
            "/api/v1/lists/l1/leave",
            200,
            json!({ "ok": true }),
        ));
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Shared"))
            .expect("stores");

        fixture.service.leave("l1").await.expect("leaves");
        assert!(fixture.store.list("l1").expect("reads").is_none());
    }

    #[tokio::test]
    async fn a_refused_leave_leaves_the_list_where_it_was() {
        let fixture = fixture_with(StubTransport::new().push_json(
            "/api/v1/lists/l1/leave",
            403,
            json!({ "error": "no" }),
        ));
        fixture
            .store
            .upsert_list(&TaskList::new("l1", "Shared"))
            .expect("stores");

        assert!(fixture.service.leave("l1").await.is_err());
        assert!(
            fixture.store.list("l1").expect("reads").is_some(),
            "the list must not vanish on a failure the user can see"
        );
    }

    // ── Handing a list over (web tasks f4b40af3, 359ca48f; Apple AITD-392) ──────────────────

    fn owner(id: &str) -> crate::model::User {
        serde_json::from_value(json!({ "id": id, "name": id, "email": format!("{id}@x.io") }))
            .expect("a user")
    }

    /// The four answers stay four. An empty list is "nobody yet", not a refusal; a 403 is the
    /// server saying "not the owner"; a 404 or a dead network is "not from here, use the web".
    #[test]
    fn the_probe_has_four_answers_and_keeps_them_apart() {
        assert_eq!(
            transfer_availability(Ok(vec![owner("dana")])),
            TransferAvailability::Available {
                owners: vec![owner("dana")]
            }
        );
        assert_eq!(
            transfer_availability(Ok(vec![])),
            TransferAvailability::NoEligibleOwners,
            "an empty array is a 200 — you may, but there is nobody yet"
        );
        assert_eq!(
            transfer_availability(Err(ServiceError::Api(crate::api::ApiError::Http {
                status: 403,
                message: "not the owner".into(),
            }))),
            TransferAvailability::NotPermitted
        );
        assert_eq!(
            transfer_availability(Err(ServiceError::Api(crate::api::ApiError::Http {
                status: 404,
                message: "no such route".into(),
            }))),
            TransferAvailability::Unavailable,
            "a server that has never heard of the route"
        );
        assert_eq!(
            transfer_availability(Err(ServiceError::Api(crate::api::ApiError::Transport(
                crate::api::transport::TransportError::Unreachable("offline".into())
            )))),
            TransferAvailability::Unavailable
        );
    }

    /// The handover is one call — transfer and leave together — and the list leaves the cache
    /// with it, as a plain leave does.
    #[tokio::test]
    async fn handing_a_list_over_posts_the_new_owner_and_drops_the_list_here() {
        let transport = Arc::new(
            StubTransport::new()
                .push_json(
                    "transfer-ownership",
                    200,
                    json!({ "eligibleOwners": [
                        { "id": "dana", "name": "Dana", "email": "dana@x.io" }
                    ]}),
                )
                .push_json(
                    "transfer-ownership",
                    200,
                    json!({ "message": "Ownership transferred successfully" }),
                ),
        );
        let store = Arc::new(Store::in_memory().expect("opens"));
        let context = Context::new(
            Arc::new(ApiClient::new(
                "https://astrid.cc",
                transport.clone(),
                Arc::new(MemorySecureStore::new()),
            )),
            store.clone(),
            Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z")),
        );
        let service = context.lists();
        store
            .upsert_list(&list_json(
                json!({ "id": "l1", "name": "Work", "ownerId": "me" }),
            ))
            .expect("stores");

        let owners = service.eligible_new_owners("l1").await.expect("owners");
        assert_eq!(owners.len(), 1);
        assert_eq!(owners[0].id, "dana");

        service
            .transfer_ownership("l1", "dana")
            .await
            .expect("hands over");
        let sent = transport.requests();
        let post = sent
            .iter()
            .find(|request| request.method.as_str() == "POST")
            .expect("a POST");
        assert!(
            post.url.ends_with("/api/v1/lists/l1/transfer-ownership"),
            "{}",
            post.url
        );
        let body: serde_json::Value =
            serde_json::from_slice(&post.body.clone().unwrap_or_default()).expect("a body");
        assert_eq!(body, json!({ "newOwnerId": "dana" }));
        assert!(
            store.list("l1").expect("reads").is_none(),
            "the caller is no longer on the list, so the cache lets it go"
        );
    }

    // ── Insights (web AWTD-1329, AWTD-1333; Windows task 48c624ad) ──────────────────────────

    /// A service wired to a stub, keeping the stub so a test can read what was sent.
    fn insights_fixture(transport: StubTransport) -> (ListService, Arc<StubTransport>) {
        let transport = Arc::new(transport);
        let context = Context::new(
            Arc::new(ApiClient::new(
                "https://astrid.cc",
                transport.clone(),
                Arc::new(MemorySecureStore::new()),
            )),
            Arc::new(Store::in_memory().expect("opens")),
            Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z")),
        );
        (context.lists(), transport)
    }

    fn insights_stub() -> StubTransport {
        StubTransport::new().push_json(
            "/insights",
            200,
            json!({ "insights": {
                "window": { "days": 7, "timeZone": "America/Los_Angeles",
                            "start": "2026-09-01", "end": "2026-09-07" },
                "series": [ { "date": "2026-09-07", "created": 2, "completed": 3 } ],
                "totals": { "created": 2, "completed": 3 },
                "createToComplete": { "medianMs": null, "sampleSize": 0 },
                "lanes": null,
                "contributors": []
            }}),
        )
    }

    /// The window and the zone are the whole question the route is asked, so they have to reach
    /// it. A zone left off would bucket a west-coast evening into the following day.
    #[tokio::test]
    async fn an_insights_request_carries_the_window_and_the_zone() {
        let (service, transport) = insights_fixture(insights_stub());

        service
            .insights("l1", 7, "America/Los_Angeles")
            .await
            .expect("insights");

        let sent = transport.requests();
        let url = &sent.first().expect("a request").url;
        assert!(url.contains("/api/v1/lists/l1/insights"), "{url}");
        assert!(url.contains("days=7"), "{url}");
        assert!(
            url.contains("tz=America%2FLos_Angeles"),
            "the zone is a path-shaped value and must survive escaping: {url}"
        );
    }

    /// The route answers 400 for a window it does not offer. A client that passed one through
    /// would turn a stale picker into an error screen, so the normalisation is here — where all
    /// three clients share it — rather than in each shell.
    #[tokio::test]
    async fn an_unoffered_window_is_asked_for_as_the_default() {
        assert_eq!(insight_window_days(14), DEFAULT_INSIGHT_WINDOW_DAYS);
        assert_eq!(insight_window_days(0), DEFAULT_INSIGHT_WINDOW_DAYS);
        for offered in INSIGHT_WINDOW_DAYS {
            assert_eq!(insight_window_days(offered), offered);
        }

        let (service, transport) = insights_fixture(insights_stub());
        service.insights("l1", 14, "UTC").await.expect("insights");

        let sent = transport.requests();
        assert!(
            sent.first().expect("a request").url.contains("days=30"),
            "{}",
            sent[0].url
        );
    }

    /// The answer is handed over as the server shaped it, `insights` unwrapped — a client that
    /// re-shaped it here would be the fourth place the contract lived. In particular a null
    /// median stays null: it means "nothing to take a median of", and a zero would read as
    /// instantaneous.
    #[tokio::test]
    async fn the_servers_shape_is_passed_through_with_its_nulls_intact() {
        let (service, _transport) = insights_fixture(insights_stub());

        let insights = service.insights("l1", 7, "UTC").await.expect("insights");

        assert_eq!(insights["window"]["days"], json!(7));
        assert_eq!(insights["totals"]["completed"], json!(3));
        assert_eq!(insights["createToComplete"]["medianMs"], Value::Null);
        assert_eq!(
            insights["lanes"],
            Value::Null,
            "a list that is not a board has no lanes, which is not the same as having none"
        );
        assert!(
            insights.get("insights").is_none(),
            "the envelope is unwrapped once, here, not by every caller"
        );
    }
}
