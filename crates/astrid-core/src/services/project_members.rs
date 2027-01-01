//! The people in a project, and the invitations not yet accepted (ADEV-1579; the API is astrid-web's
//! `docs/specs/PROJECT_MEMBERSHIP.md`).
//!
//! Who may do what is [`crate::project_people`]. This is where it meets the server and the cache.
//!
//! **Online only, and never journalled**, unlike a list's own members ([`super::members`]). One of
//! these changes opens or closes every list in the project, and the lists added later. Shown before
//! the server agreed, a removal would look finished while the person could still read everything. So
//! offline it fails, and nothing here has changed.
//!
//! The people are cached under a `metadata` key, so the screen draws with no network. After a change
//! the server's own list is fetched, with the projects, because access to every list in the project
//! is decided from those ([`crate::permissions::access_in`]). When that read fails the change has
//! still happened, and is laid over the cached people instead.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{Context, Result, ServiceError};
use crate::api::{endpoints, ApiError, Request};
use crate::model::{Project, ProjectMember, TaskList, User};
use crate::permissions::{ProjectAccess, ProjectAgent, ProjectMembership};
use crate::project_people::{self, NamedList};
use crate::store::Store;

const OWNER: &str = "owner";

/// One person in a project. `role` is `owner`, `admin` or `member`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectPersonRow {
    pub user: User,
    #[serde(default)]
    pub role: String,
}

/// An invitation to a project, waiting to be accepted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectInvitation {
    pub id: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub role: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub created_at: Option<String>,
}

/// A project's people as the server last answered them. `invitations` is empty for anybody who may
/// not manage the project: the server does not send theirs.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectMembers {
    #[serde(default)]
    pub members: Vec<ProjectPersonRow>,
    #[serde(default)]
    pub invitations: Vec<ProjectInvitation>,
}

impl ProjectMembers {
    /// These people as the rules read a project.
    pub fn access(&self) -> ProjectAccess {
        ProjectAccess {
            owner_id: self
                .members
                .iter()
                .find(|row| row.role.eq_ignore_ascii_case(OWNER))
                .map(|row| row.user.id.clone()),
            members: Some(
                self.members
                    .iter()
                    .map(|row| ProjectMembership {
                        user_id: row.user.id.clone(),
                        role: Some(row.role.clone()),
                        agent: ProjectAgent::of(&row.user),
                    })
                    .collect(),
            ),
            lists: None,
        }
    }

    pub fn user(&self, id: &str) -> Option<&User> {
        self.members
            .iter()
            .map(|row| &row.user)
            .find(|user| user.id == id)
    }

    /// The agents among them (ADEV-1682).
    pub(crate) fn agents(&self) -> impl Iterator<Item = &User> {
        self.members
            .iter()
            .map(|row| &row.user)
            .filter(|user| user.is_agent())
    }

    /// The people a cached project carries.
    pub(crate) fn of(project: &Project) -> Self {
        let owner_id = project
            .owner_id
            .clone()
            .or_else(|| project.owner.as_ref().map(|owner| owner.id.clone()));
        let owner = owner_id.map(|id| ProjectPersonRow {
            user: project
                .owner
                .clone()
                .filter(|owner| owner.id == id)
                .unwrap_or_else(|| User::new(id)),
            role: OWNER.into(),
        });
        let owns = owner.as_ref().map(|row| row.user.id.clone());
        let others = project
            .members
            .iter()
            .flatten()
            .filter(|member| Some(&member.user_id) != owns.as_ref())
            .map(|member| ProjectPersonRow {
                user: member
                    .user
                    .clone()
                    .unwrap_or_else(|| User::new(member.user_id.clone())),
                role: member.role.clone(),
            });
        ProjectMembers {
            members: owner.into_iter().chain(others).collect(),
            invitations: Vec::new(),
        }
    }
}

/// The project people a list's own member read carries, for somebody who cannot see the project.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListProjectPeople {
    /// The project they were read for: a list that has moved since is not in it.
    project_id: Option<String>,
    /// Its name, which the reader cannot get from the project itself. An older server sends none.
    #[serde(default)]
    project_name: Option<String>,
    people: Vec<ProjectPersonRow>,
}

impl ListProjectPeople {
    /// What was kept for the project `list` is in now.
    fn behind(store: &Store, list: &TaskList) -> Option<Self> {
        read::<Self>(store, &list_key(&list.id))
            .filter(|kept| kept.project_id.is_some() && kept.project_id == list.project_id)
    }
}

fn key(project_id: &str) -> String {
    format!("projectMembers:{project_id}")
}

fn list_key(list_id: &str) -> String {
    format!("listProjectMembers:{list_id}")
}

fn read<T: serde::de::DeserializeOwned>(store: &Store, key: &str) -> Option<T> {
    store
        .metadata(key)
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str(&json).ok())
}

fn write<T: Serialize>(store: &Store, key: &str, value: &T) -> Result<()> {
    if let Ok(json) = serde_json::to_string(value) {
        store.set_metadata(key, &json)?;
    }
    Ok(())
}

/// Keep a project's people: as `people` was read, or when it could not be, the ones the project
/// carries, beside the invitations already known.
pub(crate) fn keep_people(
    store: &Store,
    project: &Project,
    people: Option<&ProjectMembers>,
) -> Result<()> {
    let key = key(&project.id);
    let people = people.cloned().unwrap_or_else(|| ProjectMembers {
        invitations: read::<ProjectMembers>(store, &key)
            .unwrap_or_default()
            .invitations,
        ..ProjectMembers::of(project)
    });
    write(store, &key, &people)
}

/// Keep the `projectMembers` of a list's member read (`[{ user, projectRole, role }]`, web
/// ADEV-1580) and the `project` they are in (`{ id, name, kind }`, web ADEV-1582). An older server
/// sends neither, and then nothing is known about them here.
pub(crate) fn keep_list_people(store: &Store, list: &TaskList, answer: &Value) -> Result<()> {
    let people = answer
        .get("projectMembers")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|row| {
            Some(ProjectPersonRow {
                user: serde_json::from_value(row.get("user")?.clone()).ok()?,
                role: row.get("projectRole")?.as_str()?.to_string(),
            })
        })
        .collect();
    let project = |field: &str| Some(answer.get("project")?.get(field)?.as_str()?.to_string());
    write(
        store,
        &list_key(&list.id),
        &ListProjectPeople {
            project_id: project("id").or_else(|| list.project_id.clone()),
            project_name: project("name"),
            people,
        },
    )
}

/// The people of the project `list` is in, as far as this device knows: the cached project's, or
/// for a guest on one list, those its member read named. `None` for a list in no project.
pub(crate) fn people_behind(
    store: &Store,
    list: &TaskList,
    projects: &[Project],
) -> Option<ProjectMembers> {
    let project_id = list.project_id.as_deref()?;
    let cached = projects
        .iter()
        .find(|project| project.id == project_id && project.members.is_some())
        .map(ProjectMembers::of);
    cached.or_else(|| {
        ListProjectPeople::behind(store, list)
            .filter(|kept| !kept.people.is_empty())
            .map(|kept| ProjectMembers {
                members: kept.people,
                invitations: Vec::new(),
            })
    })
}

/// The cached projects, after one for each of `lists` whose project this reader cannot see: a guest
/// on one list, who knows only the people its member read named (ADEV-1690). Those carry no address,
/// because a guest is not shown them (R9).
pub(crate) fn projects_behind<'a>(
    store: &Store,
    lists: impl Iterator<Item = &'a TaskList>,
    projects: Vec<Project>,
) -> Vec<Project> {
    let unseen: Vec<Project> = lists
        .filter(|list| {
            !projects.iter().any(|project| {
                Some(&project.id) == list.project_id.as_ref() && project.members.is_some()
            })
        })
        .filter_map(|list| {
            let members = people_behind(store, list, &projects)?
                .members
                .into_iter()
                .map(|row| ProjectMember {
                    id: None,
                    project_id: None,
                    user_id: row.user.id.clone(),
                    role: row.role,
                    created_at: None,
                    updated_at: None,
                    user: Some(User {
                        email: None,
                        ..row.user
                    }),
                })
                .collect();
            Some(Project {
                id: list.project_id.clone()?,
                name: String::new(),
                description: None,
                color: None,
                image_url: None,
                key: None,
                owner_id: None,
                owner: None,
                members: Some(members),
                lists: None,
                custom_states: None,
                created_at: None,
                updated_at: None,
            })
        })
        .collect();
    unseen.into_iter().chain(projects).collect()
}

/// The name of the project `list` is in: the cached project's, or for a guest on one list, the one
/// its member read gave.
pub(crate) fn project_name_behind(
    store: &Store,
    list: &TaskList,
    projects: &[Project],
) -> Option<String> {
    projects
        .iter()
        .find(|project| Some(&project.id) == list.project_id.as_ref())
        .map(|project| project.name.clone())
        .or_else(|| ListProjectPeople::behind(store, list)?.project_name)
}

/// A project's lists as the rules take them. Its board columns are left out: they are the project's
/// own, and nobody is on one by themselves.
pub(crate) fn lists_of(store: &Store, project_id: &str) -> Result<Vec<TaskList>> {
    Ok(store
        .lists()?
        .into_iter()
        .filter(|list| list.project_id.as_deref() == Some(project_id) && !list.is_status_list())
        .collect())
}

pub(crate) fn named(lists: &[TaskList]) -> Vec<NamedList> {
    lists
        .iter()
        .map(|list| NamedList {
            id: list.id.clone(),
            access: crate::permissions::access_of(list),
        })
        .collect()
}

pub struct ProjectMemberService {
    context: Context,
}

impl ProjectMemberService {
    pub fn new(context: Context) -> Self {
        ProjectMemberService { context }
    }

    /// The people as last known: this project's own read, or what the projects read carried.
    pub fn cached(&self, project_id: &str) -> Result<Option<ProjectMembers>> {
        let store = &self.context.store;
        // Only for a project still in the cache: one left or deleted has no people to show.
        let Some(project) = store
            .projects()?
            .into_iter()
            .find(|project| project.id == project_id)
        else {
            return Ok(None);
        };
        Ok(Some(
            read(store, &key(project_id)).unwrap_or_else(|| ProjectMembers::of(&project)),
        ))
    }

    /// Ask the server. Fails offline, and the caller keeps what [`Self::cached`] gave it.
    pub async fn refresh(&self, project_id: &str) -> Result<ProjectMembers> {
        let client = &self.context.client;
        let answer = client
            .send(client.get(endpoints::project_members(project_id)))
            .await?;
        let members: ProjectMembers = serde_json::from_value(answer)
            .map_err(|error| ServiceError::Api(ApiError::Decode(error.to_string())))?;
        write(&self.context.store, &key(project_id), &members)?;
        Ok(members)
    }

    /// Add an account at once, or invite an address. Answers the server's `member` or `invitation`.
    pub async fn add(
        &self,
        project_id: &str,
        user_id: Option<&str>,
        email: Option<&str>,
        role: &str,
    ) -> Result<Value> {
        let mut body = json!({ "role": role });
        match (user_id, email) {
            (Some(user_id), _) => body["userId"] = json!(user_id),
            (None, email) => body["email"] = json!(email.map(str::trim)),
        }
        let request = self
            .context
            .client
            .post(endpoints::project_members(project_id))
            .value(body);
        self.change(project_id, request, |_| {}).await
    }

    pub async fn set_role(&self, project_id: &str, user_id: &str, role: &str) -> Result<Value> {
        let request = self
            .context
            .client
            .patch(endpoints::project_member(project_id, user_id))
            .value(json!({ "role": role }));
        self.change(project_id, request, |people| {
            for row in &mut people.members {
                if row.user.id == user_id {
                    row.role = role.to_string();
                }
            }
        })
        .await
    }

    /// Take somebody out of the project, and with `also_from_lists` off its lists as well, where the
    /// person asking may. Answers `stillOnLists`.
    pub async fn remove(
        &self,
        project_id: &str,
        user_id: &str,
        also_from_lists: bool,
    ) -> Result<Value> {
        let request = self
            .context
            .client
            .delete(endpoints::project_member(project_id, user_id))
            .query("alsoFromLists", also_from_lists.then(|| "true".to_string()));
        self.change(project_id, request, |people| {
            people.members.retain(|row| row.user.id != user_id);
        })
        .await
    }

    pub async fn set_invitation_role(
        &self,
        project_id: &str,
        invitation_id: &str,
        role: &str,
    ) -> Result<Value> {
        let request = self
            .context
            .client
            .patch(endpoints::project_invitation(project_id, invitation_id))
            .value(json!({ "role": role }));
        self.change(project_id, request, |people| {
            for invitation in &mut people.invitations {
                if invitation.id == invitation_id {
                    invitation.role = role.to_string();
                }
            }
        })
        .await
    }

    pub async fn cancel_invitation(&self, project_id: &str, invitation_id: &str) -> Result<Value> {
        let request = self
            .context
            .client
            .delete(endpoints::project_invitation(project_id, invitation_id));
        self.change(project_id, request, |people| {
            people
                .invitations
                .retain(|invitation| invitation.id != invitation_id);
        })
        .await
    }

    /// Leave the project. It goes from this device, with the lists `me` was on only through it.
    ///
    /// Which lists stay is the server's `stillOnLists`. An answer without it removes no list here:
    /// the next sync does, and dropping one the person is still on would lose it until a full one.
    pub async fn leave(&self, project_id: &str, me: &str) -> Result<Value> {
        let client = &self.context.client;
        let answer = client
            .send(client.post(endpoints::leave_project(project_id)))
            .await?;
        let store = &self.context.store;
        if let Some(kept) = answer.get("stillOnLists").and_then(Value::as_array) {
            let kept: Vec<&str> = kept
                .iter()
                .filter_map(|list| list.as_str().or_else(|| list.get("id")?.as_str()))
                .collect();
            let project = self.cached(project_id)?.unwrap_or_default().access();
            let lists = named(&lists_of(store, project_id)?);
            for id in project_people::departure(me, me, &project, &lists).loses {
                if !kept.contains(&id.as_str()) {
                    store.delete_list(&id)?;
                }
            }
        }
        store.delete_project(project_id)?;
        write(store, &key(project_id), &ProjectMembers::default())?;
        Ok(answer)
    }

    /// Send a change, then bring the people and the projects up to date.
    async fn change(
        &self,
        project_id: &str,
        request: Request,
        edit: impl FnOnce(&mut ProjectMembers),
    ) -> Result<Value> {
        let answer = self.context.client.send(request).await?;
        if self.refresh(project_id).await.is_err() {
            if let Some(mut people) = self.cached(project_id)? {
                edit(&mut people);
                write(&self.context.store, &key(project_id), &people)?;
            }
        }
        // The change is made whether or not this read works; the next sync reads the projects too.
        let _ = self.context.boards().refresh_projects().await;
        Ok(answer)
    }
}
