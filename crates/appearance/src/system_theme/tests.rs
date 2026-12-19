use super::*;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

#[test]
fn desktop_theme_becomes_managed_only_on_explicit_application() {
    let root = tempfile::tempdir().unwrap();
    let context = context(root.path());
    let path = root.path().join("remya/system/appearance.toml");
    let mut theme = DesktopTheme::new(path.clone());
    theme.read(&context).unwrap();
    assert_eq!(theme.state()["saved"], Value::Null);
    assert!(!path.exists());

    let state = theme.apply_with(&context, SystemThemeMode::Dark).unwrap();
    assert_eq!(state["saved"], "dark");
    assert_eq!(state["system"], "dark");
    let mut reopened = DesktopTheme::new(path.clone());
    reopened.read(&context).unwrap();
    assert_eq!(reopened.state()["saved"], "dark");
    assert_eq!(reopened.state()["system"], "dark");

    for invalid in ["", "unknown = true"] {
        fs::write(&path, invalid).unwrap();
        assert!(theme.apply_with(&context, SystemThemeMode::Light).is_err());
        assert_eq!(
            read_context(&context).unwrap().0.mode,
            Some(SystemThemeMode::Dark)
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), invalid);
    }
}

#[test]
fn managed_theme_adopts_explicit_system_mode_without_changing_toolkits() {
    let root = tempfile::tempdir().unwrap();
    let context = context(root.path());
    let path = root.path().join("appearance.toml");
    let mut theme = DesktopTheme::new(path.clone());
    let gnome = context.gnome.as_ref().unwrap();
    gnome.set_string("color-scheme", "prefer-dark").unwrap();

    theme.refresh_with(&context).unwrap();
    assert!(!path.exists());
    fs::write(&path, "mode = 'light'\n").unwrap();
    theme.refresh_with(&context).unwrap();
    assert_eq!(theme.state()["saved"], "dark");
    assert_eq!(theme.state()["conflict"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), "mode = \"dark\"\n");
    assert_eq!(gnome.string("color-scheme"), "prefer-dark");
    assert!(!root.path().join("gtk-3.0/settings.ini").exists());
    assert!(!root.path().join("remya/shared/.system-theme.lock").exists());

    // A default color scheme and a theme-name fallback do not establish a preference.
    gnome.set_string("color-scheme", "default").unwrap();
    theme.refresh_with(&context).unwrap();
    assert_eq!(theme.state()["saved"], "dark");
    assert_eq!(theme.state()["conflict"], false);
    assert_eq!(fs::read_to_string(&path).unwrap(), "mode = \"dark\"\n");

    fs::set_permissions(&path, fs::Permissions::from_mode(0o400)).unwrap();
    gnome.set_string("color-scheme", "prefer-light").unwrap();
    let error = theme.refresh_with(&context).unwrap_err();
    assert!(error.contains("read-only"));
    assert_eq!(theme.state()["saved"], "dark");
    assert_eq!(fs::read_to_string(&path).unwrap(), "mode = \"dark\"\n");
}

#[test]
fn theme_names_cannot_escape_the_theme_directory_or_inject_ini_keys() {
    for name in ["../Adwaita", "/Adwaita-dark", "..", "", "Adwaita\n[Other]"] {
        assert!(theme_variant(name, SystemThemeMode::Dark, &[]).is_none());
        assert!(theme_variant(name, SystemThemeMode::Light, &[]).is_none());
    }
}

pub(crate) fn context(config: &Path) -> Context {
    let schemas = config.join("schemas");
    fs::create_dir_all(&schemas).unwrap();
    fs::write(schemas.join("appearance.gschema.xml"), r#"<schemalist>
<schema id="org.gnome.desktop.interface" path="/org/gnome/desktop/interface/">
<key name="color-scheme" type="s"><default>'default'</default><choices><choice value="default"/><choice value="prefer-dark"/><choice value="prefer-light"/></choices></key>
<key name="gtk-theme" type="s"><default>'Adwaita'</default></key>
<key name="cursor-theme" type="s"><default>'Adwaita'</default></key>
<key name="cursor-size" type="i"><default>24</default></key>
<key name="icon-theme" type="s"><default>'Adwaita'</default></key>
<key name="text-scaling-factor" type="d"><default>1.0</default><range min="0.5" max="3.0"/></key>
</schema></schemalist>"#).unwrap();
    assert!(
        Command::new("glib-compile-schemas")
            .arg(&schemas)
            .status()
            .unwrap()
            .success()
    );
    let source = gio::SettingsSchemaSource::from_directory(&schemas, None, false).unwrap();
    let schema = source.lookup(SCHEMA, false).unwrap();
    let memory = gio::memory_settings_backend_new();
    Context {
        config: config.into(),
        themes: vec![config.join("themes")],
        gtk4: true,
        gnome: Some(gio::Settings::new_full(&schema, Some(&memory), None)),
        verify_backend: false,
        environment: Environment::default(),
    }
}

#[test]
fn applies_both_modes_to_gnome_and_modern_gtk_without_touching_other_values() {
    let directory = tempfile::tempdir().unwrap();
    let context = context(directory.path());
    for theme in ["adw-gtk3", "adw-gtk3-dark"] {
        let path = context.themes[0].join(theme).join("gtk-3.0");
        fs::create_dir_all(&path).unwrap();
        fs::write(path.join("gtk.css"), "").unwrap();
    }
    context
        .gnome
        .as_ref()
        .unwrap()
        .set_string("gtk-theme", "adw-gtk3-dark")
        .unwrap();
    for toolkit in ["gtk-3.0", "gtk-4.0"] {
        fs::create_dir_all(context.config.join(toolkit)).unwrap();
        fs::write(context.config.join(toolkit).join("settings.ini"), "# Keep\n[Settings]\ngtk-theme-name=adw-gtk3-dark\ngtk-font-name=Example 11\ngtk-application-prefer-dark-theme=1\n").unwrap();
    }
    for mode in [SystemThemeMode::Light, SystemThemeMode::Dark] {
        let state = apply_context(&context, mode, None).unwrap();
        assert_eq!(state.mode, Some(mode));
        assert_eq!(
            context.gnome.as_ref().unwrap().string("color-scheme"),
            mode.scheme()
        );
        for toolkit in ["gtk-3.0", "gtk-4.0"] {
            let text =
                fs::read_to_string(context.config.join(toolkit).join("settings.ini")).unwrap();
            assert!(text.contains("# Keep\n"));
            assert!(text.contains("gtk-font-name=Example 11"));
            assert!(text.contains(if mode == SystemThemeMode::Dark {
                "gtk-theme-name=adw-gtk3-dark"
            } else {
                "gtk-theme-name=adw-gtk3\n"
            }));
        }
        let gtk4 = fs::read_to_string(context.config.join("gtk-4.0/settings.ini")).unwrap();
        assert!(gtk4.contains(&format!("gtk-interface-color-scheme={}", mode.name())));
        assert!(!gtk4.contains("gtk-application-prefer-dark-theme"));
        assert_eq!(read_context(&context).unwrap().0.mode, Some(mode));
    }
}

#[test]
fn invalid_gtk_file_prevents_all_changes_and_unknown_theme_is_preserved() {
    let directory = tempfile::tempdir().unwrap();
    let context = context(directory.path());
    context
        .gnome
        .as_ref()
        .unwrap()
        .set_string("gtk-theme", "Custom-No-Pair")
        .unwrap();
    fs::create_dir_all(context.config.join("gtk-4.0")).unwrap();
    fs::write(context.config.join("gtk-4.0/settings.ini"), "malformed").unwrap();
    assert!(apply_context(&context, SystemThemeMode::Dark, None).is_err());
    assert_eq!(
        context.gnome.as_ref().unwrap().string("color-scheme"),
        "default"
    );
    assert!(!context.config.join("gtk-3.0/settings.ini").exists());
    fs::write(context.config.join("gtk-4.0/settings.ini"), "[Settings]\n").unwrap();
    let report = apply_context(&context, SystemThemeMode::Dark, None).unwrap();
    assert_eq!(
        context.gnome.as_ref().unwrap().string("gtk-theme"),
        "Custom-No-Pair"
    );
    assert!(
        report
            .targets
            .iter()
            .any(|target| target.name == "GTK theme variant"
                && target.status == ThemeTargetStatus::Unavailable)
    );
}

#[test]
fn absent_optional_targets_are_reported_without_installing_anything() {
    let directory = tempfile::tempdir().unwrap();
    let context = Context {
        config: directory.path().into(),
        themes: vec![],
        gtk4: false,
        gnome: None,
        verify_backend: false,
        environment: Environment::default(),
    };
    let report = apply_context(&context, SystemThemeMode::Dark, None).unwrap();
    assert_eq!(
        report
            .targets
            .iter()
            .filter(|target| target.status == ThemeTargetStatus::Unavailable)
            .count(),
        6
    );
    assert!(!context.config.join("gtk-4.0").exists());
    assert!(context.config.join("gtk-3.0/settings.ini").exists());
}
#[test]
fn commit_conflicts_restore_prior_writes_without_destroying_external_edits() {
    let directory = tempfile::tempdir().unwrap();
    let context = context(directory.path());
    let plan = prepare_context(&context, SystemThemeMode::Dark).unwrap();
    let external = context.config.join("gtk-4.0/settings.ini");
    fs::create_dir_all(external.parent().unwrap()).unwrap();
    fs::write(&external, "[Settings]\n# Changed externally\n").unwrap();
    assert!(plan.apply(&context).is_err());
    assert!(!context.config.join("gtk-3.0/settings.ini").exists());
    assert!(
        fs::read_to_string(external)
            .unwrap()
            .contains("Changed externally")
    );
    assert_eq!(
        context.gnome.as_ref().unwrap().string("color-scheme"),
        "default"
    );
}

#[test]
fn gnome_conflicts_restore_files_and_keep_external_preferences() {
    let directory = tempfile::tempdir().unwrap();
    let context = context(directory.path());
    let plan = prepare_context(&context, SystemThemeMode::Dark).unwrap();
    context
        .gnome
        .as_ref()
        .unwrap()
        .set_string("color-scheme", "prefer-light")
        .unwrap();
    assert!(
        plan.apply(&context)
            .unwrap_err()
            .contains("changed externally")
    );
    assert_eq!(
        context.gnome.as_ref().unwrap().string("color-scheme"),
        "prefer-light"
    );
    assert!(!context.config.join("gtk-3.0/settings.ini").exists());
    assert!(!context.config.join("gtk-4.0/settings.ini").exists());
}

#[test]
fn locked_gnome_values_fail_before_touching_gtk_files() {
    let directory = tempfile::tempdir().unwrap();
    let mut context = context(directory.path());
    let schema = context.gnome.as_ref().unwrap().settings_schema().unwrap();
    let locked = gio::null_settings_backend_new();
    context.gnome = Some(gio::Settings::new_full(&schema, Some(&locked), None));
    assert!(apply_context(&context, SystemThemeMode::Dark, None).is_err());
    assert!(!context.config.join("gtk-3.0/settings.ini").exists());
}

#[test]
fn update_lock_is_released_while_a_copy_is_still_open() {
    let directory = tempfile::tempdir().unwrap();
    let context = context(directory.path());
    let lock = context.lock().unwrap();
    // A forked child shares the open file in the same way until it execs.
    let _inherited = lock.0.try_clone().unwrap();
    assert!(context.lock().is_err());
    drop(lock);
    assert!(context.lock().is_ok());
}
