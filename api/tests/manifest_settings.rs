use api::manifest::{PluginManifest, PluginSettingKind};

#[test]
fn manifest_settings_accept_string_bool_and_number_defaults() {
    let manifest: PluginManifest = serde_json::from_str(
        r#"{
            "id": "demo",
            "name": "Demo",
            "version": "1.0.0",
            "schema_version": 1,
            "abi_version": 1,
            "login_url": "https://example.test/login",
            "settings": [
                {"id": "enabled", "title": "Enabled", "kind": "toggle", "default": true},
                {"id": "quality", "title": "Quality", "kind": "select", "default": "1080", "options": [
                    {"id": "1080", "title": "1080p"},
                    {"id": "720", "title": "720p"}
                ]},
                {"id": "timeout", "title": "Timeout", "kind": "stepper", "default": 15, "min": 5, "max": 60, "step": 5},
                {"id": "ratio", "title": "Ratio", "kind": "stepper", "default": 1.5}
            ]
        }"#,
    )
    .expect("manifest should deserialize");

    manifest.validate().expect("manifest should validate");
    assert_eq!(
        manifest.login_url.as_deref(),
        Some("https://example.test/login")
    );
    assert_eq!(manifest.settings.len(), 4);
    assert_eq!(manifest.settings[0].default.as_deref(), Some("true"));
    assert_eq!(manifest.settings[1].default.as_deref(), Some("1080"));
    assert_eq!(manifest.settings[2].default.as_deref(), Some("15"));
    assert_eq!(manifest.settings[3].default.as_deref(), Some("1.5"));
    assert_eq!(
        manifest.settings[0].kind,
        PluginSettingKind::Toggle
    );
    assert_eq!(manifest.settings[0].default_value(), "true");
}

#[test]
fn manifest_settings_validation_rejects_bad_declarations() {
    let duplicate: PluginManifest = serde_json::from_str(
        r#"{
            "id": "demo",
            "name": "Demo",
            "version": "1.0.0",
            "settings": [
                {"id": "token", "title": "Token"},
                {"id": "token", "title": "Token again"}
            ]
        }"#,
    )
    .expect("manifest should deserialize");
    assert!(duplicate.validate().unwrap_err().contains("duplicate"));

    let empty_select: PluginManifest = serde_json::from_str(
        r#"{
            "id": "demo",
            "name": "Demo",
            "version": "1.0.0",
            "settings": [{"id": "mode", "title": "Mode", "kind": "select"}]
        }"#,
    )
    .expect("manifest should deserialize");
    assert!(empty_select.validate().unwrap_err().contains("no options"));
}
