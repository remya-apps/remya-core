//! Core's shared Google identity and OAuth grant for desktop applications.
mod avatar;
mod calendar;
mod flow;
mod keyring;
mod tasks;

pub use avatar::AvatarSnapshot;
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use flow::Credentials;
use keyring::{Entry, Keyring};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    thread,
};

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Capabilities {
    calendar: bool,
    tasks: bool,
    profile: bool,
}

impl Capabilities {
    fn with(self, requested: Self) -> Self {
        Self {
            calendar: self.calendar || requested.calendar,
            tasks: self.tasks || requested.tasks,
            profile: self.profile || requested.profile,
        }
    }

    fn includes(self, requested: Self) -> bool {
        (!requested.calendar || self.calendar)
            && (!requested.tasks || self.tasks)
            && (!requested.profile || self.profile)
    }
}

#[derive(Deserialize, Serialize)]
struct Grant {
    client_id: String,
    subject: String,
    email: String,
    capabilities: Capabilities,
    refresh_token: String,
    #[serde(default)]
    avatar_sync: bool,
    #[serde(default)]
    calendar_readonly: bool,
}

const DISCONNECT_PENDING: &str = "Finish disconnecting the previous Google account first.";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Disconnect {
    client_id: String,
    subject: String,
    email: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    revocation_token: Option<String>,
}

#[derive(Serialize)]
pub struct Status {
    configured: bool,
    pending: bool,
    email: Option<String>,
    #[serde(rename = "accountId")]
    account_id: Option<String>,
    #[serde(flatten)]
    capabilities: Capabilities,
    #[serde(rename = "avatarSync")]
    avatar_sync: bool,
    error: Option<String>,
}

#[derive(Default)]
struct State {
    avatar: AvatarSnapshot,
    authorization: Option<Arc<AtomicBool>>,
    error: Option<String>,
}

pub struct Account {
    config: PathBuf,
    cache: PathBuf,
    keyring: Keyring,
    state: Mutex<State>,
    tasks: Mutex<Option<tasks::AccessToken>>,
    calendar: Mutex<calendar::State>,
    tasks_agent: ureq::Agent,
    tasks_fresh_agent: ureq::Agent,
    notifier: Mutex<Option<Sender<()>>>,
}

impl Account {
    pub fn new(config: PathBuf, cache: PathBuf) -> Self {
        let namespace =
            URL_SAFE_NO_PAD.encode(Sha256::digest(config.as_os_str().as_encoded_bytes()));
        Self {
            config,
            cache,
            keyring: Keyring::new(namespace),
            state: Mutex::default(),
            tasks: Mutex::default(),
            calendar: Mutex::default(),
            tasks_agent: flow::google_https(false),
            tasks_fresh_agent: flow::google_https_fresh(false),
            notifier: Mutex::default(),
        }
    }

    pub fn set_notifier(&self, notifier: Sender<()>) {
        *self.notifier.lock().unwrap() = Some(notifier);
    }

    fn notify(&self) {
        if let Some(notifier) = self.notifier.lock().unwrap().as_ref() {
            let _ = notifier.send(());
        }
    }

    fn snapshot(
        state: &State,
        credentials: Result<Option<Credentials>, String>,
        entry: Result<Option<Entry>, String>,
    ) -> Status {
        let configured = credentials.as_ref().is_ok_and(Option::is_some);
        let config_error = match (&credentials, &entry) {
            (_, Ok(Some(Entry::Disconnecting(_)))) => None,
            (Err(error), _) => Some(error.clone()),
            (Ok(Some(client)), Ok(Some(Entry::Active(grant))))
                if client.client_id != grant.client_id =>
            {
                Some(
                    "Disconnect the previous Google authorization before using the new client."
                        .into(),
                )
            }
            _ => None,
        };
        let (email, account_id, capabilities, avatar_sync, keyring_error) = match entry {
            Ok(Some(Entry::Active(grant))) => (
                Some(grant.email),
                Some(grant.subject),
                grant.capabilities,
                grant.avatar_sync,
                None,
            ),
            Ok(Some(Entry::Disconnecting(disconnect))) => (
                Some(disconnect.email),
                Some(disconnect.subject),
                Capabilities::default(),
                false,
                Some(if disconnect.revocation_token.is_some() {
                    DISCONNECT_PENDING.into()
                } else {
                    calendar::CACHE_CLEANUP_FAILED.into()
                }),
            ),
            Ok(None) => (None, None, Capabilities::default(), false, None),
            Err(error) => (None, None, Capabilities::default(), false, Some(error)),
        };
        Status {
            configured,
            pending: state.authorization.is_some(),
            email,
            account_id,
            capabilities,
            avatar_sync,
            error: config_error
                .or_else(|| state.error.clone())
                .or(keyring_error),
        }
    }

    pub fn status(&self) -> Status {
        let state = self.state.lock().unwrap();
        let credentials = Credentials::load(&self.config);
        let entry = if credentials.as_ref().is_ok_and(Option::is_none) {
            Ok(None)
        } else {
            self.keyring.load_entry()
        };
        Self::snapshot(&state, credentials, entry)
    }

    pub fn connect(self: &Arc<Self>, requested: Capabilities) -> Result<Status, String> {
        self.authorize(requested, false)
    }

    fn authorize(
        self: &Arc<Self>,
        requested: Capabilities,
        enable_avatar: bool,
    ) -> Result<Status, String> {
        let mut state = self.state.lock().unwrap();
        if state.authorization.is_some() {
            return Err("A Google authorization is already in progress.".into());
        }
        let client = Credentials::load(&self.config)?
            .ok_or("Unavailable:Google OAuth client credentials are missing.")?;
        let mut previous = match self
            .keyring
            .load_entry()
            .map_err(|error| format!("Unavailable:{error}"))?
        {
            Some(Entry::Active(grant)) => Some(grant),
            Some(Entry::Disconnecting(_)) => return Err(DISCONNECT_PENDING.into()),
            None => None,
        };
        if let Some(previous) = &previous
            && previous.client_id != client.client_id
        {
            return Err(
                "Disconnect the previous Google authorization before using the new client.".into(),
            );
        }
        if enable_avatar {
            let grant = previous
                .as_mut()
                .ok_or("Unavailable:Connect a Google account first.")?;
            if grant.capabilities.profile {
                grant.avatar_sync = true;
                self.keyring.store(grant)?;
                state.avatar.enabled = true;
                state.error = None;
                self.notify();
                return Ok(Self::snapshot(
                    &state,
                    Ok(Some(client)),
                    Ok(previous.map(Entry::Active)),
                ));
            }
        }
        let requested = previous
            .as_ref()
            .map_or(requested, |grant| grant.capabilities.with(requested));
        let account = self.clone();
        let client_for_worker = client.clone();
        let old_identity = previous
            .as_ref()
            .map(|grant| (grant.subject.clone(), grant.capabilities, grant.avatar_sync));
        let cancellation = Arc::new(AtomicBool::new(false));
        let worker_cancellation = cancellation.clone();
        thread::Builder::new()
            .name("google-oauth".into())
            .spawn(move || {
                let result = flow::authorize(client_for_worker, requested, &worker_cancellation);
                let mut tasks = account.tasks.lock().unwrap();
                let mut calendar = account.calendar.lock().unwrap();
                let mut state = account.state.lock().unwrap();
                if !state.authorization.as_ref().is_some_and(|active| Arc::ptr_eq(active, &worker_cancellation)) {
                    return;
                }
                state.error = match result.and_then(|mut grant| {
                    if let Some((subject, capabilities, avatar_sync)) = old_identity {
                        if grant.subject != subject {
                            return Err("Select the connected Google account or disconnect it before switching accounts.".into());
                        }
                        if !grant.capabilities.includes(capabilities) {
                            return Err("Google did not grant all previously enabled permissions. The existing connection was kept.".into());
                        }
                        grant.avatar_sync = avatar_sync;
                    }
                    grant.avatar_sync |= enable_avatar && grant.capabilities.profile;
                    account.keyring.store(&grant)?;
                    state.avatar.enabled = grant.avatar_sync;
                    *tasks = None;
                    calendar.invalidate_token();
                    Ok(grant)
                }) {
                    Ok(grant) => (!grant.capabilities.includes(requested))
                        .then(|| "Some Google permissions were declined.".into()),
                    Err(error) => Some(error),
                };
                state.authorization = None;
                account.notify();
            })
            .map_err(|_| "Could not start Google authorization.")?;
        state.authorization = Some(cancellation);
        state.error = None;
        self.notify();
        Ok(Self::snapshot(
            &state,
            Ok(Some(client)),
            Ok(previous.map(Entry::Active)),
        ))
    }

    pub fn cancel_authorization(&self) -> Status {
        {
            let mut state = self.state.lock().unwrap();
            if let Some(cancellation) = state.authorization.take() {
                cancellation.store(true, Ordering::Relaxed);
                self.notify();
            }
        }
        self.status()
    }

    pub fn disconnect(&self) -> Result<Status, String> {
        let mut tasks = self.tasks.try_lock().map_err(|_| tasks::BUSY.to_string())?;
        let mut calendar = self
            .calendar
            .try_lock()
            .map_err(|_| calendar::BUSY.to_string())?;
        let mut state = self.state.lock().unwrap();
        if state.authorization.is_some() {
            return Err("Wait for Google authorization to finish before disconnecting.".into());
        }
        let result = (|| {
            let mut disconnect = match self.keyring.load_entry()? {
                Some(Entry::Active(grant)) => {
                    let disconnect = Disconnect {
                        client_id: grant.client_id,
                        subject: grant.subject,
                        email: grant.email,
                        revocation_token: Some(grant.refresh_token),
                    };
                    // A restart during revocation must not restore access to the snapshot.
                    self.keyring.store(&disconnect)?;
                    disconnect
                }
                Some(Entry::Disconnecting(disconnect)) => disconnect,
                None => return Ok(()),
            };
            *tasks = None;
            calendar.clear();
            self.clear_avatar(&mut state, &disconnect.subject);
            if let Some(token) = disconnect.revocation_token.as_deref() {
                flow::revoke(token)?;
            }
            if let Err(error) =
                calendar::remove_cache(&self.cache, &disconnect.client_id, &disconnect.subject)
            {
                if disconnect.revocation_token.take().is_some() {
                    self.keyring
                        .store(&disconnect)
                        .map_err(|keyring_error| format!("{error} {keyring_error}"))?;
                }
                return Err(error);
            }
            self.keyring.clear()
        })();
        if let Err(error) = &result {
            state.error = Some(String::clone(error));
        } else {
            state.error = None;
        }
        self.notify();
        result.map(|_| Self::snapshot(&state, Credentials::load(&self.config), Ok(None)))
    }
    pub fn tasks_request(&self, raw: &str) -> Result<serde_json::Value, String> {
        let call = tasks::Call::parse(raw).map_err(|error| error.to_string())?;
        let account_id = call.account_id.clone();
        let request = call.prepare().map_err(|error| error.to_string())?;
        let mut tasks = self.tasks.try_lock().map_err(|_| tasks::BUSY.to_string())?;
        let Some(client) =
            Credentials::load(&self.config).map_err(|error| format!("Unavailable:{error}"))?
        else {
            return Err("Unavailable:Google OAuth client credentials are missing.".into());
        };
        let Some(grant) = self
            .keyring
            .load_active()
            .map_err(|error| format!("Unavailable:{error}"))?
            .filter(|grant| {
                grant.client_id == client.client_id
                    && grant.subject == account_id
                    && grant.capabilities.tasks
            })
        else {
            return Err(tasks::AUTH.to_string());
        };
        tasks::execute(
            &self.tasks_agent,
            &self.tasks_fresh_agent,
            &mut tasks,
            &client,
            &grant,
            &request,
        )
        .map_err(|error| error.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_cleanup_record_survives_restart_without_an_active_grant() {
        let cleanup = Disconnect {
            client_id: "oauth-client".into(),
            subject: "selected".into(),
            email: "selected@example.test".into(),
            revocation_token: None,
        };
        let bytes = serde_json::to_vec(&cleanup).unwrap();
        assert!(serde_json::from_slice::<Grant>(&bytes).is_err());
        let entry = serde_json::from_slice(&bytes).unwrap();
        let status = Account::snapshot(&State::default(), Ok(None), Ok(Some(entry)));
        assert_eq!(status.account_id.as_deref(), Some("selected"));
        assert!(!status.capabilities.calendar && !status.capabilities.tasks && !status.avatar_sync);
        assert_eq!(
            status.error.as_deref(),
            Some(calendar::CACHE_CLEANUP_FAILED)
        );
    }
}
