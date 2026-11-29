use crate::return_error;
use gio::glib::{
    self,
    variant::{Handle, ToVariant},
};
use gio::prelude::AppInfoExt;
use gio::prelude::UnixFDListExtManual;
use serde_json::{Value, json};
use std::{os::fd::OwnedFd, sync::Mutex};

pub const LIST: &str = "passkeys.6e953913";
pub const DELETE: &str = "passkeys.53d248e4";
pub const METHOD: &str = "PasskeyCredentials";
pub const OPEN_PROVIDER: &str = "passkeys.open-provider";
const CHROME: &str = "google-chrome";
const CHROME_SETTINGS: &str = "chrome://password-manager/settings";

fn chrome() -> Option<gio::DesktopAppInfo> {
    gio::DesktopAppInfo::new("google-chrome.desktop")
}

pub fn open_provider(input: &str) -> Result<Value, String> {
    if serde_json::from_str::<String>(input).ok().as_deref() != Some(CHROME) {
        return Err("InvalidArgument:Unknown passkey provider.".into());
    }
    chrome()
        .ok_or("Unavailable:Google Chrome is not installed.")?
        .launch_uris(&[CHROME_SETTINGS], gio::AppLaunchContext::NONE)
        .map_err(|error| format!("OperationFailed:{error}"))?;
    Ok(json!({"opened":CHROME}))
}

pub fn state() -> Value {
    let mut state = match remya_passkeys::devices() {
        Ok(devices) => json!({"available":true,"reason":null,"devices":devices}),
        Err(reason) => json!({
            "available":false,
            "reason":reason.trim_start_matches("Unavailable:"),
            "devices":[]
        }),
    };
    state["providers"] = if chrome().is_some() {
        json!([{"id":CHROME,"name":"Google Password Manager"}])
    } else {
        json!([])
    };
    state
}

fn credentials(
    (operation, device, id): (String, String, String),
    fd: OwnedFd,
) -> Result<Value, String> {
    static ACCESS: Mutex<()> = Mutex::new(());
    let _access = ACCESS
        .try_lock()
        .map_err(|_| "Unavailable:Another security key operation is running.")?;
    let pin = remya_passkeys::Pin::read(fd)?;
    let rows = match operation.as_str() {
        "list" => remya_passkeys::list(&device, &pin),
        "delete" => remya_passkeys::delete(&device, &id, &pin),
        _ => unreachable!(),
    }?;
    Ok(json!({"credentials": rows}))
}

pub fn dispatch(args: &glib::Variant, invocation: gio::DBusMethodInvocation) {
    let parsed =
        args.get::<(Handle, String, String, String)>()
            .filter(|(_, operation, device, id)| {
                !device.is_empty()
                    && device.len() <= 256
                    && id.len() <= 256
                    && matches!(
                        (operation.as_str(), id.is_empty()),
                        ("list", true) | ("delete", false)
                    )
            });
    let Some((Handle(index), operation, device, id)) = parsed else {
        return_error(
            invocation,
            "InvalidArgument:Invalid security key operation.",
        );
        return;
    };
    let Some(fd) = invocation
        .message()
        .unix_fd_list()
        .and_then(|fds| fds.get(index).ok())
    else {
        return_error(
            invocation,
            "InvalidArgument:An anonymous PIN pipe is required.",
        );
        return;
    };
    glib::MainContext::default().spawn_local(async move {
        match gio::spawn_blocking(move || credentials((operation, device, id), fd)).await {
            Ok(Ok(value)) => invocation.return_value(Some(&(value.to_string(),).to_variant())),
            Ok(Err(error)) => return_error(invocation, &error),
            Err(_) => return_error(invocation, "OperationFailed:Security key operation failed."),
        }
    });
}
