use super::installed::labels;
use super::preview::{describe, group, keywords};
use super::*;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
struct Fake(Arc<Mutex<Vec<String>>>);
impl System for Fake {
    fn locale(&self) -> Result<Vec<String>, String> {
        Ok(self.0.lock().unwrap().clone())
    }
    fn installed(&self) -> Result<Vec<(String, String)>, String> {
        Ok(["C", "en_US.UTF-8", "zh_CN.UTF-8", "de_DE.UTF-8"]
            .map(|id| (id.to_owned(), id.to_owned()))
            .to_vec())
    }
}

/// Applies assignments the way localed does: merged, with `LANG` duplicates dropped.
fn localed(fake: &Fake, values: &[String]) {
    let mut state = fake.0.lock().unwrap();
    for value in values {
        let key = value.split_once('=').unwrap().0;
        state.retain(|old| old.split_once('=').unwrap().0 != key);
        state.push(value.clone());
    }
    let lang = state
        .iter()
        .find_map(|v| v.strip_prefix("LANG="))
        .unwrap()
        .to_owned();
    state.retain(|v| v.starts_with("LANG=") || v.split_once('=').unwrap().1 != lang);
}

fn setup(values: &[&str]) -> (tempfile::TempDir, Fake, Language<Fake>) {
    let dir = tempfile::tempdir().unwrap();
    let fake = Fake(Arc::new(Mutex::new(
        values.iter().map(|v| v.to_string()).collect(),
    )));
    let language = Language::new(fake.clone(), dir.path().join("language.toml"));
    (dir, fake, language)
}

fn set(language: &mut Language<Fake>, fake: &Fake, id: &str, value: &str) -> Result<Value, String> {
    let values = language.plan(id, &json!(value).to_string())?;
    localed(fake, &values);
    language.finish(Ok(()))
}

#[test]
fn first_use_adopts_the_system_and_equal_categories_follow_lang() {
    let (dir, _, mut language) = setup(&[
        "LANG=en_US.utf8",
        "LC_TIME=zh_CN.UTF-8",
        "LC_NUMERIC=en_US.UTF-8",
        "LC_CTYPE=C",
    ]);
    language.refresh().unwrap();
    let state = language.state();
    assert_eq!(state["options"][DISPLAY], "en_US.UTF-8");
    assert_eq!(state["options"][FORMAT], Value::Null);
    assert_eq!(state["formats"]["LC_TIME"], "zh_CN.UTF-8");
    assert_eq!(state["formats"]["LC_NUMERIC"], "");
    assert_eq!(state["conflict"], false);
    assert!(!dir.path().join("language.toml").exists());
    language.manage().unwrap();
    assert!(dir.path().join("language.toml").exists());
    // Detection failures leave the feature uninitialized.
    let (dir, _, mut unset) = setup(&["LC_TIME=C"]);
    assert!(unset.refresh().unwrap_err().contains("LANG"));
    assert!(!dir.path().join("language.toml").exists());
    let (_, _, mut missing) = setup(&["LANG=fr_FR.UTF-8"]);
    assert!(missing.refresh().unwrap_err().contains("installed"));
}

#[test]
fn changes_write_every_category_and_keep_other_variables() {
    let (_, fake, mut language) = setup(&["LANG=en_US.UTF-8", "LC_CTYPE=C"]);
    language.refresh().unwrap();
    let state = set(&mut language, &fake, FORMAT, "de_DE.UTF-8").unwrap();
    assert_eq!(state["options"][FORMAT], "de_DE.UTF-8");
    assert!(
        fake.0
            .lock()
            .unwrap()
            .contains(&"LC_PAPER=de_DE.UTF-8".into())
    );
    let state = set(&mut language, &fake, DISPLAY, "zh_CN.utf8").unwrap();
    assert_eq!(state["options"][DISPLAY], "zh_CN.UTF-8");
    assert_eq!(state["options"][FORMAT], "de_DE.UTF-8");
    // A format equal to the display language follows it.
    let state = set(&mut language, &fake, FORMAT, "zh_CN.UTF-8").unwrap();
    assert_eq!(state["options"][FORMAT], "");
    set(&mut language, &fake, FORMAT, "").unwrap();
    assert_eq!(
        *fake.0.lock().unwrap(),
        vec!["LC_CTYPE=C".to_owned(), "LANG=zh_CN.UTF-8".to_owned()]
    );
    for bad in ["fr_FR.UTF-8", "", "en_US.UTF-8; rm"] {
        if bad.is_empty() {
            assert!(language.plan(DISPLAY, "\"\"").is_err());
        } else {
            assert!(
                language
                    .plan(FORMAT, &json!(bad).to_string())
                    .unwrap_err()
                    .starts_with("InvalidArgument:")
            );
        }
    }
    assert!(language.plan(FORMAT, "7").is_err());
    assert!(language.plan("language.other", "\"C\"").is_err());
}

#[test]
fn failures_stay_visible_and_keep_the_saved_values() {
    let (_, fake, mut language) = setup(&["LANG=en_US.UTF-8"]);
    language.refresh().unwrap();
    language.plan(DISPLAY, "\"de_DE.UTF-8\"").unwrap();
    let error = language.finish(Err("Not authorized".into())).unwrap_err();
    assert_eq!(error, "Not authorized");
    assert_eq!(language.state()["error"], "Not authorized");
    assert_eq!(language.state()["options"][DISPLAY], "en_US.UTF-8");
    language.refresh().unwrap();
    assert_eq!(language.state()["error"], "Not authorized");
    // localed accepting the call but reporting something else is a failure.
    language.plan(DISPLAY, "\"de_DE.UTF-8\"").unwrap();
    assert!(language.finish(Ok(())).unwrap_err().contains("readback"));
    assert_eq!(language.state()["saved"][DISPLAY], "en_US.UTF-8");
    assert!(fake.0.lock().unwrap().contains(&"LANG=en_US.UTF-8".into()));
}

#[test]
fn managed_refresh_adopts_valid_language_and_formats() {
    let (dir, fake, mut language) = setup(&["LANG=en_US.UTF-8", "LC_CTYPE=C"]);
    language.manage().unwrap();
    localed(
        &fake,
        &["LANG=de_DE.UTF-8".into(), "LC_TIME=zh_CN.UTF-8".into()],
    );
    language.refresh().unwrap();
    let state = language.state();
    assert_eq!(state["conflicts"], json!([]));
    assert_eq!(state["saved"][DISPLAY], "de_DE.UTF-8");
    assert_eq!(state["saved_formats"]["LC_TIME"], "zh_CN.UTF-8");
    assert_eq!(state["saved_formats"]["LC_NUMERIC"], "");
    assert_eq!(
        *fake.0.lock().unwrap(),
        ["LC_CTYPE=C", "LANG=de_DE.UTF-8", "LC_TIME=zh_CN.UTF-8"]
    );
    let path = dir.path().join("language.toml");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(saved.contains("de_DE.UTF-8"));
    assert!(saved.contains("zh_CN.UTF-8"));
    localed(&fake, &["LC_TIME=unavailable".into()]);
    assert!(language.refresh().is_err());
    assert_eq!(language.state()["saved_formats"]["LC_TIME"], "zh_CN.UTF-8");
    assert_eq!(fs::read_to_string(&path).unwrap(), saved);
}

#[test]
fn explicit_resolve_can_restore_the_snapshot_before_refresh_adopts_a_change() {
    let (_, fake, mut language) = setup(&["LANG=en_US.UTF-8"]);
    language.manage().unwrap();
    localed(&fake, &["LANG=de_DE.UTF-8".into()]);
    let values = language.resolve("settings").unwrap().unwrap();
    assert_eq!(values[0], "LANG=en_US.UTF-8");
    assert_eq!(values[1], "LC_TIME=en_US.UTF-8");
    localed(&fake, &values);
    assert_eq!(language.finish(Ok(())).unwrap()["conflict"], false);
    assert_eq!(*fake.0.lock().unwrap(), vec!["LANG=en_US.UTF-8".to_owned()]);
    localed(&fake, &["LANG=de_DE.UTF-8".into()]);
    assert_eq!(language.resolve("system").unwrap(), None);
    language.refresh().unwrap();
    assert_eq!(language.state()["saved"][DISPLAY], "de_DE.UTF-8");
    assert_eq!(language.state()["conflict"], false);
    assert!(language.resolve("other").is_err());
}

#[test]
fn failed_adoption_keeps_the_previous_saved_locale_and_retries() {
    use std::os::unix::fs::PermissionsExt;

    let (dir, fake, mut language) = setup(&["LANG=en_US.UTF-8"]);
    language.manage().unwrap();
    let path = dir.path().join("language.toml");
    let saved = fs::read(&path).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    localed(&fake, &["LANG=de_DE.UTF-8".into()]);

    assert!(language.refresh().unwrap_err().contains("read-only"));
    assert_eq!(language.state()["saved"][DISPLAY], "en_US.UTF-8");
    assert_eq!(language.state()["system"][DISPLAY], "de_DE.UTF-8");
    assert_eq!(fs::read(&path).unwrap(), saved);

    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
    language.refresh().unwrap();
    assert_eq!(language.state()["saved"][DISPLAY], "de_DE.UTF-8");
    assert_eq!(language.state()["error"], Value::Null);
}

#[test]
fn saved_files_are_validated() {
    let (dir, _, mut language) = setup(&["LANG=en_US.UTF-8"]);
    fs::write(
        dir.path().join("language.toml"),
        "language = \"fr_FR.UTF-8\"\n[formats]\nLC_TIME = \"\"\n",
    )
    .unwrap();
    assert!(language.refresh().is_err());
    assert_eq!(language.state()["options"], Value::Null);
}

#[test]
fn privileged_writes_accept_only_lang_and_format_categories() {
    for values in [
        vec!["LANG=C".to_owned()],
        vec!["LC_ALL=C".to_owned(); 6],
        vec!["LANG=nope".to_owned(); 6],
    ] {
        assert!(write_locale(&values).is_err());
    }
}

#[test]
fn privileged_writes_send_the_installed_spelling() {
    let installed = vec![("en_US.UTF-8".to_owned(), String::new())];
    let values: Vec<String> = std::iter::once("LANG")
        .chain(CATEGORIES)
        .map(|key| format!("{key}=EN_us.utf-8"))
        .collect();
    let checked = checked_assignments(&values, &installed).unwrap();
    assert_eq!(checked[0], "LANG=en_US.UTF-8");
    assert!(checked.iter().all(|v| v.ends_with("=en_US.UTF-8")));
}

#[test]
fn numbers_and_currency_follow_locale_keywords() {
    assert_eq!(group("1234567", ",", "3"), "1,234,567");
    assert_eq!(group("1234567", ",", "3;2"), "12,34,567");
    assert_eq!(group("1234567", "", "3"), "1234567");
    assert_eq!(group("1234567", ".", "-1"), "1234567");
    assert_eq!(group("123", ",", "3"), "123");
    let de = keywords(
        "decimal_point=\",\"\nthousands_sep=\".\"\ngrouping=3;3\ncurrency_symbol=\"€\"\n\
         mon_decimal_point=\",\"\nmon_thousands_sep=\".\"\nmon_grouping=3;3\nfrac_digits=2\n\
         p_cs_precedes=0\np_sep_by_space=1\nmeasurement=1\nheight=297\nwidth=210\n",
    );
    let value = describe(&de);
    assert_eq!(value["number"], "1.234.567,89");
    assert_eq!(value["currency"], "1.234,56 €");
    assert_eq!(value["paper"], "A4");
    assert_eq!(value["measurement"], "Metric");
    let c = keywords(
        "decimal_point=\".\"\nthousands_sep=\"\"\ngrouping=-1\ncurrency_symbol=\"\"\n\
         int_curr_symbol=\"\"\nfrac_digits=-1\np_cs_precedes=-1\nmeasurement=2\nheight=279\nwidth=216\n",
    );
    let value = describe(&c);
    assert_eq!(value["number"], "1234567.89");
    assert_eq!(value["currency"], "1234.56");
    assert_eq!(value["paper"], "US Letter");
    assert_eq!(value["measurement"], "US customary");
}

#[test]
fn locale_labels_name_language_territory_and_differences() {
    let labels = labels(
        "locale: en_US.utf8      archive: /usr/lib/locale/locale-archive\n---\n\
         title | English locale for the USA\n language | American English\nterritory | United States\n codeset | UTF-8\n\n\
         locale: sr_RS.utf8@latin archive: x\n---\n language | Serbian\nterritory | Serbia\n codeset | UTF-8\n\n\
         locale: de_DE@euro archive: x\n---\n language | German\nterritory | Germany\n codeset | ISO-8859-15\n\n\
         locale: C.utf8 directory: x\n---\n title | C locale\n codeset | UTF-8\n",
    );
    assert_eq!(labels["en_US.utf8"], "American English (United States)");
    assert_eq!(labels["sr_RS.utf8@latin"], "Serbian (Serbia, latin)");
    assert_eq!(labels["de_DE@euro"], "German (Germany, euro, ISO-8859-15)");
    assert_eq!(labels["C.utf8"], "Untranslated (C.UTF-8)");
    assert_eq!(canonical_id("sr_RS.utf8@latin"), "sr_RS.UTF-8@latin");
}

#[test]
fn previews_use_the_real_locale() {
    let value = preview("C").unwrap();
    assert_eq!(value["date"], "03/14/26");
    assert_eq!(value["time"], "15:09:00");
    assert_eq!(value["weekday"], "Saturday");
    assert_eq!(value["number"], "1234567.89");
    assert!(preview("fr_FR.nope").is_err());
    if installed()
        .unwrap()
        .iter()
        .any(|(id, _)| id == "en_US.UTF-8")
    {
        let value = preview("en_US.UTF-8").unwrap();
        assert_eq!(value["currency"], "$1,234.56");
        assert_eq!(value["paper"], "US Letter");
    }
}
