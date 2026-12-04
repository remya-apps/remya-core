//! User-owned LocalSearch index roots. Core edits only the selected GSettings list.
use crate::{invalid, payload};
use gio::{glib, prelude::*};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::Path;

pub const ID: &str = "search-index";
pub const FOLDERS: &str = "search-index.folders";
pub const ADD: &str = "search-index.add-folder";
pub const REMOVE: &str = "search-index.remove-folder";
pub const IDS: &[&str] = &[FOLDERS, ADD, REMOVE];

const SCHEMA: &str = "org.freedesktop.Tracker3.Miner.Files";
const SINGLE: &str = "index-single-directories";
const RECURSIVE: &str = "index-recursive-directories";
const MISSING: &str = "LocalSearch is unavailable. Install LocalSearch to manage indexed folders.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddFolder {
    path: String,
    recursive: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RemoveFolder {
    entry: String,
    recursive: bool,
}

fn open() -> Option<gio::Settings> {
    gio::SettingsSchemaSource::default()?
        .lookup(SCHEMA, true)
        .filter(|schema| schema.has_key(SINGLE) && schema.has_key(RECURSIVE))
        .map(|schema| gio::Settings::new_full(&schema, None::<&gio::SettingsBackend>, None))
}

fn folder_path(entry: &str) -> Option<String> {
    let path = match entry {
        "&DESKTOP" => glib::user_special_dir(glib::UserDirectory::Desktop),
        "&DOCUMENTS" => glib::user_special_dir(glib::UserDirectory::Documents),
        "&DOWNLOAD" => glib::user_special_dir(glib::UserDirectory::Downloads),
        "&MUSIC" => glib::user_special_dir(glib::UserDirectory::Music),
        "&PICTURES" => glib::user_special_dir(glib::UserDirectory::Pictures),
        "&PUBLIC_SHARE" => glib::user_special_dir(glib::UserDirectory::PublicShare),
        "&TEMPLATES" => glib::user_special_dir(glib::UserDirectory::Templates),
        "&VIDEOS" => glib::user_special_dir(glib::UserDirectory::Videos),
        "$HOME" => Some(glib::home_dir()),
        entry if Path::new(entry).is_absolute() => Some(entry.into()),
        _ => None,
    }?;
    gio::File::for_path(path)
        .path()?
        .into_os_string()
        .into_string()
        .ok()
}

pub fn get(key: &str) -> Value {
    let state = match open() {
        Some(settings) => read(&settings),
        None => json!({"available":false,"error":MISSING,"folders":[],
            "can_add_single":false,"can_add_recursive":false}),
    };
    if key == ID {
        return state;
    }
    json!({
        "id":key,
        "availability":if state["available"] == true { "available" } else { "unavailable" },
        "reason":state["error"].as_str().unwrap_or("Uses the LocalSearch index configuration."),
        "value":if key == FOLDERS { state["folders"].clone() } else { Value::Null },
    })
}

pub fn set(id: &str, value: &str) -> Result<Value, String> {
    match id {
        ADD | REMOVE => change(
            &open().ok_or_else(|| format!("Unavailable:{MISSING}"))?,
            id,
            value,
        ),
        _ => Err("ReadOnly:Indexed folders can be changed with Add folder or Remove folder".into()),
    }
}

fn read(settings: &gio::Settings) -> Value {
    let mut folders = Vec::new();
    for (key, recursive) in [(RECURSIVE, true), (SINGLE, false)] {
        let writable = settings.is_writable(key);
        let mut seen = std::collections::HashSet::new();
        let entries = settings.strv(key);
        for entry in entries.iter().map(|entry| entry.as_str()) {
            if seen.insert(entry) {
                folders.push(json!({"entry":entry,"path":folder_path(entry),"recursive":recursive,"writable":writable}));
            }
        }
    }
    json!({"available":true,"error":null,"folders":folders,
        "can_add_single":settings.is_writable(SINGLE),"can_add_recursive":settings.is_writable(RECURSIVE)})
}

fn change(settings: &gio::Settings, id: &str, value: &str) -> Result<Value, String> {
    let (entry, recursive) = if id == ADD {
        let AddFolder { path, recursive } = payload(value)?;
        if path.len() > 4096 || path.contains('\0') || !Path::new(&path).is_absolute() {
            return Err(invalid("Choose an absolute local folder path"));
        }
        let path = folder_path(&path).ok_or_else(|| invalid("Invalid folder path"))?;
        if !Path::new(&path).is_dir() {
            return Err(invalid("The folder does not exist or cannot be accessed"));
        }
        if [SINGLE, RECURSIVE].into_iter().any(|key| {
            settings
                .strv(key)
                .iter()
                .any(|entry| folder_path(entry).as_deref() == Some(path.as_str()))
        }) {
            return Err(invalid("The folder is already configured for indexing"));
        }
        (path, recursive)
    } else {
        let RemoveFolder { entry, recursive } = payload(value)?;
        (entry, recursive)
    };
    let key = if recursive { RECURSIVE } else { SINGLE };
    let current = settings.strv(key);
    let mut next: Vec<&str> = current.iter().map(|item| item.as_str()).collect();
    if id == ADD {
        next.push(&entry);
    } else {
        next.retain(|item| *item != entry);
        if next.len() == current.len() {
            return Err(invalid("That indexed folder has already been removed"));
        }
    }
    if !settings.is_writable(key) {
        return Err("ReadOnly:LocalSearch indexing settings are read-only".into());
    }
    settings
        .set_strv(key, next.as_slice())
        .map_err(|_| "LocalSearch refused the folder change".to_owned())?;
    gio::Settings::sync();
    if !settings.strv(key).iter().map(|item| item.as_str()).eq(next) {
        return Err("LocalSearch folder configuration changed during the write".into());
    }
    Ok(read(settings))
}
