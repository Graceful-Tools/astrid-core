//! A list's settings, members and agent binding.
//!
//! Split out of one dispatch file by domain; the arms in `super::run` call these.

use super::*;

/// Every command about a list, its sharing or its membership, handed here whole by [`super::run`]
/// (task 8a91c5b0).
///
/// Every arm is short on purpose: it names a service call, and the service decides. An arm that
/// grew a rule would be a rule the shell's vocabulary had quietly acquired, in a file nobody
/// would look in for it.
pub(super) async fn run(app: &App, command: Command) -> Response {
    match command {
        Command::Lists => match app.context.lists().all() {
            Ok(lists) => Response::ok(lists),
            Err(error) => Response::failed(error.into()),
        },
        Command::List { list_id } => match app.context.lists().list(&list_id) {
            Ok(Some(list)) => Response::ok(list),
            Ok(None) => Response::failed(Failure::not_found("list", list_id)),
            Err(error) => Response::failed(error.into()),
        },
        Command::ShareList { list_id } => match app.context.share().link_for_list(&list_id).await {
            Ok(url) => Response::ok(serde_json::json!({ "url": url })),
            Err(error) => Response::failed(error.into()),
        },
        Command::ResolveShortcode { code } => answer(app.context.share().resolve(&code).await),
        Command::ListAgentOptions { list_id } => list_agent_options(app, &list_id).await,
        Command::GetProjectConnectors { project_id } => answer(
            app.context
                .project_sources()
                .refresh(&project_id)
                .await
                .map(|answer| answer.connectors),
        ),
        Command::ConnectProjectSource {
            project_id,
            source_kind,
            service_key,
            endpoint_url,
            credential,
        } => answer(
            app.context
                .project_sources()
                .connect(
                    &project_id,
                    crate::services::project_sources::ConnectDraft {
                        kind: source_kind,
                        service_key,
                        endpoint_url,
                        credential,
                    },
                )
                .await
                .map(|(connector, _)| connector),
        ),
        Command::TestProjectConnector {
            project_id,
            connector_id,
            metric_key,
        } => answer(
            app.context
                .project_sources()
                .test(&project_id, &connector_id, metric_key.as_deref())
                .await
                .map(|(tested, _)| tested),
        ),
        Command::RemoveProjectConnector {
            project_id,
            connector_id,
        } => answer(
            app.context
                .project_sources()
                .remove(&project_id, &connector_id)
                .await
                .map(|answer| answer.connectors),
        ),
        Command::GetListOrchestrationPolicy { list_id } => answer(
            app.context
                .orchestration_policy()
                .refresh_list(&list_id)
                .await
                .map(|answer| answer.policy),
        ),
        Command::SetProjectTradeoff {
            project_id,
            tradeoff,
        } => answer(
            app.context
                .orchestration_policy()
                .set_project_tradeoff(&project_id, tradeoff)
                .await,
        ),
        Command::SetListOrchestrationPolicy {
            list_id,
            policy,
            preset,
        } => answer(
            app.context
                .orchestration_policy()
                .set_list_policy(&list_id, policy, preset)
                .await,
        ),
        Command::SetProjectOrchestrationPolicy {
            project_id,
            policy,
            preset,
        } => answer(
            app.context
                .orchestration_policy()
                .set_project_policy(&project_id, policy, preset)
                .await,
        ),
        Command::ListInsights {
            list_id,
            days,
            time_zone,
        } => answer(
            app.context
                .lists()
                .insights(
                    &list_id,
                    days.unwrap_or(crate::services::list::DEFAULT_INSIGHT_WINDOW_DAYS),
                    time_zone.as_deref().unwrap_or("UTC"),
                )
                .await,
        ),
        Command::CreateList {
            name,
            color,
            description,
            privacy,
            project_id,
        } => {
            if let Some(project_id) = project_id.as_deref() {
                if let Err(failure) = may_create_in(app, project_id) {
                    return Response::failed(failure);
                }
            }
            let created = app
                .context
                .lists()
                .create_in(&name, color, privacy, project_id);
            match (created, description) {
                // A description rides on the list's first edit, which the journal sends after the
                // create: the create's body is the web's, and it takes no description.
                (Ok(list), Some(description)) if !description.is_empty() => {
                    let changes = crate::services::ListChanges {
                        description: Some(Some(description)),
                        ..Default::default()
                    };
                    answer(app.context.lists().update(&list.id, &changes))
                }
                (created, _) => answer(created),
            }
        }
        Command::UpdateList { list_id, changes } => match list_changes_from_json(&changes) {
            Ok(changes) => answer(app.context.lists().update(&list_id, &changes)),
            Err(failure) => Response::failed(failure),
        },
        Command::SetListDefaultView { list_id } => set_default_view(app, &list_id),
        Command::ReturnToListDefaultView { list_id } => {
            if crate::model::TaskList::is_synthesised_id(&list_id) {
                return Response::failed(Failure::not_found("list", &list_id));
            }
            answer(app.context.lists().return_to_default_view(&list_id))
        }
        Command::SetListProject {
            list_id,
            project_id,
        } => set_list_project(app, &list_id, project_id),
        Command::ListProjectMoves { list_id } => list_project_moves(app, list_id.as_deref()),
        Command::DeleteList { list_id } => match app.context.lists().delete(&list_id) {
            Ok(()) => Response::done(),
            Err(error) => Response::failed(error.into()),
        },
        Command::SetListFavorite { list_id, favorite } => {
            answer(app.context.lists().set_favorite(&list_id, favorite))
        }
        Command::SetManualOrder { list_id, order } => {
            answer(app.context.lists().set_manual_order(&list_id, &order))
        }
        Command::SetListImage { list_id, path } => answer(
            app.context
                .lists()
                .set_image(&list_id, std::path::Path::new(&path))
                .await,
        ),
        Command::ListImage {
            image_url: Some(address),
            ..
        } => answer(
            app.context
                .lists()
                .image_at(&address, app.attachment_cache())
                .await,
        ),
        Command::ListImage { list_id, .. } => answer(
            app.context
                .lists()
                .image(&list_id, app.attachment_cache())
                .await,
        ),
        Command::PublicLists => answer(app.context.lists().public_lists().await),
        Command::CopyList { list_id } => answer(app.context.lists().copy(&list_id).await),
        Command::PublicList { list_id } => public_list(app, &list_id).await,
        Command::MyTasksList => Response::ok(app.context.lists().my_tasks()),
        Command::ListMembers { list_id } => list_members(app, &list_id),
        Command::EligibleNewOwners { list_id } => {
            Response::ok(crate::services::list::transfer_availability(
                app.context.lists().eligible_new_owners(&list_id).await,
            ))
        }
        Command::TransferListOwnership {
            list_id,
            new_owner_id,
        } => answer_done(
            app.context
                .lists()
                .transfer_ownership(&list_id, &new_owner_id)
                .await,
        ),
        Command::RefreshListMembers { list_id } => {
            match app.context.lists().roster(&list_id).await {
                Ok((_, viewer_role)) => {
                    let mut answer = list_members(app, &list_id);
                    if let Some(value) = answer.value.as_mut() {
                        value["viewerRole"] = serde_json::json!(viewer_role);
                    }
                    answer
                }
                Err(error) => Response::failed(error.into()),
            }
        }
        Command::InviteToList {
            list_id,
            email,
            role,
        } => answer(app.context.members().invite(&list_id, &email, &role).await),
        Command::SetMemberRole {
            list_id,
            user_id,
            role,
        } => answer(
            app.context
                .members()
                .set_role(&list_id, &user_id, &role)
                .await,
        ),
        Command::RemoveMember { list_id, user_id } => {
            answer(app.context.members().remove(&list_id, &user_id).await)
        }
        Command::CancelInvitation { list_id, email } => answer(
            app.context
                .members()
                .cancel_invitation(&list_id, &email)
                .await,
        ),
        Command::SetInvitationRole {
            list_id,
            email,
            role,
        } => answer(
            app.context
                .members()
                .set_invitation_role(&list_id, &email, &role)
                .await,
        ),
        Command::LeaveList { list_id } => answer_done(app.context.lists().leave(&list_id).await),
        // `super::run` is one exhaustive match over every variant and the groups it routes are
        // disjoint, so the compiler has already proved nothing else reaches this arm.
        _ => misrouted("lists"),
    }
}

/// Who a list is shared with, and what this account may do about it.
///
/// The permissions come back with the members rather than being worked out in the shell: whether
/// somebody may change a role is [`crate::permissions`], and a screen that decided it itself would
/// be the fourth implementation of a rule whose failure mode is a control that 403s — or one that
/// quietly is not offered to somebody who should have it.
///
/// From the cache, and nothing else: one network call in here used to take the list's name,
/// colour, privacy, columns and permissions — all cache-derived — down with it whenever the
/// server could not be reached. The roster is refreshed by `RefreshListMembers`, which answers
/// with this same shape once the server has spoken.
pub(super) fn list_members(app: &App, list_id: &str) -> Response {
    let list = match app.context.lists().list(list_id) {
        Ok(Some(list)) => list,
        Ok(None) => return Response::failed(Failure::not_found("list", list_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let members = match app.context.lists().cached_members(list_id) {
        Ok(members) => members,
        Err(error) => return Response::failed(error.into()),
    };

    // The board's editable columns, for the Statuses section (task e5214fba): the defaults,
    // renamed or not, and the board's own — never Inbox or Done, which are derived.
    let statuses: Vec<serde_json::Value> = match &list.project_id {
        Some(project_id) => {
            let cached = app.store.lists().unwrap_or_default();
            super::board::board_columns(app, Some(project_id), &cached)
                .into_iter()
                .filter(|column| column.kind == crate::board::ColumnKind::Status)
                .map(|column| {
                    serde_json::json!({
                        "id": column.id,
                        "name": column.name,
                        "isDefault": crate::board::is_default_role(&column.id),
                    })
                })
                .collect()
        }
        None => Vec::new(),
    };

    let me = app.context.account().current_user_id().ok().flatten();
    let lists = app.context.lists();
    let projects = app.store.projects().unwrap_or_default();
    let roster = super::project_people::list_roster(
        app,
        me.as_deref().unwrap_or_default(),
        &list,
        &projects,
    );
    let (can_manage_members, can_manage_list, can_delete) = match me.as_deref() {
        Some(me) => (
            lists.can_manage_members(me, &list, &projects),
            lists.can_manage(me, &list, &projects),
            lists.can_delete(me, &list),
        ),
        None => (false, false, false),
    };
    // A GitHub-backed board's roster lives in the project, not in Astrid (`supports.membership`,
    // astrid-web's GITHUB_PROJECTS_WHITELABEL §11.3), so none of the three controls that would
    // change it are offered there — however the permission rules answer. Absent means classic,
    // so this takes nothing away from a list the server says nothing about (task 93ffa9ea).
    // What the list *is* — its name, colour, columns, whether it exists — is still Astrid's.
    let membership = list.supports_membership();

    // Pending invitations, minus anyone whose address is already a member's: an invitation the
    // person accepted on another device lingers in the list's copy until the next fetch, and iOS
    // drops it rather than showing somebody twice (ListMembershipTab, AATD-44).
    let member_emails: Vec<String> = members
        .iter()
        .filter_map(|member| member.user.as_ref().and_then(|user| user.email.clone()))
        .map(|email| email.to_lowercase())
        .collect();
    let invitations: Vec<&crate::model::ListInvite> = list
        .invitations
        .as_deref()
        .unwrap_or_default()
        .iter()
        .filter(|invite| !member_emails.contains(&invite.email.to_lowercase()))
        .collect();

    // Each member carries `initials` beside the record (DS38, ADEV-626): the letters a person with
    // no photo is drawn as, from `User::initials` rather than a shell's own rule.
    let members: Vec<serde_json::Value> = members
        .iter()
        .map(|member| {
            let mut json = serde_json::to_value(member).unwrap_or(serde_json::Value::Null);
            json["initials"] = serde_json::json!(crate::rows::json::initials_for(
                &member.user_id,
                member.user.as_ref()
            ));
            json
        })
        .collect();

    Response::ok(serde_json::json!({
        "description": list.description,
        // The owner as a person, for the roster's first row (AATD-44).
        "owner": list.owner,
        "invitations": invitations,
        "recentlyCompletedWindow": list.recently_completed_window,
        "listId": list.id,
        "name": list.name,
        "ownerId": list.owner_id,
        "projectId": list.project_id,
        "statuses": statuses,
        // The coding-agent binding (task f44b4a0c): which agent picks this list's tasks up, and
        // which repository it commits to. The choices are a separate, networked answer.
        "defaultAgentId": list.ai_agent_config.as_ref().and_then(|config| config.default_agent_id.clone()),
        "githubRepositoryId": list.github_repository_id,
        // How the list looks and who can see it (task 53780e75). The colour is the one every
        // screen draws — sidebar mark, row chip, detail chip — and the choices are the web's
        // palette, so a colour picked here is a colour the web offers too. Privacy comes back
        // as stored, absent when the server's thinner responses left it out, so the flyout can
        // say "unknown" rather than guessing "private".
        "color": list.display_color(),
        "colorChoices": rows::list_picks::LIST_COLOR_PALETTE,
        "privacy": list.privacy,
        // What a viewer of a public list may do (ADEV-1074): `permissions::access_of` treats a
        // public list with no type as copy-only, so a shell building a list for `composer` or
        // `listAccess` from this answer needs it to offer a collaborative list's box.
        "publicListType": list.public_list_type,
        // The list's picture as stored (task 3a913e52); where to draw it from is `listImage`.
        "imageUrl": list.image_url,
        "isFavorite": list.is_favorite.unwrap_or(false),
        // What a task added to this list starts as (task c4102c67), as the list stores it: an
        // absent assignee is the creator, "unassigned" is nobody, an id is that member.
        "defaults": {
            "assigneeId": list.default_assignee_id,
            "priority": list.default_priority.unwrap_or(0),
            "repeating": list.default_repeating.clone().unwrap_or_else(|| "never".into()),
            "dueDate": list.default_due_date.clone().unwrap_or_else(|| "none".into()),
            "dueTime": list.default_due_time,
        },
        // The same `supports` block the task detail answers with (task 897e25c5), because the
        // defaults section offers the very controls those keys gate: a board with no Priority
        // field mapped must not offer a DEFAULT priority for it either, and the default When /
        // When-time choices go with `dueDate`. Absent means classic, so a list the server says
        // nothing about keeps every default it has always had.
        "supports": super::supports_json(Some(&list)),
        "canManageMembers": can_manage_members && membership,
        "canManageList": can_manage_list,
        "canDeleteList": can_delete,
        // Leaving is for a list somebody else owns: an owner leaving their own list would strand
        // it, which is what deleting is for. And for a list they are on by themselves: somebody here
        // through the project leaves that (`roster.leave`), and leaving the list would change
        // nothing (ADEV-1579).
        "canLeave": membership
            && me.is_some()
            && list.owner_id.as_deref() != me.as_deref()
            && roster["leave"] != "project",
        // The owner is offered a handover instead: ownership is what `canDelete` keys on, so it
        // is handed to someone by name rather than implied by whoever remains (Apple AITD-392).
        // Whether there is anybody to hand it to is the server's answer, asked when the control
        // opens (`eligibleNewOwners`).
        "canTransferOwnership": membership && me.is_some() && list.owner_id.is_some() && list.owner_id.as_deref() == me.as_deref(),
        "currentUserId": me,
        "members": members,
        // Everybody on the list, once each, in the Membership tab's two groups, with what the reader
        // may do to them (ADEV-1579). `members` above stays the list's own seats, as it always was.
        "roster": roster,
    }))
}

/// The choices for a list's coding-agent settings (task f44b4a0c).
///
/// Both halves reach the network. The agents are what the account may run — the web's
/// `available-agents` — and the repositories are what its GitHub connection can see. A GitHub
/// that is not connected answers with an error, which is not a failure here: it is "no
/// repositories, and say why".
pub(super) async fn list_agent_options(app: &App, list_id: &str) -> Response {
    let list = match app.context.lists().list(list_id) {
        Ok(Some(list)) => list,
        Ok(None) => return Response::failed(Failure::not_found("list", list_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let client = &app.context.client;

    let agents: Vec<serde_json::Value> = match client
        .send(client.get(crate::api::endpoints::AVAILABLE_AGENTS))
        .await
    {
        Ok(answer) => answer
            .get("agents")
            .and_then(|value| value.as_array())
            .map(|agents| {
                agents
                    .iter()
                    .filter_map(|agent| {
                        let id = agent.get("id")?.as_str()?;
                        let name = agent
                            .get("name")
                            .and_then(|value| value.as_str())
                            .unwrap_or(id);
                        // The address an agent is invited by, its face and its kind (iOS's agents
                        // section, AATD-44): without the email no agent can be added to the list.
                        Some(serde_json::json!({
                            "id": id,
                            "name": name,
                            "email": agent.get("email"),
                            "image": agent.get("image"),
                            "aiAgentType": agent.get("aiAgentType"),
                        }))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        Err(error @ crate::api::ApiError::Unauthorized) => {
            return Response::failed(crate::services::ServiceError::Api(error).into())
        }
        Err(_) => Vec::new(),
    };

    let (repositories, github_connected) = match client
        .send(client.get(crate::api::endpoints::GITHUB_REPOSITORIES))
        .await
    {
        Ok(answer) => (
            answer
                .get("repositories")
                .and_then(|value| value.as_array())
                .map(|repositories| {
                    repositories
                        .iter()
                        .filter_map(|repository| {
                            let full_name = repository.get("fullName")?.as_str()?;
                            let name = repository
                                .get("name")
                                .and_then(|value| value.as_str())
                                .unwrap_or(full_name);
                            Some(serde_json::json!({ "fullName": full_name, "name": name }))
                        })
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default(),
            true,
        ),
        Err(_) => (Vec::new(), false),
    };

    Response::ok(serde_json::json!({
        "defaultAgentId": list.ai_agent_config.as_ref().and_then(|config| config.default_agent_id.clone()),
        "githubRepositoryId": list.github_repository_id,
        "agents": agents,
        "repositories": repositories,
        "githubConnected": github_connected,
    }))
}

/// One public list by its id, with what the reader may do in it (task c5f7d870).
///
/// The projection is here rather than in `permissions` because it adds no rule: `role` and
/// `canAddTask` are [`crate::permissions::role_in_list`] and
/// [`crate::permissions::can_edit_tasks`] verbatim, which the `permissions.json` fixture already
/// pins against web (the named case "viewer membership on a public collaborative list"), and
/// `canComment` reads the same `collaborative` gate the comments route enforces
/// (astrid-web `app/api/v1/tasks/[id]/comments/route.ts` — standard access, *or* the task is in a
/// public collaborative list). Projecting it in dispatch is what `canAddTasks` already does for
/// the rows answer, and like it `canAddTask` counts the list's project (ADEV-1514). `role` and
/// `canComment` are the list's own seats alone.
///
/// A reader we cannot name — signed out, so there is no current user — is told `null` and `false`
/// rather than refused: the list is public and still worth drawing, and the honest answer to "may
/// you add to it" is no.
async fn public_list(app: &App, list_id: &str) -> Response {
    let list = match app.context.lists().public_list(list_id).await {
        Ok(list) => list,
        Err(error) => return Response::failed(error.into()),
    };
    let access = crate::permissions::access_of(&list);
    let projects = app.store.projects().unwrap_or_default();
    let me = app.context.account().current_user_id().ok().flatten();
    let (role, can_comment, can_add) = match me.as_deref() {
        Some(me) => (
            crate::permissions::role_in_list(me, &access),
            crate::permissions::can_edit_tasks(me, &access),
            app.context.lists().can_edit_tasks(me, &list, &projects),
        ),
        None => (None, false, false),
    };
    Response::ok(serde_json::json!({
        "list": list,
        "role": role,
        // May the reader file something here — the whole point of opening a feedback list.
        "canAddTask": can_add,
        "canComment": can_comment,
    }))
}

pub(super) fn list_changes_from_json(
    value: &serde_json::Value,
) -> Result<crate::services::ListChanges, Failure> {
    let object = value
        .as_object()
        .ok_or_else(|| Failure::bad_request("changes must be an object"))?;
    let mut changes = crate::services::ListChanges::default();

    for (key, value) in object {
        match key.as_str() {
            "name" => changes.name = value.as_str().map(str::to_string),
            "color" => changes.color = Some(value.as_str().map(str::to_string)),
            "description" => changes.description = Some(value.as_str().map(str::to_string)),
            "privacy" => changes.privacy = serde_json::from_value(value.clone()).ok(),
            "imageUrl" => changes.image_url = Some(value.as_str().map(str::to_string)),
            "isFavorite" => changes.is_favorite = value.as_bool(),
            "favoriteOrder" => changes.favorite_order = Some(value.as_i64()),
            "sortBy" => changes.sort_by = Some(value.as_str().map(str::to_string)),
            "manualSortOrder" => {
                changes.manual_sort_order = serde_json::from_value(value.clone()).ok()
            }
            "showSubtasks" => changes.show_subtasks = value.as_bool(),
            "defaultAssigneeId" => {
                changes.default_assignee_id = Some(value.as_str().map(str::to_string))
            }
            "defaultPriority" => changes.default_priority = Some(value.as_i64()),
            "defaultDueTime" => changes.default_due_time = Some(value.as_str().map(str::to_string)),
            "defaultRepeating" => {
                changes.default_repeating = Some(value.as_str().map(str::to_string))
            }
            "defaultDueDate" => changes.default_due_date = Some(value.as_str().map(str::to_string)),
            "defaultAgentId" => changes.default_agent_id = Some(value.as_str().map(str::to_string)),
            "githubRepositoryId" => {
                changes.github_repository_id = Some(value.as_str().map(str::to_string))
            }
            "filterPriority" => changes.filter_priority = Some(value.as_str().map(str::to_string)),
            "filterDueDate" => changes.filter_due_date = Some(value.as_str().map(str::to_string)),
            "filterAssignee" => changes.filter_assignee = Some(value.as_str().map(str::to_string)),
            "filterRepeating" => {
                changes.filter_repeating = Some(value.as_str().map(str::to_string))
            }
            "filterAssignedBy" => {
                changes.filter_assigned_by = Some(value.as_str().map(str::to_string))
            }
            "filterInLists" => changes.filter_in_lists = Some(value.as_str().map(str::to_string)),
            "filterHiddenStatuses" => {
                changes.filter_hidden_statuses = Some(value.as_str().map(str::to_string))
            }
            "filterCompletion" => {
                changes.filter_completion = Some(value.as_str().map(str::to_string))
            }
            "recentlyCompletedWindow" => {
                changes.recently_completed_window =
                    Some(serde_json::from_value(value.clone()).unwrap_or(None))
            }
            "defaultIsPrivate" => changes.default_is_private = Some(value.as_bool()),
            "publicListType" => changes.public_list_type = Some(value.as_str().map(str::to_string)),
            "isVirtual" => changes.is_virtual = value.as_bool(),
            "virtualListType" => {
                changes.virtual_list_type = Some(value.as_str().map(str::to_string))
            }
            "projectId" => changes.project_id = Some(value.as_str().map(str::to_string)),
            "aiAgentConfig" => {
                changes.ai_agent_config = Some((!value.is_null()).then(|| value.clone()))
            }
            _ => {}
        }
    }
    Ok(changes)
}

// ─── Lists and projects (astrid-ios AITD-680, D68) ────────────────────────────────────────────

const MOVE_FORBIDDEN: &str = "LIST_PROJECT_MOVE_FORBIDDEN";
const CREATE_FORBIDDEN: &str = "LIST_PROJECT_CREATE_FORBIDDEN";

/// The signed-in person and the projects the cache holds, which is everything D68 reads.
fn me_and_projects(app: &App) -> Result<(String, Vec<crate::model::project::Project>), Failure> {
    let me = app
        .context
        .account()
        .current_user_id()
        .ok()
        .flatten()
        .ok_or_else(Failure::unauthorized)?;
    let projects = app
        .store
        .projects()
        .map_err(|error| Failure::cache(error.to_string()))?;
    Ok((me, projects))
}

fn may_create_in(app: &App, project_id: &str) -> Result<(), Failure> {
    let (me, projects) = me_and_projects(app)?;
    let project = projects
        .iter()
        .find(|project| project.id == project_id)
        .ok_or_else(|| Failure::not_found("project", project_id))?;
    if crate::list_project_moves::can_create_in(&me, project) {
        Ok(())
    } else {
        Err(
            Failure::refused(403, "You can't create a list in this project")
                .with_code(CREATE_FORBIDDEN),
        )
    }
}

const DEFAULT_VIEW_FORBIDDEN: &str = "LIST_DEFAULT_VIEW_FORBIDDEN";

/// Make the signed-in person's view the list's default — if they may (ADEV-694).
///
/// A refusal here is a convenience, as every local one is: the server decides again and answers
/// 403 to anyone else. My Tasks and the board's virtual columns have no list row to give a
/// default to.
fn set_default_view(app: &App, list_id: &str) -> Response {
    if crate::model::TaskList::is_synthesised_id(list_id) {
        return Response::failed(Failure::not_found("list", list_id));
    }
    let list = match app.context.lists().list(list_id) {
        Ok(Some(list)) => list,
        Ok(None) => return Response::failed(Failure::not_found("list", list_id)),
        Err(error) => return Response::failed(error.into()),
    };
    let me = match app.context.account().current_user_id().ok().flatten() {
        Some(me) => me,
        None => return Response::failed(Failure::unauthorized()),
    };
    let projects = app.store.projects().unwrap_or_default();
    if !app
        .context
        .lists()
        .can_set_default_view(&me, &list, &projects)
    {
        return Response::failed(
            Failure::refused(403, "Only an owner or admin can set a list's default view")
                .with_code(DEFAULT_VIEW_FORBIDDEN),
        );
    }
    answer(app.context.lists().set_default_view(list_id))
}

fn set_list_project(app: &App, list_id: &str, project_id: Option<String>) -> Response {
    let (me, projects) = match me_and_projects(app) {
        Ok(found) => found,
        Err(failure) => return Response::failed(failure),
    };
    let list = match app.context.lists().list(list_id) {
        Ok(Some(list)) => list,
        Ok(None) => return Response::failed(Failure::not_found("list", list_id)),
        Err(error) => return Response::failed(error.into()),
    };
    if list.project_id == project_id {
        return Response::ok(list);
    }
    let find = |id: &str| projects.iter().find(|project| project.id == id);
    let to = match project_id.as_deref() {
        Some(id) => match find(id) {
            Some(project) => Some(project),
            None => return Response::failed(Failure::not_found("project", id)),
        },
        None => None,
    };
    let from = list.project_id.as_deref().and_then(find);
    if !crate::list_project_moves::can_move(&me, &list, from, to) {
        return Response::failed(
            Failure::refused(403, "You can't move this list there").with_code(MOVE_FORBIDDEN),
        );
    }
    answer(app.context.lists().set_project(list_id, project_id))
}

fn list_project_moves(app: &App, list_id: Option<&str>) -> Response {
    let (me, projects) = match me_and_projects(app) {
        Ok(found) => found,
        Err(failure) => return Response::failed(failure),
    };
    let list = match list_id.map(|id| (id, app.context.lists().list(id))) {
        None => None,
        Some((_, Ok(Some(list)))) => Some(list),
        Some((id, Ok(None))) => return Response::failed(Failure::not_found("list", id)),
        Some((_, Err(error))) => return Response::failed(error.into()),
    };
    Response::ok(crate::list_project_moves::moves(
        &me,
        list.as_ref(),
        &projects,
    ))
}
