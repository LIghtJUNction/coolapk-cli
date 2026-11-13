use crate::{config::Config, login::adb_output};
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD_NO_PAD};
use serde::Deserialize;

#[derive(Deserialize)]
struct Preferences {
    #[serde(rename = "string", default)]
    entries: Vec<Entry>,
}
#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "@name")]
    name: String,
    #[serde(rename = "$text", default)]
    value: String,
}
fn preference(xml: &str, key: &str) -> Result<String> {
    let prefs: Preferences = quick_xml::de::from_str(xml)?;
    prefs
        .entries
        .into_iter()
        .find(|entry| entry.name == key && !entry.value.is_empty())
        .map(|entry| entry.value)
        .with_context(|| format!("Android preferences missing {key}"))
}
fn encode(fields: [&str; 9]) -> Result<String> {
    anyhow::ensure!(
        fields
            .iter()
            .all(|field| !field.contains([';', '\r', '\n'])),
        "device field contains a delimiter"
    );
    Ok(STANDARD_NO_PAD
        .encode(fields.join("; "))
        .chars()
        .rev()
        .collect())
}
pub fn import_adb(config: &mut Config) -> Result<()> {
    let prefs = adb_output(&[
        "shell",
        "su",
        "-c",
        "cat /data/data/com.coolapk.market/shared_prefs/coolapk_preferences_v7.xml",
    ])?;
    let oaid_prefs = adb_output(&[
        "shell",
        "su",
        "-c",
        "cat /data/data/com.coolapk.market/shared_prefs/umeng_sp_oaid.xml",
    ])?;
    let did = preference(&prefs, "SHUZILM_DID")?;
    let oaid = preference(&oaid_prefs, "key_umeng_sp_oaid")?;
    let property = |name| -> Result<String> {
        let value = adb_output(&["shell", "getprop", name])?.trim().to_owned();
        anyhow::ensure!(
            !value.is_empty() && !value.contains(['\r', '\n']),
            "invalid Android property {name}"
        );
        Ok(value)
    };
    let manufacturer = property("ro.product.manufacturer")?;
    let brand = property("ro.product.brand")?;
    let model = property("ro.product.model")?;
    let build = property("ro.build.id")?;
    let android = property("ro.build.version.release")?;
    let sdk = property("ro.build.version.sdk")?;
    let package = adb_output(&["shell", "dumpsys", "package", "com.coolapk.market"])?;
    let code_re = regex::Regex::new(r"versionCode=(\d+)")?;
    let version_re = regex::Regex::new(r"versionName=([^\s]+)")?;
    let code: u64 = code_re
        .captures(&package)
        .context("Coolapk version code unavailable")?[1]
        .parse()?;
    let version = version_re
        .captures(&package)
        .context("Coolapk version unavailable")?[1]
        .to_owned();
    anyhow::ensure!(
        config.version_code == 0 || config.version_code == code,
        "APK auth version differs from phone; run auth --extract with the phone's current APK and version parameters"
    );
    let device = encode([
        &did,
        "",
        "",
        "",
        &manufacturer,
        &brand,
        &model,
        &build,
        &oaid,
    ])?;
    let ua = format!(
        "Dalvik/2.1.0 (Linux; U; Android {android}; {model} Build/{build}) (#Build; {manufacturer}; {model}; {build}; {android}) +CoolMarket/{version}-{code}-universal"
    );
    // Validate header compatibility before changing the in-memory configuration.
    let _: reqwest::header::HeaderValue = ua.parse()?;
    config.device = device;
    config.sdk_int = sdk;
    config.user_agent = ua;
    config.version_code = code;
    config.app_version = version;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn device_encoding_round_trips_all_nine_fields() {
        let fields = [
            "DU-test",
            "",
            "",
            "",
            "OnePlus",
            "OnePlus",
            "PHK110",
            "TEST.1",
            "oaid-test",
        ];
        let encoded = encode(fields).unwrap();
        let bytes = STANDARD_NO_PAD
            .decode(encoded.chars().rev().collect::<String>())
            .unwrap();
        assert_eq!(String::from_utf8(bytes).unwrap(), fields.join("; "));
        assert!(!encoded.contains('='));
        assert!(encode(["bad;id", "", "", "", "a", "b", "c", "d", "e"]).is_err());
    }
    #[test]
    fn imports_only_nonempty_named_preference() {
        let xml = r#"<map><string name="other">ignore</string><boolean name="enabled" value="true"/><string name="SHUZILM_DID">DU-test</string></map>"#;
        assert_eq!(preference(xml, "SHUZILM_DID").unwrap(), "DU-test");
        assert!(preference(xml, "missing").is_err());
    }
}
