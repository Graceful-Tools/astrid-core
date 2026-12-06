//! A list's effective orchestration policy and a project's trade-off half of it, for the "How ideas
//! are judged" section of list settings (ADEV-590; web AWTD-1693, ADEV-281).
//!
//! The contract is web's `GET /api/v1/lists/{id}/orchestration-policy` and `GET|PUT
//! /api/v1/projects/{id}/orchestration-policy` (`services/orchestration-policy.service.ts`); the
//! spec is `docs/specs/PROJECT_SETTINGS.md` §2. The shape of the policy, and how a project's layer
//! and a list's lie over the default, are [`astrid_rules::orchestration`] and
//! [`astrid_rules::tradeoff`]: nothing here re-implements a threshold, and the answer's `effective`
//! is the server's resolution, never this crate's.
//!
//! ## Only the `tradeoff` key is written here
//!
//! A project stores ONE override, and its other keys (routing, the nine autonomy actions, who is
//! asked) belong to other sections of settings. The route replaces the whole override, so a write
//! of the trade-off half reads the project's stored override as the server sent it, changes the
//! `tradeoff` key and nothing else, and sends the whole back. The rest is carried as raw JSON, not
//! through [`PolicyOverride`], so a key a newer server adds is not dropped by an older client's
//! edit.
//!
//! ## Online-only, and why
//!
//! **The save is never journalled.** It is a read-modify-write of an object other editors also
//! change, so a copy delivered hours later would overwrite their edit with a base from before it,
//! and a change to the trade-off key makes the server re-evaluate every stored label (web
//! ADEV-281), which a person should see happen. A refusal (`403` an agent, not an owner or admin;
//! `400` a threshold the rules do not know) will say the same tomorrow, so it reaches the person who
//! asked. Offline the save fails and the cache is left alone. The **read** is cached, so the
//! section still draws with no network.

use astrid_rules::orchestration::{
    preset_of, resolve, AutonomyPreset, AutonomyPresetChoice, Policy, PolicyOverride,
};
use astrid_rules::tradeoff::TradeoffOverride;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::goals::refusal;
use super::{Context, Result, ServiceError};
use crate::api::{endpoints, ApiError};
use crate::store::Store;

/// Who may change what, as the server decides it for this caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct PolicyCanEdit {
    pub list: bool,
    pub project: bool,
}

/// What `GetListOrchestrationPolicy` answers: both stored layers and the policy agents on the list
/// run under.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ListPolicy {
    pub list_id: String,
    /// `None` for a list in no project.
    #[serde(default)]
    pub project_id: Option<String>,
    /// The list's own override. `None` inherits everything.
    #[serde(default)]
    pub list: Option<PolicyOverride>,
    /// The project's override. `None`: the default, or no project.
    #[serde(default)]
    pub project: Option<PolicyOverride>,
    /// The default, then the project's layer, then the list's. `effective.tradeoff` absent means
    /// no layer states a trade-off: no policy, and no label is drawn.
    pub effective: Policy,
    /// The default then the project's layer, before the list's: what the project editor shows as
    /// "Default (<value>)" for a field the project leaves unset (ADEV-597). Derived here by
    /// [`resolve`] from `project`, never read from the server, so a cache written before this
    /// field existed answers it too.
    #[serde(default)]
    pub project_effective: Policy,
    /// What the Autonomy control shows for `effective`: a preset, or `custom` (ADEV-593).
    /// Derived here from the nine values ([`preset_of`]), never read from the server.
    #[serde(default)]
    pub preset: AutonomyPresetChoice,
    /// What the project's own Autonomy picker shows: the preset of the project's layer over the
    /// default, `preset_of(resolve(project, None))` (ADEV-599). Derived here, never read from the
    /// server.
    #[serde(default)]
    pub project_preset: AutonomyPresetChoice,
    /// What a field of each layer falls back to when that layer leaves it unset (ADEV-599).
    /// Derived here, never read from the server.
    #[serde(default)]
    pub inherited: InheritedPolicies,
    /// Which engine resolved it on the server (`core`, or `typescript` when the mirror answered).
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub can_edit: PolicyCanEdit,
}

/// The policy a layer's unset field inherits: the project's from the default, the list's from the
/// project's layer over the default (`resolve(project, None)`, web's `resolvePolicy(project, null)`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct InheritedPolicies {
    pub project: Policy,
    pub list: Policy,
}

/// What `SetProjectTradeoff` answers: the project's view after the write.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectPolicy {
    pub project_id: String,
    #[serde(default)]
    pub project: Option<PolicyOverride>,
    /// The project's layer over the default, before any list's override.
    pub effective: Policy,
    /// What the Autonomy control shows for `effective` (ADEV-593), derived like
    /// [`ListPolicy::preset`].
    #[serde(default)]
    pub preset: AutonomyPresetChoice,
    #[serde(default)]
    pub engine: String,
    #[serde(default)]
    pub can_edit: bool,
}

pub fn list_key(list_id: &str) -> String {
    format!("listOrchestrationPolicy:{list_id}")
}

/// An answer, and whether it moved what is cached (the shell is told only when it did).
pub struct ListAnswer {
    pub policy: ListPolicy,
    pub changed: bool,
}

fn read(store: &Store, list_id: &str) -> Option<ListPolicy> {
    store
        .metadata(&list_key(list_id))
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<ListPolicy>(&json).ok())
        .map(derived)
}

/// `policy` with the fields this crate derives (`project_effective`, `preset`) set from the
/// stored ones.
fn derived(mut policy: ListPolicy) -> ListPolicy {
    policy.project_effective = resolve(policy.project.as_ref(), None);
    policy.preset = preset_of(&policy.effective);
    policy.project_preset = preset_of(&policy.project_effective);
    policy.inherited = InheritedPolicies {
        project: Policy::default(),
        list: policy.project_effective.clone(),
    };
    policy
}

fn write(store: &Store, list_id: &str, value: &ListPolicy) -> bool {
    if read(store, list_id).as_ref() == Some(value) {
        return false;
    }
    if let Ok(json) = serde_json::to_string(value) {
        let _ = store.set_metadata(&list_key(list_id), &json);
    }
    true
}

fn decode<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T> {
    serde_json::from_value(answer)
        .map_err(|error| ServiceError::Api(ApiError::Decode(error.to_string())))
}

fn decode_list(answer: Value) -> Result<ListPolicy> {
    Ok(derived(decode(answer)?))
}

fn decode_project(answer: Value) -> Result<ProjectPolicy> {
    let mut policy: ProjectPolicy = decode(answer)?;
    policy.preset = preset_of(&policy.effective);
    Ok(policy)
}

/// What a save sends: `policy` as the caller edited it, with `preset` (when asked) written over
/// its nine autonomy values. `null` clears the override.
fn body_policy(policy: Option<PolicyOverride>, preset: Option<AutonomyPreset>) -> Result<Value> {
    let policy = match preset {
        Some(preset) => Some(policy.unwrap_or_default().with_preset(preset)),
        None => policy,
    };
    serde_json::to_value(policy)
        .map_err(|error| ServiceError::Api(ApiError::Decode(error.to_string())))
}

/// `stored` with its `tradeoff` key set to `tradeoff` (removed when `None`), every other key as it
/// was. `null` when nothing is left, which the route reads as "clear the override".
pub fn with_tradeoff(stored: Option<Value>, tradeoff: Option<&TradeoffOverride>) -> Result<Value> {
    let mut fields = match stored {
        Some(Value::Object(fields)) => fields,
        _ => serde_json::Map::new(),
    };
    match tradeoff {
        Some(tradeoff) => {
            let value = serde_json::to_value(tradeoff)
                .map_err(|error| ServiceError::Api(ApiError::Decode(error.to_string())))?;
            fields.insert("tradeoff".into(), value);
        }
        None => {
            fields.remove("tradeoff");
        }
    }
    Ok(if fields.is_empty() {
        Value::Null
    } else {
        Value::Object(fields)
    })
}

pub struct OrchestrationPolicyService {
    context: Context,
}

impl OrchestrationPolicyService {
    pub fn new(context: Context) -> Self {
        OrchestrationPolicyService { context }
    }

    /// What is cached for this list, if anything was ever read. Draws at once, and with no network.
    pub fn cached_list(&self, list_id: &str) -> Option<ListPolicy> {
        read(&self.context.store, list_id)
    }

    /// Fetch a list's policy and cache the answer. Offline the cache answers, and with nothing
    /// cached that is an error, because there is no policy to invent: the section draws nothing.
    pub async fn refresh_list(&self, list_id: &str) -> Result<ListAnswer> {
        let client = &self.context.client;
        match client
            .send(client.get(endpoints::list_orchestration_policy(list_id)))
            .await
        {
            Ok(answer) => {
                let policy = decode_list(answer)?;
                let changed = write(&self.context.store, list_id, &policy);
                Ok(ListAnswer { policy, changed })
            }
            Err(error @ ApiError::Transport(_)) => match self.cached_list(list_id) {
                Some(policy) => Ok(ListAnswer {
                    policy,
                    changed: false,
                }),
                None => Err(refusal(error)),
            },
            Err(error) => Err(refusal(error)),
        }
    }

    /// Save the project's `tradeoff` layer (`None` removes it: the project states no trade-off),
    /// leaving every other key of its override as stored. Online only. Answers the project's view
    /// from the server's echo.
    pub async fn set_project_tradeoff(
        &self,
        project_id: &str,
        tradeoff: Option<TradeoffOverride>,
    ) -> Result<ProjectPolicy> {
        let client = &self.context.client;
        let current = client
            .send(client.get(endpoints::project_orchestration_policy(project_id)))
            .await
            .map_err(refusal)?;
        let stored = current.get("project").cloned().filter(|v| !v.is_null());
        let policy = with_tradeoff(stored, tradeoff.as_ref())?;
        let request = client
            .put(endpoints::project_orchestration_policy(project_id))
            .value(json!({ "policy": policy }));
        let answer = client.send(request).await.map_err(refusal)?;
        decode_project(answer)
    }

    /// Save the list's own override (ADEV-593; web's list settings, `PUT
    /// /api/v1/lists/{id}/orchestration-policy`). `policy` replaces the stored override whole, so a
    /// caller edits the `list` it read; `None` clears it and the list follows the project again.
    /// `preset`, when given, is written over the nine autonomy values first. Online only, for the
    /// reasons in the module doc; a `403` (an agent, not an owner or admin) or a `400` (a word the
    /// rules do not know) is a plain failure. Answers the list's view from the server's echo and
    /// caches it.
    pub async fn set_list_policy(
        &self,
        list_id: &str,
        policy: Option<PolicyOverride>,
        preset: Option<AutonomyPreset>,
    ) -> Result<ListPolicy> {
        let client = &self.context.client;
        let request = client
            .put(endpoints::list_orchestration_policy(list_id))
            .value(json!({ "policy": body_policy(policy, preset)? }));
        let answer = client.send(request).await.map_err(refusal)?;
        let saved = decode_list(answer)?;
        write(&self.context.store, list_id, &saved);
        Ok(saved)
    }

    /// Save the project's whole override, the "This project" half of the editor (ADEV-593). Same
    /// rules as [`Self::set_list_policy`]; a caller that changes only the trade-off uses
    /// [`Self::set_project_tradeoff`], which keeps the other keys as stored.
    pub async fn set_project_policy(
        &self,
        project_id: &str,
        policy: Option<PolicyOverride>,
        preset: Option<AutonomyPreset>,
    ) -> Result<ProjectPolicy> {
        let client = &self.context.client;
        let request = client
            .put(endpoints::project_orchestration_policy(project_id))
            .value(json!({ "policy": body_policy(policy, preset)? }));
        let answer = client.send(request).await.map_err(refusal)?;
        decode_project(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use astrid_rules::tradeoff::Level;

    fn tradeoff_layer(level: &str) -> PolicyOverride {
        serde_json::from_value(json!({ "tradeoff": { "minConfidenceToAct": level } }))
            .expect("a layer")
    }

    /// ADEV-597: a list's own trade-off does not leak into the project's resolved policy, which
    /// is the project editor's "Default (<value>)".
    #[test]
    fn adev_597_the_project_effective_policy_excludes_the_lists_layer() {
        let (project, list) = (tradeoff_layer("high"), tradeoff_layer("low"));
        let effective = resolve(Some(&project), Some(&list));
        let answer = json!({
            "listId": "l",
            "project": project,
            "list": list,
            "effective": effective,
        });
        let policy = decode_list(answer).expect("decodes");
        let level = |p: &Policy| p.tradeoff.as_ref().map(|t| t.min_confidence_to_act);
        assert_eq!(level(&policy.effective), Some(Level::Low));
        assert_eq!(level(&policy.project_effective), Some(Level::High));

        let bare = json!({ "listId": "l", "effective": Policy::default() });
        let bare = decode_list(bare).expect("decodes");
        assert_eq!(bare.project_effective, Policy::default());
    }

    /// ADEV-599: the project's own preset and what each layer falls back to are derived here, so a
    /// shell never holds the rule.
    #[test]
    fn adev_599_the_project_preset_and_inherited_policies_are_derived() {
        let project: PolicyOverride =
            serde_json::from_value(json!({ "autonomy": { "merge": "never" } })).expect("a layer");
        let list = tradeoff_layer("low");
        let effective = resolve(Some(&project), Some(&list));
        let answer = json!({
            "listId": "l",
            "project": project,
            "list": list,
            "effective": effective,
        });
        let policy = decode_list(answer).expect("decodes");
        let project_effective = resolve(Some(&project), None);
        assert_eq!(policy.project_preset, preset_of(&project_effective));
        assert_eq!(policy.inherited.project, Policy::default());
        assert_eq!(policy.inherited.list, project_effective);
        assert_eq!(policy.inherited.list, policy.project_effective);

        let bare =
            decode_list(json!({ "listId": "l", "effective": Policy::default() })).expect("decodes");
        assert_eq!(bare.project_preset, preset_of(&Policy::default()));
        assert_eq!(bare.inherited.list, Policy::default());
    }

    fn stated() -> TradeoffOverride {
        TradeoffOverride {
            min_confidence_to_act: Some(Level::High),
            ..TradeoffOverride::default()
        }
    }

    /// ADEV-590: a save changes the `tradeoff` key and keeps every other key of the stored
    /// override, including one this build does not know.
    #[test]
    fn adev_590_a_tradeoff_save_keeps_the_other_keys_of_the_override() {
        let stored = json!({ "autonomy": { "merge": "ask" }, "futureKey": [1] });
        let sent = with_tradeoff(Some(stored), Some(&stated())).expect("builds");
        assert_eq!(sent["autonomy"], json!({ "merge": "ask" }));
        assert_eq!(sent["futureKey"], json!([1]));
        assert_eq!(sent["tradeoff"], json!({ "minConfidenceToAct": "high" }));
    }

    /// ADEV-590: turning the switch off removes the key and only the key; an override with
    /// nothing else left is cleared (`null`), not stored as `{}`.
    #[test]
    fn adev_590_switching_the_tradeoff_off_removes_only_its_key() {
        let stored = json!({ "escalation": { "to": "listOwner" }, "tradeoff": { "minConfidenceToAct": "high" } });
        let sent = with_tradeoff(Some(stored), None).expect("builds");
        assert_eq!(sent, json!({ "escalation": { "to": "listOwner" } }));

        let only = json!({ "tradeoff": { "minConfidenceToAct": "high" } });
        assert_eq!(
            with_tradeoff(Some(only), None).expect("builds"),
            Value::Null
        );
        assert_eq!(with_tradeoff(None, None).expect("builds"), Value::Null);
    }
}
