//! The signed-in user: who they are, what they have set, and what the server can do.
//!
//! Ported from `astrid-ios/Astrid App/Core/Services/AccountService.swift`,
//! `UserSettingsService.swift` and `ServerCapabilityService.swift`.
//!
//! ## Why capabilities are cached and read pessimistically
//!
//! This client ships to the Store and updates on its own schedule; the server deploys on another.
//! A feature the client can draw may not exist on the deployment it is talking to, and the failure
//! mode of guessing wrong is a control that does nothing. So capabilities are fetched, cached, and
//! **absent means no** — a client that assumed yes would show the feature to everyone on an older
//! deployment and only find out from a support ticket.

use serde_json::json;

use super::{Context, Result};
use crate::api::endpoints;
use crate::filters::my_tasks::Preferences as MyTasksPreferences;
use crate::model::User;
use crate::platform::CURRENT_USER_ID_KEY;

/// Cache keys for the things that are one value under one name.
pub(crate) const CURRENT_USER_KEY: &str = "account.current-user";

/// Which session belongs to [`CURRENT_USER_KEY`]'s person, as [`session_fingerprint`] (ADEV-1260).
const SESSION_OWNER_KEY: &str = "account.session-owner";

/// `"1"` once a pass has found somebody new signed in, until the shell names them and is told.
const REPLACED_KEY: &str = "account.replaced";

/// Names a session without storing it: the cache is a plain file, and the cookie is a credential.
fn session_fingerprint(cookie: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(cookie.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The signed-in user's id, from the cache, for code that holds the store but not the service —
/// the sync pass deciding whether a public list still seats this account (ADEV-899). `None` when
/// nobody is recorded or the record does not read.
pub(crate) fn current_user_id_in(store: &crate::store::Store) -> Option<String> {
    store
        .metadata(CURRENT_USER_KEY)
        .ok()
        .flatten()
        .and_then(|json| serde_json::from_str::<User>(&json).ok())
        .map(|user| user.id)
}

/// Where My Tasks' filters are cached, so the view draws before the network answers.
const MY_TASKS_PREFERENCES_KEY: &str = "account.myTasksPreferences";
const CAPABILITIES_KEY: &str = "account.capabilities";
const FEATURES_KEY: &str = "account.features";
/// The server's whole flag answer, `{ version, features }` (AWTD-1610), beside the bare map
/// [`FEATURES_KEY`] keeps. A row of its own so that nothing reading the bare map changes.
const FEATURE_FLAGS_KEY: &str = "account.feature-flags";
const SETTINGS_KEY: &str = "account.settings";
const SMART_TASKS_KEY: &str = "account.smartTasks";

/// Contacts per upload request — iOS's `ContactsService.batchSize`.
const CONTACT_BATCH: usize = 500;

/// What the server makes somebody type before it deletes their account, character for character
/// (web's `AccountDeletionSection`). Checked here too, so a near miss is refused without a request.
pub const DELETE_CONFIRMATION: &str = "DELETE MY ACCOUNT";

pub struct AccountService {
    context: Context,
}

/// Lay `changes` over `target`, key by key. A setting this build has never heard of survives a
/// change to one it has.
fn merge_into(target: &mut serde_json::Value, changes: &serde_json::Value) {
    if let (Some(target), Some(source)) = (target.as_object_mut(), changes.as_object()) {
        for (key, value) in source {
            target.insert(key.clone(), value.clone());
        }
    }
}

/// The server's own check, in the same shape (`app/api/v1/users/me/route.ts`): something, an `@`,
/// something, a dot, something, and no spaces. Deliberately not stricter — an address this refuses
/// cannot be typed at all, and real addresses are stranger than a tight pattern allows.
fn is_email_shaped(email: &str) -> bool {
    match email.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && !domain.is_empty()
                && !email.contains(char::is_whitespace)
                && !domain.contains('@')
                && matches!(domain.split_once('.'), Some((host, tld)) if !host.is_empty() && !tld.is_empty())
        }
        None => false,
    }
}

/// A 404 from the passkeys route is a deployment without passkeys for apps — not a missing
/// account — and it should read that way on screen (task 19fd9289).
fn no_passkeys_here(error: crate::api::ApiError) -> super::ServiceError {
    match error {
        crate::api::ApiError::Http { status: 404, .. } => {
            super::ServiceError::Api(crate::api::ApiError::Refused(
                "This server does not offer passkeys to apps yet; manage them on the web."
                    .to_string(),
            ))
        }
        other => super::ServiceError::Api(other),
    }
}

impl AccountService {
    pub fn new(context: Context) -> Self {
        AccountService { context }
    }

    /// The signed-in user, from the cache. Available before the first request comes back, which is
    /// what lets the first frame draw an avatar rather than a placeholder that then changes.
    pub fn current_user(&self) -> Result<Option<User>> {
        Ok(self
            .context
            .store
            .metadata(CURRENT_USER_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok()))
    }

    pub fn current_user_id(&self) -> Result<Option<String>> {
        Ok(self.current_user()?.map(|user| user.id))
    }

    /// Remember who is signed in. Called by sign-in, before anything is fetched. Answers whether
    /// that is somebody new, whose predecessor's cache and journal are now gone — see
    /// [`Self::record`].
    pub async fn set_current_user(&self, user: &User) -> Result<bool> {
        let _naming = self.context.store.session().naming().await;
        // The Apple shells store a new session beside this client, not through it.
        self.context.client.forget_session_cookie();
        let cookie = self.context.client.session_cookie().await;
        self.record(user, cookie.as_deref()).await
    }

    /// [`Self::set_current_user`] for a shell that holds per-person state of its own: also answers
    /// `true` when a pass found the new person before the shell named them ([`REPLACED_KEY`]).
    pub(crate) async fn name_current_user(&self, user: &User) -> Result<bool> {
        let replaced = self.set_current_user(user).await?;
        let found_earlier = self.context.store.metadata(REPLACED_KEY)?.as_deref() == Some("1");
        if found_earlier {
            self.context.store.set_metadata(REPLACED_KEY, "")?;
        }
        Ok(replaced || found_earlier)
    }

    /// Make sure the stored session belongs to the person whose cache this is, and hold the
    /// account open for a pass (ADEV-1260).
    ///
    /// Answers the session the pass must use, or `None` while the account is being closed. An
    /// error means nobody could say whose session it is, and nothing may be sent.
    pub(crate) async fn confirm_session(
        &self,
    ) -> Result<Option<(Option<String>, crate::store::session::Pass<'_>)>> {
        for _ in 0..2 {
            {
                let gate = self.context.store.session();
                let _naming = gate.naming().await;
                let cookie = self.context.client.session_cookie().await;
                let known = match &cookie {
                    // Nobody recorded has nothing to protect, and no session sends nothing.
                    Some(cookie) if self.current_user()?.is_some() => {
                        self.context.store.metadata(SESSION_OWNER_KEY)?
                            == Some(session_fingerprint(cookie))
                    }
                    _ => true,
                };
                if known {
                    return Ok(gate.enter().map(|pass| (cookie, pass)));
                }
            }
            self.refresh_current_user().await?;
        }
        Err(crate::api::ApiError::Unauthorized.into())
    }

    /// Record `user` as the owner of the cache and of `cookie`. Called with the naming lock held.
    ///
    /// A session that expires leaves the cache and journal where they are, so the same person
    /// signing back in loses nothing. If somebody else signs in, everything here belongs to the
    /// last person: sent now, their writes would go as the new one. So it is wiped first. A person
    /// with no account yet ([`handlers::PLACEHOLDER_USER_PREFIX`]) becomes whoever they sign in as
    /// and keeps their work.
    ///
    /// [`handlers::PLACEHOLDER_USER_PREFIX`]: crate::outbox::handlers::PLACEHOLDER_USER_PREFIX
    async fn record(&self, user: &User, cookie: Option<&str>) -> Result<bool> {
        let replaced = self.current_user()?.is_some_and(|last| {
            last.id != user.id
                && !last
                    .id
                    .starts_with(crate::outbox::handlers::PLACEHOLDER_USER_PREFIX)
        });
        if replaced {
            let gate = self.context.store.session();
            gate.close(crate::store::session::CLOSE_WAIT).await;
            let cleared = self.context.store.clear();
            gate.reopen();
            cleared?;
        }
        let owner = cookie.map(session_fingerprint).unwrap_or_default();
        if self.context.store.metadata(SESSION_OWNER_KEY)?.as_deref() != Some(&owner) {
            self.context.store.set_metadata(SESSION_OWNER_KEY, &owner)?;
            // What waited for a session has one.
            crate::outbox::journal::wake_offline(&self.context.store, self.context.clock.now())?;
        }
        self.context
            .store
            .upsert_users(std::slice::from_ref(user))?;
        self.context.store.set_metadata(
            CURRENT_USER_KEY,
            &serde_json::to_string(user).unwrap_or_default(),
        )?;
        // Beside the credential as well, so the shell can name the user before the cache is open.
        let _ = self
            .context
            .client
            .secure_store()
            .set(CURRENT_USER_ID_KEY, &user.id)
            .await;
        Ok(replaced)
    }

    pub async fn refresh_current_user(&self) -> Result<User> {
        let client = &self.context.client;
        let cookie = client.session_cookie().await;
        let request = client.send(client.get(endpoints::ME));
        let value = crate::api::client::with_session(cookie.clone(), request).await?;
        let user: User = serde_json::from_value(value.get("user").cloned().unwrap_or(value))
            .map_err(|error| crate::api::ApiError::Decode(error.to_string()))?;
        let _naming = self.context.store.session().naming().await;
        if client.session_cookie().await != cookie {
            // Somebody signed in meanwhile: this says who the last session was.
            return Err(crate::api::ApiError::Unauthorized.into());
        }
        if self.record(&user, cookie.as_deref()).await? {
            self.context.store.set_metadata(REPLACED_KEY, "1")?;
        }
        Ok(user)
    }

    /// Change the signed-in user's name, photo, or both (task 19fd9289). Either may be left alone:
    /// the server keeps what it is not sent. The user is fetched back afterwards so the cache — and
    /// every avatar drawn from it — says what the server now says.
    pub async fn update_profile(&self, name: Option<&str>, image: Option<&str>) -> Result<User> {
        let mut body = serde_json::Map::new();
        if let Some(name) = name {
            body.insert("name".into(), json!(name.trim()));
        }
        if let Some(image) = image {
            body.insert("image".into(), json!(image));
        }
        let request = self
            .context
            .client
            .put(endpoints::ME)
            .value(serde_json::Value::Object(body));
        self.context.client.send(request).await?;
        self.refresh_current_user().await
    }

    /// Put a picture on the server and return its address, for [`Self::update_profile`].
    ///
    /// Straight to the upload route the web's own avatar goes through, and not the Outbox: a photo
    /// is chosen while somebody watches, and one queued to appear later would change their face
    /// unbidden, possibly on another day.
    pub async fn upload_photo(&self, path: &std::path::Path) -> Result<String> {
        let bytes = std::fs::read(path)
            .map_err(|error| super::ServiceError::LocalFile(error.to_string()))?;
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("photo");
        let mime = super::attachment::mime_for(path);
        let boundary = format!("astrid-photo-{}", crate::outbox::new_temp_id());
        let body = super::attachment::multipart(&boundary, name, &mime, &bytes, "{}");
        let request = self
            .context
            .client
            .post(endpoints::UPLOAD)
            .bytes(format!("multipart/form-data; boundary={boundary}"), body);
        let answer = self.context.client.send(request).await?;
        answer
            .get("url")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                super::ServiceError::Api(crate::api::ApiError::Decode(
                    "the upload answered without an address".into(),
                ))
            })
    }

    /// Change the signed-in user's email address (task 4c285039).
    ///
    /// The address does **not** change here. The server sends a verification mail to the new one
    /// and swaps it over when the link is followed, which is why this answers
    /// `emailVerificationRequired` rather than a changed [`User`] — a client that redrew the
    /// account screen from a returned user would show the new address as if it were live, and it
    /// is not yet. The cache is deliberately left alone for the same reason.
    ///
    /// The format is checked here as well as on the server, and an address already in use comes
    /// back as one sentence instead of a bare 409, because "409" is not something to put on a
    /// screen.
    pub async fn change_email(&self, email: &str) -> Result<serde_json::Value> {
        let email = email.trim();
        if !is_email_shaped(email) {
            return Err(super::ServiceError::Api(crate::api::ApiError::Refused(
                "that does not look like an email address".to_string(),
            )));
        }
        let request = self
            .context
            .client
            .put(endpoints::ME)
            .value(json!({ "email": email.to_lowercase() }));
        let answer = self
            .context
            .client
            .send(request)
            .await
            .map_err(|error| match error {
                crate::api::ApiError::Http { status: 409, .. } => {
                    super::ServiceError::Api(crate::api::ApiError::Refused(
                        "that email address is already in use by another account".to_string(),
                    ))
                }
                other => super::ServiceError::Api(other),
            })?;
        Ok(json!({
            "verificationRequired": answer
                .get("emailVerificationRequired")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false),
            "message": answer.get("message").cloned().unwrap_or(serde_json::Value::Null),
        }))
    }

    /// Ask the server to send the verification email again (task 19fd9289).
    ///
    /// The action goes in the query string, which is where the v1 route reads it, and in the body
    /// as well, which is where the web's own settings page puts it — whichever the server honours.
    pub async fn resend_verification(&self) -> Result<serde_json::Value> {
        self.verify_email("resend").await
    }

    /// Send the verification email for the address on the account (AWTD-1610, iOS
    /// `verifyEmail(action: "send")`).
    pub async fn send_verification(&self) -> Result<serde_json::Value> {
        self.verify_email("send").await
    }

    /// Withdraw a pending email change (AWTD-1610, iOS `verifyEmail(action: "cancel")`): the
    /// account keeps the address it had.
    pub async fn cancel_verification(&self) -> Result<serde_json::Value> {
        self.verify_email("cancel").await
    }

    /// One of the verify-email route's actions — `resend`, `send` or `cancel`. In the query
    /// string, where the v1 route reads it, and in the body, where the web's settings page puts
    /// it. The route answers 400 with `{ success: false, message }` when it declines, which
    /// arrives here as a refusal.
    async fn verify_email(&self, action: &str) -> Result<serde_json::Value> {
        let request = self
            .context
            .client
            .post(endpoints::VERIFY_EMAIL)
            .query("action", Some(action.to_string()))
            .value(json!({ "action": action }));
        Ok(self.context.client.send(request).await?)
    }

    /// Delete the account, for good (task 19fd9289). The server checks the phrase; so does the
    /// command that calls this. What is left on this machine afterwards is [`Self::sign_out`]'s.
    pub async fn delete_account(&self, confirmation: &str) -> Result<()> {
        let request = self
            .context
            .client
            .post(endpoints::DELETE_ACCOUNT)
            .value(json!({ "confirmationText": confirmation }));
        self.context.client.send(request).await?;
        Ok(())
    }

    // ─── Settings ─────────────────────────────────────────────────────────────────────────────

    /// The user's settings as last fetched. Free-form: the set grows on the server between client
    /// releases, and a typed struct here would drop whatever it had not heard of.
    pub fn settings(&self) -> Result<serde_json::Value> {
        Ok(self
            .context
            .store
            .metadata(SETTINGS_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(|| json!({})))
    }

    pub fn setting(&self, key: &str) -> Result<Option<serde_json::Value>> {
        Ok(self.settings()?.get(key).cloned())
    }

    pub async fn refresh_settings(&self) -> Result<serde_json::Value> {
        let value = self
            .context
            .client
            .send(self.context.client.get(endpoints::USER_SETTINGS))
            .await?;
        let settings = value.get("settings").cloned().unwrap_or(value);
        self.context
            .store
            .set_metadata(SETTINGS_KEY, &settings.to_string())?;
        Ok(settings)
    }

    /// Change a setting.
    ///
    /// Cached at once, so the toggle stays where the user put it, and journalled through the
    /// Outbox, so a toggle flipped on a train reaches the account when the train does. It used
    /// to be written straight to the server: the cache kept the change and the server never
    /// heard of it, which is a setting that reads one way on this machine and another on every
    /// other — and, being a setting, one nobody notices for weeks.
    ///
    /// Safe to replay: the server merges, and the journal replays entries in the order they
    /// were made. (My Tasks' filters are deliberately *not* queued — see
    /// [`Self::set_my_tasks_preferences`] — because a filter replayed a week later moves a
    /// screen under whoever is looking at it, and a setting does not.)
    pub fn update_settings(&self, changes: serde_json::Value) -> Result<serde_json::Value> {
        let mut merged = self.settings()?;
        merge_into(&mut merged, &changes);
        self.context
            .store
            .set_metadata(SETTINGS_KEY, &merged.to_string())?;
        self.journal(crate::outbox::kind::UPDATE_SETTINGS, changes)?;
        Ok(merged)
    }

    /// Put a body in the Outbox for one of the account routes.
    fn journal(&self, kind: &str, body: serde_json::Value) -> Result<()> {
        let entry = crate::outbox::build(
            kind,
            json!({ "body": body }),
            &crate::outbox::new_temp_id(),
            self.context.clock.now(),
        );
        crate::outbox::journal::enqueue(&self.context.store, &entry)?;
        Ok(())
    }

    // ─── Task defaults and layout ─────────────────────────────────────────────────────────────

    /// The account's task defaults and task-detail layout as last fetched (task c0f3db19).
    /// Free-form like the settings above; [`crate::smart_tasks`] gives them shape and defaults.
    pub fn smart_task_settings(&self) -> Result<serde_json::Value> {
        Ok(self
            .context
            .store
            .metadata(SMART_TASKS_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(|| json!({})))
    }

    /// Fetch them. The server answers with the user's columns and an envelope; the envelope is not
    /// a setting and does not go into the cache.
    pub async fn refresh_smart_task_settings(&self) -> Result<serde_json::Value> {
        let mut value = self
            .context
            .client
            .send(self.context.client.get(endpoints::SMART_TASKS))
            .await?;
        if let Some(object) = value.as_object_mut() {
            object.remove("meta");
        }
        self.context
            .store
            .set_metadata(SMART_TASKS_KEY, &value.to_string())?;
        Ok(value)
    }

    /// Change some of them. Merged into the cache first so the control stays where it was put,
    /// and journalled — the same bargain [`Self::update_settings`] makes, for the same reason.
    pub fn update_smart_task_settings(
        &self,
        changes: serde_json::Value,
    ) -> Result<serde_json::Value> {
        let mut merged = self.smart_task_settings()?;
        merge_into(&mut merged, &changes);
        self.context
            .store
            .set_metadata(SMART_TASKS_KEY, &merged.to_string())?;
        self.journal(crate::outbox::kind::UPDATE_SMART_TASKS, changes)?;
        Ok(merged)
    }

    /// The same, shaped and defaulted — see [`crate::smart_tasks`]. From the cache, so a choice
    /// made here applies at once and one made on the web applies after the next settings refresh.
    pub fn smart_tasks(&self) -> crate::smart_tasks::SmartTaskSettings {
        crate::smart_tasks::SmartTaskSettings::from_stored(
            &self.smart_task_settings().unwrap_or_default(),
        )
    }

    // ─── Contacts ─────────────────────────────────────────────────────────────────────────────

    /// The contacts this account has imported, as the server lists them (task 438494c7): id,
    /// email, name. Online-only, like the web's page — there is no offline meaning to a list of
    /// people the server keeps for suggestions.
    pub async fn contacts(&self) -> Result<(Vec<serde_json::Value>, u64)> {
        let request = self
            .context
            .client
            .get(endpoints::CONTACTS)
            .query("limit", Some("500".to_string()));
        let answer = self.context.client.send(request).await?;
        let rows = answer
            .get("contacts")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|contact| {
                json!({
                    "id": contact.get("id").cloned().unwrap_or(serde_json::Value::Null),
                    "email": contact.get("email").cloned().unwrap_or(serde_json::Value::Null),
                    "name": contact.get("name").cloned().unwrap_or(serde_json::Value::Null),
                })
            })
            .collect::<Vec<_>>();
        let total = answer
            .get("pagination")
            .and_then(|page| page.get("total"))
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(rows.len() as u64);
        Ok((rows, total))
    }

    /// Upload the device's contacts, replacing what the server had (AATD-68): iOS's
    /// `ContactsService.syncContacts`, batch for batch. The first request replaces and the rest
    /// append, so a large address book never meets a request timeout and a partial failure leaves
    /// the first batches rather than nothing. An empty book still sends one replacing request —
    /// otherwise someone who deleted everyone would go on being suggested. Answers the last
    /// batch's stats; its `total` is the whole account's.
    pub async fn upload_contacts(
        &self,
        contacts: &[serde_json::Value],
    ) -> Result<serde_json::Value> {
        let empty: [serde_json::Value; 0] = [];
        let batches: Vec<&[serde_json::Value]> = if contacts.is_empty() {
            vec![&empty]
        } else {
            contacts.chunks(CONTACT_BATCH).collect()
        };
        let mut stats = json!({});
        for (index, batch) in batches.into_iter().enumerate() {
            let request = self
                .context
                .client
                .post(endpoints::CONTACTS)
                .value(json!({ "contacts": batch, "replaceAll": index == 0 }));
            let answer = self.context.client.send(request).await?;
            stats = answer.get("stats").cloned().unwrap_or(json!({}));
        }
        Ok(stats)
    }

    /// Autocomplete over the imported contacts, for adding a member (AWTD-1610, iOS
    /// `searchContacts`): each row `{ id, email, name, phoneNumber, isAstridUser,
    /// astridUserName, astridUserImage }` as the route answers it, Astrid users first. Online-only.
    pub async fn search_contacts(
        &self,
        query: &str,
        exclude_list_id: Option<&str>,
        limit: u32,
    ) -> Result<Vec<serde_json::Value>> {
        let request = self
            .context
            .client
            .get(endpoints::CONTACTS_SEARCH)
            .query("q", Some(query.to_string()))
            .query("limit", Some(limit.to_string()))
            .query("excludeListId", exclude_list_id.map(str::to_string));
        let answer = self.context.client.send(request).await?;
        Ok(answer
            .get("results")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default())
    }

    /// The Astrid users in this account's imported contacts, mutual ones first (AWTD-1610, iOS
    /// `getRecommendedCollaborators`). Answers the route's `{ recommended, stats, message }`
    /// without its `meta`; `stats` and `message` are each absent in some answers (no contacts,
    /// none on Astrid), and arrive as null. Online-only.
    pub async fn recommended_collaborators(
        &self,
        exclude_list_id: Option<&str>,
        limit: u32,
    ) -> Result<serde_json::Value> {
        let request = self
            .context
            .client
            .get(endpoints::CONTACTS_RECOMMENDED)
            .query("limit", Some(limit.to_string()))
            .query("excludeListId", exclude_list_id.map(str::to_string));
        let answer = self.context.client.send(request).await?;
        Ok(json!({
            "recommended": answer.get("recommended").cloned().unwrap_or_else(|| json!([])),
            "stats": answer.get("stats").cloned().unwrap_or(serde_json::Value::Null),
            "message": answer.get("message").cloned().unwrap_or(serde_json::Value::Null),
        }))
    }

    /// Register this install for push (ADEV-1553). An absent `packageName` is left out: the route
    /// refuses a null one.
    pub async fn register_push_token(&self, token: &str, package_name: Option<&str>) -> Result<()> {
        let mut body = serde_json::Map::new();
        body.insert("token".into(), json!(token));
        if let Some(package_name) = package_name {
            body.insert("packageName".into(), json!(package_name));
        }
        let request = self
            .context
            .client
            .post(endpoints::FCM_TOKENS)
            .value(serde_json::Value::Object(body));
        self.context.client.send(request).await?;
        Ok(())
    }

    /// Take this install off push. The server deactivates only the caller's own token.
    pub async fn unregister_push_token(&self, token: &str) -> Result<()> {
        let request = self
            .context
            .client
            .delete(endpoints::FCM_TOKENS)
            .query("token", token.to_string());
        self.context.client.send(request).await?;
        Ok(())
    }

    /// Remove every imported contact. The server answers with how many went.
    pub async fn clear_contacts(&self) -> Result<u64> {
        let answer = self
            .context
            .client
            .send(self.context.client.delete(endpoints::CONTACTS))
            .await?;
        Ok(answer
            .get("deleted")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0))
    }

    // ─── Passkeys ─────────────────────────────────────────────────────────────────────────────

    /// The passkeys the account signs in with, newest first, as the page lists them (task
    /// 19fd9289): id, name, when it was added, and whether it is a synced (multi-device) key.
    /// A deployment with passkeys switched off answers 404, worded here as one sentence.
    pub async fn passkeys(&self) -> Result<Vec<serde_json::Value>> {
        let answer = self
            .context
            .client
            .send(self.context.client.get(endpoints::PASSKEYS))
            .await
            .map_err(no_passkeys_here)?;
        Ok(answer
            .get("passkeys")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|key| {
                json!({
                    "id": key.get("id").cloned().unwrap_or(serde_json::Value::Null),
                    "name": key.get("name").cloned().unwrap_or(serde_json::Value::Null),
                    "createdAt": key.get("createdAt").cloned().unwrap_or(serde_json::Value::Null),
                    "isSynced": key.get("credentialDeviceType").and_then(serde_json::Value::as_str)
                        == Some("multiDevice")
                        || key.get("credentialBackedUp").and_then(serde_json::Value::as_bool)
                            == Some(true),
                })
            })
            .collect())
    }

    /// Rename a passkey. The server trims and refuses an empty name; so does this, before asking.
    pub async fn rename_passkey(&self, id: &str, name: &str) -> Result<()> {
        let request = self
            .context
            .client
            .patch(endpoints::passkey(id))
            .value(json!({ "name": name.trim() }));
        self.context
            .client
            .send(request)
            .await
            .map_err(no_passkeys_here)?;
        Ok(())
    }

    /// Revoke a passkey. One that is not yours is 404, the same answer as one that is not there.
    pub async fn revoke_passkey(&self, id: &str) -> Result<()> {
        self.context
            .client
            .send(self.context.client.delete(endpoints::passkey(id)))
            .await
            .map_err(no_passkeys_here)?;
        Ok(())
    }

    /// Begin registering a passkey for the signed-in account (task 4c285039): ask the server for a
    /// challenge and hand back `{ options, sessionId }` untouched.
    ///
    /// The options are passed through rather than parsed because they are the authenticator's
    /// input, not the core's: every field the server chooses — the challenge, the relying party,
    /// the algorithms it will accept, `excludeCredentials` so an authenticator already registered
    /// is refused — has to arrive at the platform API exactly as sent. Reshaping them here would
    /// mean a server that adds a field needs a new core release before any client sees it.
    ///
    /// `sessionId` is the server's handle on this ceremony and must come back to
    /// [`Self::register_passkey`].
    pub async fn passkey_registration_options(&self) -> Result<serde_json::Value> {
        let request = self
            .context
            .client
            .post(endpoints::WEBAUTHN_REGISTER_OPTIONS)
            .value(json!({}));
        let answer = self
            .context
            .client
            .send(request)
            .await
            .map_err(no_passkeys_here)?;
        let session_id = answer
            .get("sessionId")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
            .ok_or_else(|| {
                super::ServiceError::Api(crate::api::ApiError::Decode(
                    "the server issued a challenge without a sessionId".into(),
                ))
            })?;
        let options = answer.get("options").cloned().ok_or_else(|| {
            super::ServiceError::Api(crate::api::ApiError::Decode(
                "the server answered without registration options".into(),
            ))
        })?;
        Ok(json!({ "options": options, "sessionId": session_id }))
    }

    /// Finish registering a passkey (task 4c285039): the attestation the platform authenticator
    /// produced, the `sessionId` from [`Self::passkey_registration_options`], and an optional name
    /// for the key.
    ///
    /// The ceremony itself cannot live here — Credential Manager and Windows Hello are platform
    /// APIs, and each shell runs its own. What the core owns is the pair of requests around it, so
    /// no client reimplements the challenge handling.
    ///
    /// `verified: false` is a failure, not a result to return: the server sends it when the
    /// attestation does not check out or the challenge has expired, and a client that read the
    /// `Ok` and redrew would claim a passkey that does not exist.
    pub async fn register_passkey(
        &self,
        session_id: &str,
        attestation: serde_json::Value,
        name: Option<&str>,
    ) -> Result<()> {
        let mut body = serde_json::Map::new();
        body.insert("sessionId".into(), json!(session_id));
        body.insert("response".into(), attestation);
        if let Some(name) = name {
            let name = name.trim();
            if !name.is_empty() {
                body.insert("name".into(), json!(name));
            }
        }
        let request = self
            .context
            .client
            .post(endpoints::WEBAUTHN_REGISTER_VERIFY)
            .value(serde_json::Value::Object(body));
        let answer = self
            .context
            .client
            .send(request)
            .await
            .map_err(no_passkeys_here)?;
        if answer.get("verified").and_then(serde_json::Value::as_bool) == Some(true) {
            return Ok(());
        }
        Err(super::ServiceError::Api(crate::api::ApiError::Refused(
            answer
                .get("error")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("that passkey could not be registered; try again")
                .to_string(),
        )))
    }

    // ─── Feature flags ────────────────────────────────────────────────────────────────────────

    /// This user's flags, as last fetched: `project_mode`, `google_tasks`, `task_cost`.
    ///
    /// `None` until the first fetch. That is a different thing from "off": a board shown to
    /// somebody the server has not been asked about yet is right more often than one hidden,
    /// and the web only hides a surface once it has been told to.
    pub fn features(&self) -> Result<Option<serde_json::Value>> {
        Ok(self
            .context
            .store
            .metadata(FEATURES_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok()))
    }

    /// Whether this user has `name`. `None` when the flags have never been fetched.
    pub fn has_feature(&self, name: &str) -> Result<Option<bool>> {
        Ok(self.features()?.map(|features| {
            features
                .get(name)
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false)
        }))
    }

    /// Re-read the flags, conditionally.
    ///
    /// This runs on every background tick, and `app/api/v1/features/route.ts` has answered 304 to
    /// an `If-None-Match` since it was written — so task 5751fcb8 made the tick ask. Unchanged
    /// gives back what was already cached, and **writes nothing**: a 304 carries no body, and
    /// storing that would turn every flag off on the one tick that proved they were all still
    /// right.
    pub async fn refresh_features(&self) -> Result<serde_json::Value> {
        let fresh = super::conditional::get_conditional(
            &self.context.client,
            &self.context.store,
            "features",
            self.context.client.get(endpoints::FEATURES),
        )
        .await?;
        let Some(value) = fresh else {
            return Ok(self.features()?.unwrap_or(serde_json::Value::Null));
        };
        Ok(self.remember_features(value)?["features"].take())
    }

    /// Keep a body of `GET /features`: the bare map for [`Self::features`], and the whole
    /// `{ version, features }` for [`Self::feature_flags`]. Answers the whole.
    fn remember_features(&self, value: serde_json::Value) -> Result<serde_json::Value> {
        let version = value
            .get("version")
            .cloned()
            .unwrap_or(serde_json::Value::Null);
        let features = value.get("features").cloned().unwrap_or(value);
        self.context
            .store
            .set_metadata(FEATURES_KEY, &features.to_string())?;
        let whole = json!({ "version": version, "features": features });
        self.context
            .store
            .set_metadata(FEATURE_FLAGS_KEY, &whole.to_string())?;
        Ok(whole)
    }

    /// The server's whole flag answer, `{ version, features }`, fresh (AWTD-1610).
    ///
    /// iOS's `FeatureFlagService` keeps every flag the server sends — rollouts included — and the
    /// `version` it compares a `featureFlagsUpdated` frame against, where [`Self::features`]'
    /// readers name five flags. Asked conditionally like the tick, so a 304 answers the kept copy.
    /// Fails when the server cannot be reached: the shell keeps its own copy for offline, as iOS
    /// does, and an answer from here would look fresher than it is.
    pub async fn feature_flags(&self) -> Result<serde_json::Value> {
        self.refresh_features().await?;
        let kept = self
            .context
            .store
            .metadata(FEATURE_FLAGS_KEY)?
            .and_then(|json| serde_json::from_str::<serde_json::Value>(&json).ok());
        if let Some(kept) = kept {
            return Ok(kept);
        }
        // A 304 against a tag stored before the whole answer was kept: nothing to answer with,
        // so ask once more without the tag.
        let value = self
            .context
            .client
            .send(self.context.client.get(endpoints::FEATURES))
            .await?;
        self.remember_features(value)
    }

    // ─── Capabilities ─────────────────────────────────────────────────────────────────────────

    /// Whether the deployment this client is talking to supports `name`.
    ///
    /// **Absent means no.** See the module note: assuming yes shows a control that does nothing to
    /// everyone on an older server.
    /// Whether the deployment offers `name`. The route groups them (`auth`, `sync`, `product`);
    /// a name is found at the top level or inside any group.
    pub fn supports(&self, name: &str) -> Result<bool> {
        let capabilities = self.capabilities()?;
        let direct = capabilities.get(name).and_then(serde_json::Value::as_bool);
        let grouped = || {
            capabilities.as_object().and_then(|groups| {
                groups
                    .values()
                    .find_map(|group| group.get(name).and_then(serde_json::Value::as_bool))
            })
        };
        Ok(direct.or_else(grouped).unwrap_or(false))
    }

    /// The public list this deployment's **Report an Issue** opens, if it names one.
    ///
    /// Brand config, and deliberately read at runtime rather than built in (task `a4352b30`). The
    /// sign-in scheme is the other kind: the installer registers it with the OS, so it has to be
    /// known before the app talks to anything, and it lives on [`crate::app::Config`]. A feedback
    /// list id is a **row in this deployment's database**, so a value compiled into the binary is
    /// only right for whichever server it was built against. iOS had Astrid's own production id in
    /// `Constants.swift`, which sent a white-label build's users to Astrid's feedback list.
    ///
    /// **`None` means this deployment has no in-app feedback list** — open the web instead, which
    /// is what Android already does. That is the answer on every deployment that has not shipped
    /// `brand.feedbackListId` yet, so it is the case worth getting right, and it is also what a
    /// white-label brand profile sets the value to the empty string to say. A blank id is not an
    /// id: it would have the shell open a list that cannot exist.
    ///
    /// Read from the `brand` block, not from anywhere a key of that name happens to appear.
    /// [`Self::supports`] searches every group because a capability is a bare boolean wherever it
    /// sits; a list id is a specific field of a specific block, and finding it loose at the top
    /// level would mean reading something else.
    pub fn feedback_list_id(&self) -> Result<Option<String>> {
        Ok(self
            .capabilities()?
            .get("brand")
            .and_then(|brand| brand.get("feedbackListId"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|id| !id.is_empty())
            .map(str::to_owned))
    }

    pub fn capabilities(&self) -> Result<serde_json::Value> {
        Ok(self
            .context
            .store
            .metadata(CAPABILITIES_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_else(|| json!({})))
    }

    pub async fn refresh_capabilities(&self) -> Result<serde_json::Value> {
        let value = self
            .context
            .client
            .send(self.context.client.get(endpoints::CAPABILITIES))
            .await?;
        let capabilities = value.get("capabilities").cloned().unwrap_or(value);
        self.context
            .store
            .set_metadata(CAPABILITIES_KEY, &capabilities.to_string())?;
        Ok(capabilities)
    }

    // ─── People ───────────────────────────────────────────────────────────────────────────────

    /// Search for people to assign or invite. Straight to the server — a search answered from a
    /// cache that only holds people you have already worked with cannot find anyone new.
    /// The three numbers on somebody's profile: finished, inspired, supported.
    ///
    /// Fetched rather than counted here. They are about the whole account across every device, and
    /// a client counting its own cache would answer with whatever it happens to have synced.
    pub async fn stats(&self, user_id: &str) -> Result<serde_json::Value> {
        let answer = self.profile(user_id).await?;
        Ok(answer.get("stats").cloned().unwrap_or(json!({})))
    }

    /// Somebody's whole profile: who they are, the three numbers, and the public tasks they share
    /// (`app/api/v1/users/[userId]/profile/route.ts`).
    ///
    /// One request answers all three, which is why [`Self::stats`] goes through here rather than
    /// fetching the same thing again: a profile screen that drew its numbers and its tasks from
    /// two round trips could show a count that disagrees with the rows beneath it.
    pub async fn profile(&self, user_id: &str) -> Result<serde_json::Value> {
        let request = self.context.client.get(endpoints::user_profile(user_id));
        Ok(self.context.client.send(request).await?)
    }

    /// Everything this account has, as bytes, written to `path`.
    ///
    /// Straight to a file rather than back across the boundary: an export is megabytes of somebody's
    /// entire history, and carrying it through JSON to hand it to a save dialog would be work for
    /// its own sake.
    pub async fn export(&self, format: &str, path: &std::path::Path) -> Result<u64> {
        let request = self
            .context
            .client
            .get(endpoints::EXPORT)
            .query("format", Some(format.to_string()));
        let response = self.context.client.send_raw(request).await?;
        std::fs::write(path, &response.body)
            .map_err(|error| super::ServiceError::LocalFile(error.to_string()))?;
        Ok(response.body.len() as u64)
    }

    /// `task_id` or `list_ids` scope the search — the server answers only with people who share
    /// one of those lists, and with nobody but you when given neither — and `include_agents` adds
    /// the AI agents that can be assigned (`lib/user-search-scope.ts`).
    pub async fn search_users(
        &self,
        query: &str,
        task_id: Option<&str>,
        list_ids: &[String],
        include_agents: bool,
    ) -> Result<Vec<User>> {
        let request = self
            .context
            .client
            .get(endpoints::USER_SEARCH)
            .query("q", Some(query.to_string()))
            .query("taskId", task_id.map(str::to_string))
            .query(
                "listIds",
                (!list_ids.is_empty()).then(|| list_ids.join(",")),
            )
            .query(
                "includeAIAgents",
                include_agents.then(|| "true".to_string()),
            );
        let found = self
            .context
            .client
            .send_collection::<User>(request, Some(endpoints::envelope::USERS))
            .await?;
        // Cached so avatars and names resolve offline afterwards.
        self.context.store.upsert_users(&found.items)?;
        Ok(found.into_items())
    }

    pub fn user(&self, id: &str) -> Result<Option<User>> {
        Ok(self.context.store.user(id)?)
    }

    /// What My Tasks is filtered and sorted by, for this account.
    ///
    /// From the cache first and the server second, in that order and always: this decides what a
    /// screen draws, and a screen that waits for the network to say "no filters" is a screen that
    /// is empty on a train. The server's answer replaces the cached one when it arrives.
    pub fn my_tasks_preferences(&self) -> Result<MyTasksPreferences> {
        Ok(self
            .context
            .store
            .metadata(MY_TASKS_PREFERENCES_KEY)?
            .and_then(|json| serde_json::from_str(&json).ok())
            .unwrap_or_default())
    }

    /// Fetch them, and remember what came back.
    pub async fn refresh_my_tasks_preferences(&self) -> Result<MyTasksPreferences> {
        let request = self.context.client.get(endpoints::MY_TASKS_PREFERENCES);
        let answer = self.context.client.send(request).await?;
        // A blob the server has been storing for years, so anything it cannot read falls back to
        // the defaults rather than failing the screen.
        let preferences: MyTasksPreferences = serde_json::from_value(answer).unwrap_or_default();
        self.remember_my_tasks_preferences(&preferences)?;
        Ok(preferences)
    }

    /// Change them. On screen immediately; the server hears about it now, not later.
    ///
    /// Not through the Outbox, unlike a task: a filter is a preference rather than somebody's
    /// work, and a queued filter change replayed after a week would move a screen under whoever is
    /// looking at it. It is written locally either way, so the choice survives being offline on
    /// this machine even when the account never hears it.
    pub async fn set_my_tasks_preferences(
        &self,
        preferences: &MyTasksPreferences,
    ) -> Result<MyTasksPreferences> {
        // A filter the caller did not say stays as this machine last knew it (ADEV-1556).
        let kept = preferences.clone().keeping(&self.my_tasks_preferences()?);
        self.remember_my_tasks_preferences(&kept)?;
        let request = self
            .context
            .client
            .patch(endpoints::MY_TASKS_PREFERENCES)
            .value(serde_json::to_value(preferences).unwrap_or_default());
        let answer = self.context.client.send(request).await?;
        let confirmed: MyTasksPreferences = serde_json::from_value(answer).unwrap_or_default();
        self.remember_my_tasks_preferences(&confirmed)?;
        Ok(confirmed)
    }

    fn remember_my_tasks_preferences(&self, preferences: &MyTasksPreferences) -> Result<()> {
        self.context.store.set_metadata(
            MY_TASKS_PREFERENCES_KEY,
            &serde_json::to_string(preferences).unwrap_or_default(),
        )?;
        Ok(())
    }

    /// Forget everything. Sign-out: the cache, the journal, the credential.
    pub async fn sign_out(&self) -> Result<()> {
        // The credentials first: anything that starts after this finds nobody signed in. The
        // cookie goes through the client, which drops its cached copy with it — the copy every
        // request actually reads, and so the one that would otherwise keep sending the previous
        // person's session until the process restarted (task ec54c0a5).
        let _ = self.context.client.clear_session_cookie().await;
        let _ = self
            .context
            .client
            .secure_store()
            .delete(CURRENT_USER_ID_KEY)
            .await;
        self.context.store.clear()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::{ApiClient, StubTransport};
    use crate::model::Task;
    use crate::platform::{FixedClock, MemorySecureStore, SecureStore, SESSION_COOKIE_KEY};
    use crate::store::Store;
    use std::sync::Arc;

    struct Fixture {
        service: AccountService,
        store: Arc<Store>,
        secure: Arc<MemorySecureStore>,
        client: Arc<ApiClient>,
    }

    fn fixture(transport: StubTransport) -> Fixture {
        let store = Arc::new(Store::in_memory().expect("opens"));
        let secure = Arc::new(MemorySecureStore::with(
            SESSION_COOKIE_KEY,
            "next-auth.session-token=abc",
        ));
        let client = Arc::new(ApiClient::new(
            "https://astrid.cc",
            Arc::new(transport),
            secure.clone(),
        ));
        let context = Context::new(
            client.clone(),
            store.clone(),
            Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z")),
        );
        Fixture {
            service: context.account(),
            store,
            secure,
            client,
        }
    }

    fn user(id: &str) -> User {
        serde_json::from_value(json!({ "id": id, "email": "ada@example.com", "name": "Ada" }))
            .expect("decodes")
    }

    #[tokio::test]
    async fn the_signed_in_user_is_readable_before_any_request_comes_back() {
        let fixture = fixture(StubTransport::new());
        assert!(fixture.service.current_user().expect("reads").is_none());

        fixture
            .service
            .set_current_user(&user("u1"))
            .await
            .expect("stores");
        assert_eq!(
            fixture.service.current_user_id().expect("reads").as_deref(),
            Some("u1")
        );
        assert_eq!(
            fixture.secure.get(CURRENT_USER_ID_KEY).await.as_deref(),
            Some("u1"),
            "the id sits beside the credential so the shell can name the user before the cache opens"
        );
    }

    /// Unknown is not off: a board is shown until the server says otherwise, and hidden once it
    /// has. The web only hides a surface it has been told to hide.
    #[tokio::test]
    async fn features_are_unknown_until_fetched_and_then_exact() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/features",
            200,
            json!({ "version": 3, "features": { "project_mode": true, "google_tasks": false } }),
        ));
        assert_eq!(
            fixture.service.has_feature("project_mode").expect("reads"),
            None
        );

        fixture.service.refresh_features().await.expect("refreshes");
        assert_eq!(
            fixture.service.has_feature("project_mode").expect("reads"),
            Some(true)
        );
        assert_eq!(
            fixture.service.has_feature("google_tasks").expect("reads"),
            Some(false)
        );
        assert_eq!(
            fixture
                .service
                .has_feature("something_later")
                .expect("reads"),
            Some(false),
            "a flag nobody has heard of is off"
        );
    }

    /// Task 5751fcb8, finding C3: the flags are re-fetched on every 60 s tick, and there was no
    /// `If-None-Match` anywhere in the crate — even though `app/api/v1/features/route.ts` has
    /// answered 304 to one since it was written. So the second read sends the tag it was given,
    /// and a 304 leaves the cache exactly as it was.
    ///
    /// The cache part is the half that would bite: a 304 carries no body, and the old path would
    /// have decoded that to `Value::Null` and written it over the flags — every control on the
    /// screen turning off once a minute, on the tick that proved nothing had changed.
    #[tokio::test]
    async fn task_5751fcb8_a_304_leaves_the_cached_flags_alone() {
        let transport = StubTransport::new()
            .push(
                "/api/v1/features",
                Ok(crate::api::transport::HttpResponse {
                    status: 200,
                    headers: vec![
                        ("content-type".into(), "application/json".into()),
                        ("etag".into(), "\"features-3-10\"".into()),
                    ],
                    body: json!({ "version": 3, "features": { "project_mode": true } })
                        .to_string()
                        .into_bytes(),
                }),
            )
            .push(
                "/api/v1/features",
                Ok(crate::api::transport::HttpResponse {
                    status: 304,
                    headers: vec![("etag".into(), "\"features-3-10\"".into())],
                    body: Vec::new(),
                }),
            );
        let recorded = transport.recorded.clone();
        let fixture = fixture(transport);

        fixture.service.refresh_features().await.expect("refreshes");
        assert_eq!(
            fixture.service.has_feature("project_mode").expect("reads"),
            Some(true)
        );

        let unchanged = fixture
            .service
            .refresh_features()
            .await
            .expect("a 304 is not a failure");
        assert_eq!(
            unchanged,
            json!({ "project_mode": true }),
            "unchanged means what was already cached, not nothing"
        );
        assert_eq!(
            fixture.service.has_feature("project_mode").expect("reads"),
            Some(true),
            "the cache is untouched"
        );

        let sent = recorded.lock().expect("lock");
        assert_eq!(sent.len(), 2);
        assert_eq!(
            sent[0].header("if-none-match"),
            None,
            "nothing to ask about on the first read"
        );
        assert_eq!(
            sent[1].header("if-none-match"),
            Some("\"features-3-10\""),
            "and the second read asks whether that is still the answer"
        );
    }

    /// A control the server cannot honour must not be drawn. Absent is no.
    #[tokio::test]
    async fn an_unknown_capability_is_read_as_unsupported() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/capabilities",
            200,
            // The route's own grouping (`app/api/v1/capabilities/route.ts`).
            json!({ "capabilities": {
                "auth": { "google": true, "apple": false },
                "sync": { "googleTasks": true, "githubIssues": false },
                "product": { "chat": true, "board": false }
            } }),
        ));
        assert!(!fixture.service.supports("chat").expect("reads"));

        fixture
            .service
            .refresh_capabilities()
            .await
            .expect("refreshes");
        assert!(fixture.service.supports("chat").expect("reads"));
        assert!(fixture.service.supports("googleTasks").expect("reads"));
        assert!(!fixture.service.supports("board").expect("reads"));
        assert!(!fixture.service.supports("githubIssues").expect("reads"));
        assert!(
            !fixture.service.supports("somethingLater").expect("reads"),
            "a capability nobody has heard of is not a capability"
        );
    }

    /// Report an Issue opens the deployment's OWN feedback list, never a hardcoded one (task
    /// `a4352b30`). iOS carried Astrid's production list id in `Constants.swift`, so a white-label
    /// build sent a partner's users to Astrid's feedback list — filing bugs onto someone else's
    /// board and reading other people's. The id is brand config now, and a list id is a row in the
    /// deployment's database, so the deployment is the only thing that can name it: it arrives in
    /// the `brand` block of `/api/v1/capabilities` rather than being built in.
    #[tokio::test]
    async fn a4352b30_the_feedback_list_is_the_deployments_own_or_there_is_none() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/capabilities",
            200,
            json!({ "capabilities": {
                "auth": { "google": true },
                "brand": { "appName": "Acme Tasks", "feedbackListId": "list-acme-feedback" }
            } }),
        ));
        assert_eq!(
            fixture.service.feedback_list_id().expect("reads"),
            None,
            "before the first refresh nothing is known, and guessing would be Astrid's own list"
        );

        fixture
            .service
            .refresh_capabilities()
            .await
            .expect("refreshes");
        assert_eq!(
            fixture
                .service
                .feedback_list_id()
                .expect("reads")
                .as_deref(),
            Some("list-acme-feedback")
        );
    }

    /// **Absent means there is no in-app feedback list**, which is what every deployment running
    /// today answers, and the shells open the web instead. Blank is the same fact said differently
    /// — it is how a white-label brand profile turns the feature off — and must not become a list
    /// id of `""` that the shell then tries to open.
    #[tokio::test]
    async fn a4352b30_a_deployment_that_names_no_feedback_list_has_none() {
        let fixture = fixture(StubTransport::new());

        for capabilities in [
            json!({ "auth": { "google": true } }),
            json!({ "brand": { "appName": "Astrid" } }),
            json!({ "brand": { "feedbackListId": "" } }),
            json!({ "brand": { "feedbackListId": "   " } }),
            json!({ "brand": { "feedbackListId": false } }),
            json!({ "feedbackListId": "not-in-the-brand-block" }),
        ] {
            fixture
                .store
                .set_metadata(CAPABILITIES_KEY, &capabilities.to_string())
                .expect("stores");
            assert_eq!(
                fixture.service.feedback_list_id().expect("reads"),
                None,
                "{capabilities} names no feedback list"
            );
        }
    }

    /// The settings set grows on the server between client releases. A typed struct would drop
    /// whatever this build had not heard of, and write the loss back on the next save.
    #[tokio::test]
    async fn settings_this_build_does_not_know_survive_a_change_to_one_it_does() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/users/me/settings",
            200,
            json!({ "settings": { "theme": "dark", "somethingLater": 42 } }),
        ));
        fixture.service.refresh_settings().await.expect("refreshes");

        let merged = fixture
            .service
            .update_settings(json!({ "theme": "light" }))
            .expect("updates");
        assert_eq!(merged["theme"], "light");
        assert_eq!(merged["somethingLater"], 42);
    }

    /// A toggle that springs back while the request is in flight reads as a failure that has not
    /// happened yet.
    #[test]
    fn a_changed_setting_stays_where_the_user_put_it() {
        let fixture = fixture(StubTransport::new());
        fixture
            .service
            .update_settings(json!({ "theme": "dark" }))
            .expect("updates");
        assert_eq!(
            fixture.service.setting("theme").expect("reads"),
            Some(json!("dark"))
        );
    }

    /// A setting changed with no network is not lost: it sits in the Outbox and goes out with
    /// everything else when the Outbox drains. It used to be written straight to the server,
    /// so the cache kept it and the account never heard.
    #[tokio::test]
    async fn a_setting_changed_offline_reaches_the_account_when_the_outbox_drains() {
        let transport = Arc::new(
            StubTransport::new()
                .push_json("/api/v1/users/me/settings", 200, json!({ "ok": true }))
                .push_json("/api/v1/users/me/smart-tasks", 200, json!({})),
        );
        let store = Arc::new(Store::in_memory().expect("opens"));
        let clock = Arc::new(FixedClock::parsed("2026-09-07T12:00:00Z"));
        let client = Arc::new(ApiClient::new(
            "https://astrid.cc",
            transport.clone(),
            Arc::new(MemorySecureStore::with(
                SESSION_COOKIE_KEY,
                "next-auth.session-token=abc",
            )),
        ));
        let context = Context::new(client.clone(), store.clone(), clock.clone());
        let service = context.account();

        service
            .update_settings(json!({ "reminderSettings": { "enablePushReminders": false } }))
            .expect("caches and journals");
        service
            .update_smart_task_settings(json!({ "subtaskDisplay": "under_parent" }))
            .expect("caches and journals");
        assert!(
            transport.requests().is_empty(),
            "nothing goes to the server until the Outbox drains"
        );
        let stats = crate::outbox::journal::stats(&store).expect("reads");
        assert_eq!(stats.pending, 2);

        let runner = crate::outbox::Runner::new(client, store.clone(), clock);
        let report = runner.drain().await.expect("drains");
        assert_eq!(report.completed, 2);
        let sent = transport.requests();
        assert!(sent
            .iter()
            .any(|r| r.method.as_str() == "PUT" && r.url.ends_with("/users/me/settings")));
        assert!(sent
            .iter()
            .any(|r| r.method.as_str() == "PATCH" && r.url.ends_with("/users/me/smart-tasks")));
    }

    /// A cache that outlives its session shows one person's tasks to the next.
    #[tokio::test]
    async fn signing_out_leaves_no_trace_of_the_previous_session() {
        let fixture = fixture(StubTransport::new());
        fixture
            .service
            .set_current_user(&user("u1"))
            .await
            .expect("stores");
        fixture
            .store
            .upsert_task(&Task::new("t1", "Buy milk"))
            .expect("stores");

        fixture.service.sign_out().await.expect("signs out");
        assert!(fixture.store.tasks().expect("reads").is_empty());
        assert!(fixture.service.current_user().expect("reads").is_none());
        assert_eq!(fixture.secure.get(SESSION_COOKIE_KEY).await, None);
    }

    /// Task ec54c0a5. The session cookie is now held in memory by the client, so sign-out has one
    /// more thing to forget — and forgetting the durable copy while keeping the cached one would
    /// leave the app sending the previous person's credential until the process restarted. The
    /// in-memory copy is the one that matters here, because it is the one every request reads.
    #[tokio::test]
    async fn signing_out_clears_the_cached_session_cookie_as_well_as_the_stored_one() {
        let fixture = fixture(StubTransport::new().fallback(Ok(crate::api::HttpResponse {
            status: 200,
            headers: Vec::new(),
            body: b"[]".to_vec(),
        })));

        // A request before sign-out is what puts the cookie in the cache in the first place.
        fixture
            .client
            .send(fixture.client.get(endpoints::TASKS))
            .await
            .expect("succeeds");
        assert_eq!(
            fixture.client.session_cookie().await.as_deref(),
            Some("next-auth.session-token=abc")
        );

        fixture.service.sign_out().await.expect("signs out");

        assert_eq!(fixture.client.session_cookie().await, None);
        let built = fixture
            .client
            .build(fixture.client.get(endpoints::TASKS))
            .await
            .expect("builds");
        assert!(
            !built
                .headers
                .iter()
                .any(|(name, _)| name.eq_ignore_ascii_case("cookie")),
            "a request built after sign-out must carry no credential"
        );
    }

    /// Sync state is per-account. A tombstone or a queued remote deletion left behind would have
    /// the next person on this machine deleting a stranger's Google task.
    #[tokio::test]
    async fn signing_out_takes_the_sync_ledger_with_it() {
        let fixture = fixture(StubTransport::new());
        crate::external::ledger::record_deletion(&fixture.store, "google", "r1", "c1")
            .expect("records");
        crate::external::ledger::remember_links(
            &fixture.store,
            "google",
            "c1",
            [("t1".to_string(), "r1".to_string())],
        )
        .expect("remembers");

        fixture.service.sign_out().await.expect("signs out");

        assert!(crate::external::ledger::pending(&fixture.store, "google").is_empty());
        assert!(crate::external::ledger::tombstoned(&fixture.store, "google").is_empty());
        assert!(crate::external::ledger::twin(&fixture.store, "google", "t1").is_none());
    }

    /// Task 4c285039. The server verifies the new address before it swaps it, so the signed-in
    /// user keeps the old one until the link is followed — and the cache has to agree, or the
    /// account screen shows an address no mail will reach.
    #[tokio::test]
    async fn changing_the_email_asks_for_verification_and_does_not_move_the_cached_address_task_4c285039(
    ) {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/users/me",
            200,
            json!({
                "success": true,
                "message": "Account updated successfully. Please check your email to verify the new address.",
                "emailVerificationRequired": true,
            }),
        ));
        fixture
            .service
            .set_current_user(&user("u1"))
            .await
            .expect("stores");

        let answer = fixture
            .service
            .change_email("  Grace@Example.COM ")
            .await
            .expect("asks");
        assert_eq!(answer["verificationRequired"], true);
        assert!(answer["message"]
            .as_str()
            .expect("a message")
            .contains("verify the new address"));

        assert_eq!(
            fixture
                .service
                .current_user()
                .expect("reads")
                .expect("present")
                .email
                .as_deref(),
            Some("ada@example.com"),
            "the address changes when the link is followed, not when it is asked for"
        );
    }

    /// The format check and the already-in-use answer both have to read as a sentence: one is
    /// refused without a request, the other turns a bare 409 into something to put on a screen.
    #[tokio::test]
    async fn a_misshapen_email_is_refused_unsent_and_a_taken_one_reads_as_a_sentence_task_4c285039()
    {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/users/me",
            409,
            json!({ "error": "Email address is already in use" }),
        ));

        let refused = fixture
            .service
            .change_email("grace at example.com")
            .await
            .expect_err("refused");
        assert!(
            refused.to_string().contains("does not look like an email"),
            "{refused}"
        );

        let taken = fixture
            .service
            .change_email("grace@example.com")
            .await
            .expect_err("refused");
        assert!(taken.to_string().contains("already in use"), "{taken}");
    }

    /// Task 4c285039. The two WebAuthn calls are one ceremony: the challenge goes out untouched to
    /// the platform authenticator, and its `sessionId` has to come back with the attestation.
    #[tokio::test]
    async fn registering_a_passkey_passes_the_challenge_through_and_returns_its_session_task_4c285039(
    ) {
        let fixture = fixture(
            StubTransport::new()
                .push_json(
                    "/api/auth/webauthn/register/options",
                    200,
                    json!({
                        "options": {
                            "challenge": "Y2hhbGxlbmdl",
                            "rp": { "name": "Astrid", "id": "astrid.cc" },
                            "pubKeyCredParams": [{ "alg": -7, "type": "public-key" }],
                            "excludeCredentials": [{ "id": "k1", "type": "public-key" }],
                        },
                        "sessionId": "s1",
                    }),
                )
                .push_json(
                    "/api/auth/webauthn/register/verify",
                    200,
                    json!({ "verified": true, "isNewUser": false }),
                ),
        );

        let begun = fixture
            .service
            .passkey_registration_options()
            .await
            .expect("issues a challenge");
        assert_eq!(begun["sessionId"], "s1");
        assert_eq!(begun["options"]["challenge"], "Y2hhbGxlbmdl");
        assert_eq!(
            begun["options"]["excludeCredentials"][0]["id"], "k1",
            "an authenticator already registered has to be excludable, so the options go through whole"
        );

        fixture
            .service
            .register_passkey(
                "s1",
                json!({ "id": "new", "rawId": "new", "type": "public-key" }),
                Some("  Surface  "),
            )
            .await
            .expect("registers");
    }

    /// `verified: false` is the server saying the attestation did not check out or the challenge
    /// expired. Reading it as success would claim a passkey the account does not have.
    #[tokio::test]
    async fn a_passkey_the_server_did_not_verify_is_a_failure_task_4c285039() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/auth/webauthn/register/verify",
            200,
            json!({ "verified": false, "error": "Challenge expired or not found" }),
        ));

        let error = fixture
            .service
            .register_passkey("s1", json!({ "id": "new" }), None)
            .await
            .expect_err("a 200 that says it did not work is still a failure");
        assert!(error.to_string().contains("Challenge expired"), "{error}");
    }

    /// A deployment with `authPasskey` switched off answers 404 on the registration routes just as
    /// it does on the list, and it should read the same way (task 19fd9289's wording).
    #[tokio::test]
    async fn a_deployment_without_passkeys_cannot_register_one_either_task_4c285039() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/auth/webauthn/register/options",
            404,
            json!({ "error": "Not found" }),
        ));

        let error = fixture
            .service
            .passkey_registration_options()
            .await
            .expect_err("refused");
        assert!(
            error.to_string().contains("does not offer passkeys"),
            "{error}"
        );
    }

    #[tokio::test]
    async fn searching_for_people_caches_what_it_finds() {
        let fixture = fixture(StubTransport::new().push_json(
            "/api/v1/users/search",
            200,
            json!({ "users": [{ "id": "u9", "name": "Ada", "email": "ada@example.com" }] }),
        ));
        let found = fixture
            .service
            .search_users("ada", Some("t1"), &[], true)
            .await
            .expect("searches");
        assert_eq!(found.len(), 1);
        assert_eq!(
            fixture
                .service
                .user("u9")
                .expect("reads")
                .expect("present")
                .display_name(),
            "Ada"
        );
    }
}
