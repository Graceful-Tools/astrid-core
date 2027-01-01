//! A project's people, their invitations, and who gains or loses access when something moves
//! (ADEV-1579).
//!
//! What anybody may do is [`crate::project_people`], asked here with the signed-in person and the
//! cached project. The names are joined on afterwards, because the rules answer ids.

use super::*;
use crate::model::{Project, TaskList, User};
use crate::permissions::access_of;
use crate::project_people::{self, NamedList, ProjectKind};
use crate::services::project_members::{
    lists_of, named, people_behind, project_name_behind, ProjectMembers,
};

pub(super) async fn run(app: &App, command: Command) -> Response {
    let service = app.context.project_members();
    match command {
        Command::ProjectMembers { project_id } => members(app, &project_id, None),
        Command::RefreshProjectMembers { project_id } => {
            let result = service.refresh(&project_id).await.map(|_| None);
            after(app, &project_id, result)
        }
        Command::InviteToProject {
            project_id,
            user_id,
            email,
            role,
        } => {
            if user_id.is_none() && email.as_deref().is_none_or(|email| email.trim().is_empty()) {
                return Response::failed(Failure::bad_request("name a userId or an email"));
            }
            let result = service
                .add(&project_id, user_id.as_deref(), email.as_deref(), &role)
                .await;
            after(app, &project_id, result.map(Some))
        }
        Command::SetProjectMemberRole {
            project_id,
            user_id,
            role,
        } => {
            let result = service.set_role(&project_id, &user_id, &role).await;
            after(app, &project_id, result.map(Some))
        }
        Command::RemoveProjectMember {
            project_id,
            user_id,
            also_from_lists,
        } => {
            let result = service.remove(&project_id, &user_id, also_from_lists).await;
            after(app, &project_id, result.map(Some))
        }
        Command::SetProjectInvitationRole {
            project_id,
            invitation_id,
            role,
        } => {
            let result = service
                .set_invitation_role(&project_id, &invitation_id, &role)
                .await;
            after(app, &project_id, result.map(Some))
        }
        Command::CancelProjectInvitation {
            project_id,
            invitation_id,
        } => {
            let result = service.cancel_invitation(&project_id, &invitation_id).await;
            after(app, &project_id, result.map(Some))
        }
        Command::LeaveProject { project_id } => match signed_in(app) {
            Ok(me) => answer(service.leave(&project_id, &me).await),
            Err(failure) => Response::failed(failure),
        },
        Command::PreviewListMove {
            list_id,
            project_id,
        } => respond(preview_move(app, &list_id, project_id.as_deref())),
        Command::PreviewProjectDeletion { project_id } => {
            respond(preview_deletion(app, &project_id))
        }
        Command::PreviewProjectDeparture {
            project_id,
            user_id,
        } => respond(preview_departure(app, &project_id, user_id)),
        // `super::run` routes only the commands above here.
        _ => misrouted("project_people"),
    }
}

fn respond(result: Result<serde_json::Value, Failure>) -> Response {
    match result {
        Ok(value) => Response::ok(value),
        Err(failure) => Response::failed(failure),
    }
}

fn signed_in(app: &App) -> Result<String, Failure> {
    app.context
        .account()
        .current_user_id()
        .ok()
        .flatten()
        .ok_or_else(Failure::unauthorized)
}

fn cached_projects(app: &App) -> Result<Vec<Project>, Failure> {
    app.store
        .projects()
        .map_err(|error| Failure::cache(error.to_string()))
}

/// The people, after a call that may have changed them.
fn after(
    app: &App,
    project_id: &str,
    result: crate::services::Result<Option<serde_json::Value>>,
) -> Response {
    match result {
        Ok(answered) => members(app, project_id, answered),
        Err(error) => Response::failed(error.into()),
    }
}

/// `projectMembers`' answer, with what a change came to beside it: `member`, `invitation` and
/// `stillOnLists`, as the server said them.
fn members(app: &App, project_id: &str, answered: Option<serde_json::Value>) -> Response {
    let me = match signed_in(app) {
        Ok(me) => me,
        Err(failure) => return Response::failed(failure),
    };
    let people = match app.context.project_members().cached(project_id) {
        Ok(Some(people)) => people,
        Ok(None) => return Response::failed(Failure::not_found("project", project_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let lists = lists_of(&app.store, project_id).unwrap_or_default();
    let kind = kind_of(lists.iter());
    let ruled = project_people::people(&me, &people.access(), kind);
    if ruled.role.is_none() {
        return Response::failed(Failure::not_found("project", project_id));
    }
    let rows: Vec<serde_json::Value> = ruled
        .people
        .iter()
        .map(|person| with_user(person, &person.user_id, people.user(&person.user_id), true))
        .collect();
    let mut value = serde_json::json!({
        "projectId": project_id,
        "role": ruled.role,
        "canManage": ruled.can_manage,
        "canAdd": ruled.can_add,
        "cannotAddKey": ruled.cannot_add_key,
        "canAddOwnAgent": ruled.can_add_own_agent,
        "canLeave": ruled.can_leave,
        "currentUserId": me,
        "members": rows,
        // The server sends them to managers only, but a cache outlives a role.
        "invitations": if ruled.can_manage { people.invitations } else { Vec::new() },
    });
    for key in ["member", "invitation", "stillOnLists"] {
        if let Some(said) = answered.as_ref().and_then(|answered| answered.get(key)) {
            value[key] = said.clone();
        }
    }
    Response::ok(value)
}

/// GitHub keeps the people of the board these lists mirror. A project that only holds a list's goals
/// is never sent to a client, so it is never asked about here.
fn kind_of<'a>(mut lists: impl Iterator<Item = &'a TaskList>) -> ProjectKind {
    if lists.any(|list| list.is_github_backed() || !list.supports_membership()) {
        ProjectKind::GithubBacked
    } else {
        ProjectKind::Ordinary
    }
}

/// A rule's row with the person's record on it: `user` (null when this device has none) and
/// `initials`. Without `shows_email` the address is left out (R9), and nothing is made from it.
fn with_user(
    row: &impl serde::Serialize,
    id: &str,
    user: Option<&User>,
    shows_email: bool,
) -> serde_json::Value {
    let user = user.cloned().map(|user| User {
        email: user.email.filter(|_| shows_email),
        ..user
    });
    let mut json = serde_json::to_value(row).unwrap_or_default();
    json["initials"] = serde_json::json!(crate::rows::json::initials_for(id, user.as_ref()));
    json["user"] = serde_json::json!(user);
    json
}

/// `listMembers`' `roster`: who is on the list, in the two groups the Membership tab draws, each once,
/// with what the reader may do to them.
pub(super) fn list_roster(
    app: &App,
    me: &str,
    list: &TaskList,
    projects: &[Project],
) -> serde_json::Value {
    let people = people_behind(&app.store, list, projects);
    let access = crate::permissions::ListAccess {
        project: people.as_ref().map(ProjectMembers::access),
        ..access_of(list)
    };
    let kind = kind_of(std::iter::once(list));
    let roster = project_people::roster(me, &access, kind);
    let user = |id: &str| -> Option<&User> {
        let on_list = list.owner.iter().chain(
            list.list_members
                .iter()
                .flatten()
                .filter_map(|member| member.user.as_ref()),
        );
        on_list
            .chain(people.iter().filter_map(|people| people.user(id)))
            .find(|user| user.id == id)
    };
    let rows = |group: &[project_people::RosterPerson]| -> Vec<serde_json::Value> {
        group
            .iter()
            .map(|person| {
                with_user(
                    person,
                    &person.user_id,
                    user(&person.user_id),
                    person.shows_email,
                )
            })
            .collect()
    };
    serde_json::json!({
        "projectName": project_name_behind(&app.store, list, projects),
        "fromProject": rows(&roster.from_project),
        "onlyOnList": rows(&roster.only_on_list),
        "canAddToList": roster.can_add_to_list,
        "canAddToProject": roster.can_add_to_project,
        "canAddOwnAgentToProject": roster.can_add_own_agent_to_project,
        "leave": roster.leave,
    })
}

// ─── Previews ─────────────────────────────────────────────────────────────────────────────────

fn find<'a>(projects: &'a [Project], id: &str) -> Result<&'a Project, Failure> {
    projects
        .iter()
        .find(|project| project.id == id)
        .ok_or_else(|| Failure::not_found("project", id))
}

/// Who gains and loses access when `lists` go from one project to the other, with their names.
fn preview(
    lists: &[NamedList],
    from: Option<ProjectMembers>,
    to: Option<ProjectMembers>,
) -> serde_json::Value {
    let (before, after) = (
        from.as_ref().map(ProjectMembers::access),
        to.as_ref().map(ProjectMembers::access),
    );
    let change = project_people::access_change(lists, before.as_ref(), after.as_ref());
    let user = |id: &str| from.iter().chain(&to).find_map(|people| people.user(id));
    // A name is all a preview says, so no address is sent with one.
    let rows = |ids: &[String]| -> Vec<serde_json::Value> {
        ids.iter()
            .map(|id| with_user(&serde_json::json!({ "userId": id }), id, user(id), false))
            .collect()
    };
    serde_json::json!({
        "gains": rows(&change.gains),
        "loses": rows(&change.loses),
        "roleChanges": rows(&change.role_changes),
        "namesShown": change.names_shown,
    })
}

fn preview_move(
    app: &App,
    list_id: &str,
    project_id: Option<&str>,
) -> Result<serde_json::Value, Failure> {
    let list = app
        .context
        .lists()
        .list(list_id)
        .map_err(Failure::from)?
        .ok_or_else(|| Failure::not_found("list", list_id))?;
    let projects = cached_projects(app)?;
    let to = project_id.map(|id| find(&projects, id)).transpose()?;
    // An owner may take their list out of a project they cannot see. Its people are then the ones
    // the list's own member read named.
    let from = people_behind(&app.store, &list, &projects);
    Ok(preview(
        &named(std::slice::from_ref(&list)),
        from,
        to.map(ProjectMembers::of),
    ))
}

fn preview_deletion(app: &App, project_id: &str) -> Result<serde_json::Value, Failure> {
    let projects = cached_projects(app)?;
    let project = find(&projects, project_id)?;
    let lists = lists_of(&app.store, project_id)?;
    Ok(preview(
        &named(&lists),
        Some(ProjectMembers::of(project)),
        None,
    ))
}

/// What somebody taken out of the project keeps, or with no `user_id`, what leaving it means for the
/// reader. Lists as `{ id, name }`, because the screen names them.
fn preview_departure(
    app: &App,
    project_id: &str,
    user_id: Option<String>,
) -> Result<serde_json::Value, Failure> {
    let me = signed_in(app)?;
    let projects = cached_projects(app)?;
    let project = find(&projects, project_id)?;
    let lists = lists_of(&app.store, project_id)?;
    let person = user_id.unwrap_or_else(|| me.clone());
    let people = ProjectMembers::of(project);
    let access = people.access();
    let going = project_people::departure(&me, &person, &access, &named(&lists));
    let names = |ids: &[String]| -> Vec<serde_json::Value> {
        lists
            .iter()
            .filter(|list| ids.contains(&list.id))
            .map(|list| serde_json::json!({ "id": list.id, "name": list.name }))
            .collect()
    };
    Ok(serde_json::json!({
        "loses": names(&going.loses),
        "stillOnLists": names(&going.still_on_lists),
        "alsoRemovable": names(&going.also_removable),
        "notRemovable": names(&going.not_removable),
        "agents": going
            .agents
            .iter()
            .map(|id| with_user(&serde_json::json!({ "userId": id }), id, people.user(id), false))
            .collect::<Vec<_>>(),
    }))
}
