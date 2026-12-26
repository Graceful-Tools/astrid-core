//! Bounded proofs of the permission rules (ADEV-1252), for `cargo kani` (`cargo xtask verify-rules`).
//!
//! Compiled only under `cfg(kani)`: nothing here is in a shipped or wasm build.
//!
//! The inputs are small enough to cover completely. A list is built from a fixed vocabulary — three
//! privacies, four public types, the role spellings that have appeared in real rows, one membership
//! row, one legacy-array entry, one project — and every choice is a symbolic value, so each harness
//! holds for **every** combination, not a sample of them.
//!
//! What this does not cover, and the property tests in `tests/properties.rs` keep:
//! - arbitrary strings (ids and roles come from the fixed vocabulary above),
//! - lists with many rows (one membership row, one project member),
//! - repeating and Waiting, which take instants, time zones and strings Kani cannot bound
//!   usefully. They stay property-tested only.

use crate::permissions::{
    can_delete_list, can_edit_task, can_edit_tasks, can_manage_list, can_manage_members,
    can_set_list_default_view, can_view_list, has_explicit_list_role, role_in_list, Access,
    ListAccess, ListMembership, ListRole, ProjectAccess, ProjectMembership, UserRef,
};

const ME: &str = "me";

fn choose<'a>(options: &[&'a str]) -> &'a str {
    let index: usize = kani::any();
    kani::assume(index < options.len());
    options[index]
}

fn role() -> Option<String> {
    let index: usize = kani::any();
    kani::assume(index < 6);
    [
        None,
        Some("admin"),
        Some("ADMIN"),
        Some("member"),
        Some("viewer"),
        Some(""),
    ][index]
        .map(str::to_string)
}

fn any_list() -> ListAccess {
    let membership = kani::any::<bool>().then(|| ListMembership {
        user_id: choose(&["me", "ann"]).to_string(),
        role: role(),
        user: None,
    });
    let project = kani::any::<bool>().then(|| ProjectAccess {
        owner_id: kani::any::<bool>().then(|| choose(&["me", "ann"]).to_string()),
        members: kani::any::<bool>().then(|| {
            vec![ProjectMembership {
                user_id: choose(&["me", "ann"]).to_string(),
                role: role(),
            }]
        }),
        lists: None,
    });
    ListAccess {
        owner_id: choose(&["me", "ann", ""]).to_string(),
        owner: None,
        privacy: choose(&["PRIVATE", "SHARED", "PUBLIC", "public"]).to_string(),
        public_list_type: [
            None,
            Some("collaborative"),
            Some("copy_only"),
            Some("colaborative"),
        ][{
            let index: usize = kani::any();
            kani::assume(index < 4);
            index
        }]
        .map(str::to_string),
        list_members: membership.into_iter().collect(),
        list_type: None,
        admins: kani::any::<bool>().then(|| {
            vec![UserRef {
                id: choose(&["me", "ann"]).to_string(),
            }]
        }),
        members: None,
        project,
    }
}

fn creator() -> Option<&'static str> {
    [None, Some("me"), Some("ann")][{
        let index: usize = kani::any();
        kani::assume(index < 3);
        index
    }]
}

fn collaborative(list: &ListAccess) -> bool {
    list.privacy == "PUBLIC" && list.public_list_type.as_deref() == Some("collaborative")
}

/// No role means no view, no edit and no management, on any list.
#[kani::proof]
#[kani::unwind(8)]
fn no_role_means_no_ability() {
    let list = any_list();
    if role_in_list(ME, &list).is_none() {
        assert!(Access::of(ME, creator(), &list) == Access::NONE);
    }
}

/// Each stronger power implies the weaker one, for every list.
#[kani::proof]
#[kani::unwind(8)]
fn managing_implies_viewing_and_editing() {
    let list = any_list();
    let creator = creator();
    assert!(!can_manage_list(ME, &list) || can_view_list(ME, &list));
    assert!(!can_manage_list(ME, &list) || can_edit_tasks(ME, &list));
    assert!(!can_manage_members(ME, &list) || can_manage_list(ME, &list));
    assert!(!can_delete_list(ME, &list) || can_manage_list(ME, &list));
    assert!(!can_set_list_default_view(ME, &list) || can_manage_list(ME, &list));
    assert!(!has_explicit_list_role(ME, &list) || can_edit_tasks(ME, &list));
    assert!(!can_edit_task(ME, creator, &list) || can_edit_tasks(ME, &list));
}

/// A viewer never manages or deletes, and edits only on a collaborative list, and then only what
/// they wrote.
#[kani::proof]
#[kani::unwind(8)]
fn a_viewer_never_edits() {
    let list = any_list();
    let creator = creator();
    if role_in_list(ME, &list) == Some(ListRole::Viewer) {
        assert!(!can_manage_list(ME, &list));
        assert!(!can_delete_list(ME, &list));
        assert!(!has_explicit_list_role(ME, &list));
        if collaborative(&list) {
            assert!(!can_edit_task(ME, creator, &list) || creator == Some(ME));
        } else {
            assert!(!can_edit_tasks(ME, &list));
            assert!(!can_edit_task(ME, creator, &list));
        }
    }
}

/// `me` as a plain viewer, member or admin of the list, or its owner, everything else unchanged.
fn with_role(base: &ListAccess, role: Option<&str>, owner: bool) -> ListAccess {
    let mut list = base.clone();
    list.list_members.clear();
    if list.owner_id == ME {
        list.owner_id = "ann".to_string();
    }
    if let Some(role) = role {
        list.list_members.push(ListMembership {
            user_id: ME.to_string(),
            role: Some(role.to_string()),
            user: None,
        });
    }
    if owner {
        list.owner_id = ME.to_string();
    }
    list
}

fn abilities(creator: Option<&str>, list: &ListAccess) -> [bool; 8] {
    [
        can_view_list(ME, list),
        can_edit_tasks(ME, list),
        has_explicit_list_role(ME, list),
        can_manage_list(ME, list),
        can_manage_members(ME, list),
        can_delete_list(ME, list),
        can_edit_task(ME, creator, list),
        can_set_list_default_view(ME, list),
    ]
}

/// Raising a role (viewer, member, admin, owner) never removes an ability.
#[kani::proof]
#[kani::unwind(8)]
fn raising_a_role_never_removes_an_ability() {
    let base = any_list();
    let creator = creator();
    let ladder = [
        abilities(creator, &with_role(&base, Some("viewer"), false)),
        abilities(creator, &with_role(&base, Some("member"), false)),
        abilities(creator, &with_role(&base, Some("admin"), false)),
        abilities(creator, &with_role(&base, None, true)),
    ];
    for step in 0..3 {
        for ability in 0..8 {
            assert!(!ladder[step][ability] || ladder[step + 1][ability]);
        }
    }
}
