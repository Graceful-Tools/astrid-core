//! A project's connectors to outside services, for the "Connected services" section of list
//! settings (ADEV-590; web ADEV-277, ADEV-475).
//!
//! The contract is web's `GET|POST /api/v1/projects/{id}/connectors`, `DELETE
//! …/connectors/{connectorId}` and `POST …/connectors/{connectorId}/test`
//! (`services/project-connectors.service.ts`). What may be offered and what connecting asks for are
//! the rules door's (`projectSourceOffering`, `projectSourceConnectFields`), not here.
//!
//! ## Online-only, and why
//!
//! **Connect, test and remove are never journalled.** A connector holds a credential: queueing one
//! would keep a secret in the journal, and an edit delivered hours later would connect a service the
//! person has since changed their mind about. A test is a live call to the outside service, so an
//! answer from the past is no answer at all. A refusal (`403` an agent or not an owner or admin,
//! `400` a field the server will not take, `404` the Goal Signals capability off) will say the same
//! tomorrow, so it reaches the person who asked. Offline, each of the three fails and the cache is
//! left alone.
//!
//! The **read** is cached under a `metadata` key so the section still draws with no network. A
//! credential is sent once and never read back: a connector says only that one is stored
//! (`has_credential`), and the cache therefore never holds one.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::goals::refusal;
use super::{Context, Result, ServiceError};
use crate::api::{endpoints, ApiError};
use crate::store::Store;

/// One connector, as the server answers it. Never carries the credential.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Connector {
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    /// `metric`, `experiment` or `estimator`. Kept as the server sent it, so a kind a newer server
    /// adds survives.
    #[serde(default)]
    pub kind: String,
    /// A service the environment defines, or `custom`.
    #[serde(default)]
    pub service_key: String,
    #[serde(default)]
    pub name: String,
    /// Only a custom connector has one.
    #[serde(default)]
    pub endpoint_url: Option<String>,
    /// A credential is stored. The credential itself is never returned.
    #[serde(default)]
    pub has_credential: bool,
    /// How the last call went (`ok`, `error`, or not yet called), as the server words it.
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub last_ok_at: Option<String>,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub created_at: Option<String>,
    /// What reads this source. Only the list read fills it, so a write's answer leaves it out.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used_by: Option<ConnectorUsage>,
}

/// How many goals, enforced guardrails and task experiments read one connector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ConnectorUsage {
    #[serde(default)]
    pub goals: u32,
    #[serde(default)]
    pub guardrails: u32,
    #[serde(default)]
    pub tasks: u32,
}

/// What `GetProjectConnectors` answers: the project's connectors.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ProjectConnectors {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub connectors: Vec<Connector>,
}

/// A reading a test asked for (`metric_key` given).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ConnectorReading {
    pub key: String,
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
}

/// What `TestProjectConnector` answers. A service that did not answer is `ok: false` with the
/// reason in `error`: the request itself worked, so it is not a failed command.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ConnectorTest {
    pub ok: bool,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub reading: Option<ConnectorReading>,
    pub connector: Connector,
}

/// A connector being connected. `kind` and `service_key` are what the section's offering named;
/// `endpoint_url` and `credential` are sent only when the service asks for them
/// (`projectSourceConnectFields`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ConnectDraft {
    pub kind: String,
    pub service_key: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endpoint_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

pub fn key(project_id: &str) -> String {
    format!("projectConnectors:{project_id}")
}

/// An answer, and whether it moved what is cached (the shell is told only when it did).
pub struct Answer {
    pub connectors: ProjectConnectors,
    pub changed: bool,
}

fn read(store: &Store, project_id: &str) -> Option<ProjectConnectors> {
    store
        .metadata(&key(project_id))
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str(&json).ok())
}

/// Keep `value` for a project; say whether it moved the cached one.
fn write(store: &Store, project_id: &str, value: &ProjectConnectors) -> bool {
    if read(store, project_id).as_ref() == Some(value) {
        return false;
    }
    if let Ok(json) = serde_json::to_string(value) {
        let _ = store.set_metadata(&key(project_id), &json);
    }
    true
}

fn decode<T: serde::de::DeserializeOwned>(answer: Value) -> Result<T> {
    serde_json::from_value(answer)
        .map_err(|error| ServiceError::Api(ApiError::Decode(error.to_string())))
}

pub struct ProjectSourcesService {
    context: Context,
}

impl ProjectSourcesService {
    pub fn new(context: Context) -> Self {
        ProjectSourcesService { context }
    }

    /// What is cached for this project. Draws at once, and with no network.
    pub fn cached(&self, project_id: &str) -> ProjectConnectors {
        read(&self.context.store, project_id).unwrap_or_else(|| ProjectConnectors {
            project_id: project_id.to_string(),
            ..ProjectConnectors::default()
        })
    }

    /// Fetch the project's connectors and cache the answer. Offline, the cache is the answer. A
    /// refusal (an agent, not an owner or admin, the capability off) is an error and the cache is
    /// left alone: the section draws nothing.
    pub async fn refresh(&self, project_id: &str) -> Result<Answer> {
        let client = &self.context.client;
        match client
            .send(client.get(endpoints::project_connectors(project_id)))
            .await
        {
            Ok(answer) => {
                let mut connectors: ProjectConnectors = decode(answer)?;
                connectors.project_id = project_id.to_string();
                let changed = write(&self.context.store, project_id, &connectors);
                Ok(Answer {
                    connectors,
                    changed,
                })
            }
            Err(ApiError::Transport(_)) => Ok(Answer {
                connectors: self.cached(project_id),
                changed: false,
            }),
            Err(error) => Err(refusal(error)),
        }
    }

    /// Connect a service. Online only. Answers the new connector; the cached list gains it.
    pub async fn connect(
        &self,
        project_id: &str,
        draft: ConnectDraft,
    ) -> Result<(Connector, bool)> {
        let body = json!({
            "kind": draft.kind,
            "serviceKey": draft.service_key,
            "endpointUrl": draft.endpoint_url.map(|url| url.trim().to_string()),
            "credential": draft.credential,
        });
        // Absent, not null: the server reads a null credential as "remove it".
        let body = match body {
            Value::Object(fields) => Value::Object(
                fields
                    .into_iter()
                    .filter(|(_, value)| !value.is_null())
                    .collect(),
            ),
            other => other,
        };
        let request = self
            .context
            .client
            .post(endpoints::project_connectors(project_id))
            .value(body);
        let answer = self.context.client.send(request).await.map_err(refusal)?;
        let created: Connector = decode(answer)?;
        let changed = self.record(project_id, &created);
        Ok((created, changed))
    }

    /// Call the service once and record how it went. Online only. A service that did not answer is
    /// `ok: false`, not an error.
    pub async fn test(
        &self,
        project_id: &str,
        connector_id: &str,
        metric_key: Option<&str>,
    ) -> Result<(ConnectorTest, bool)> {
        let body = match metric_key {
            Some(metric_key) => json!({ "metricKey": metric_key }),
            None => json!({}),
        };
        let request = self
            .context
            .client
            .post(endpoints::project_connector_test(project_id, connector_id))
            .value(body);
        let answer = self.context.client.send(request).await.map_err(refusal)?;
        let tested: ConnectorTest = decode(answer)?;
        let changed = self.record(project_id, &tested.connector);
        Ok((tested, changed))
    }

    /// Remove a connector. Online only. Answers the project's connectors without it.
    pub async fn remove(&self, project_id: &str, connector_id: &str) -> Result<Answer> {
        let request = self
            .context
            .client
            .delete(endpoints::project_connector(project_id, connector_id));
        self.context.client.send(request).await.map_err(refusal)?;
        let mut connectors = self.cached(project_id);
        connectors.connectors.retain(|c| c.id != connector_id);
        let changed = write(&self.context.store, project_id, &connectors);
        Ok(Answer {
            connectors,
            changed,
        })
    }

    /// Put a connector the server just answered into the cached list, keeping the `usedBy` the
    /// list read gave it (a write's answer has none).
    fn record(&self, project_id: &str, connector: &Connector) -> bool {
        let mut connectors = self.cached(project_id);
        let used_by = connectors
            .connectors
            .iter()
            .find(|c| c.id == connector.id)
            .and_then(|c| c.used_by);
        connectors.connectors.retain(|c| c.id != connector.id);
        connectors.connectors.push(Connector {
            used_by: connector.used_by.or(used_by),
            ..connector.clone()
        });
        write(&self.context.store, project_id, &connectors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ADEV-590: a connector never carries a credential, and a field a newer server adds is
    /// ignored rather than refused.
    #[test]
    fn adev_590_a_connector_reads_without_a_credential_and_ignores_new_fields() {
        let connector: Connector = serde_json::from_value(json!({
            "id": "c1", "projectId": "p1", "kind": "metric", "serviceKey": "custom",
            "name": "Fund", "endpointUrl": "https://x.example", "hasCredential": true,
            "state": "ok", "lastOkAt": null, "lastError": null,
            "createdAt": "2026-12-05T10:00:00.000Z", "futureField": 1
        }))
        .expect("decodes");
        assert!(connector.has_credential);
        let back = serde_json::to_value(&connector).expect("encodes");
        assert!(back.get("credential").is_none());
        assert!(back.get("usedBy").is_none());
    }

    /// ADEV-590: a draft sends only the fields it holds, so an absent credential is not a `null`
    /// the server would read as "remove it".
    #[test]
    fn adev_590_a_draft_leaves_out_what_it_does_not_hold() {
        let sent = serde_json::to_value(ConnectDraft {
            kind: "metric".into(),
            service_key: "plausible".into(),
            ..ConnectDraft::default()
        })
        .expect("encodes");
        assert_eq!(sent, json!({ "kind": "metric", "serviceKey": "plausible" }));
    }
}
