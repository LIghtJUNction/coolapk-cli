use crate::{
    auth,
    config::{Config, private_write},
};
use anyhow::{Context, Result, bail};
use reqwest::{
    blocking::{Client, Response},
    header,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{path::Path, sync::Arc, time::Duration};

#[derive(Default, Serialize, Deserialize)]
struct Session {
    cookies: String,
    request_hash: String,
    validate_url: String,
}
pub struct Sms {
    http: Client,
    jar: Arc<reqwest::cookie::Jar>,
    state: Session,
}
impl Sms {
    pub fn load(dir: &Path, sessid: Option<&str>) -> Result<Self> {
        let state = match std::fs::read(dir.join("sms.json")) {
            Ok(b) => serde_json::from_slice(&b)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Session::default(),
            Err(e) => return Err(e.into()),
        };
        let jar = Arc::new(reqwest::cookie::Jar::default());
        let url = "https://account.coolapk.com".parse()?;
        for cookie in state
            .cookies
            .split(';')
            .chain(sessid.unwrap_or("").split(';'))
            .filter(|c| !c.trim().is_empty())
        {
            jar.add_cookie_str(&format!("{}; Path=/", cookie.trim()), &url);
        }
        for cookie in [
            "forward=https://www.coolapk.com",
            "AppSupported=2604201",
            "darkMode=0",
            "displayVersion=v14",
            "DID=coolapk_cli",
            "oaid=coolapk_cli",
        ] {
            jar.add_cookie_str(&format!("{cookie}; Path=/"), &url);
        }
        let http = Client::builder().timeout(Duration::from_secs(30)).cookie_provider(jar.clone()).redirect(reqwest::redirect::Policy::none()).user_agent("Mozilla/5.0 (Linux; Android 16; wv) AppleWebKit/537.36 Version/4.0 Chrome/149.0.7827.91 Mobile Safari/537.36").build()?;
        Ok(Self { http, jar, state })
    }
    fn request(&self, path: &str, data: Option<&[(String, String)]>) -> Result<Response> {
        let base: reqwest::Url = "https://account.coolapk.com".parse()?;
        let url = base.join(path)?;
        anyhow::ensure!(
            url.origin() == base.origin() && url.path().starts_with("/auth/"),
            "invalid login URL origin or path"
        );
        let req = if let Some(data) = data {
            self.http
                .post(url)
                .form(data)
                .header("Origin", base.as_str().trim_end_matches('/'))
                .header("X-Requested-With", "XMLHttpRequest")
        } else {
            self.http
                .get(url)
                .header("X-Requested-With", "com.coolapk.market")
        };
        Ok(req
            .header(
                header::REFERER,
                "https://account.coolapk.com/auth/login?type=mobile",
            )
            .send()?
            .error_for_status()?)
    }
    fn hash(html: &str) -> Result<String> {
        let re = regex::Regex::new(r#"requestHash[:\s]+['"]([^'"]+)['"]"#)?;
        Ok(re.captures(html).context("login page has no requestHash")?[1].to_owned())
    }
    fn save(&mut self, dir: &Path) -> Result<()> {
        use reqwest::cookie::CookieStore;
        self.state.cookies = self
            .jar
            .cookies(&"https://account.coolapk.com".parse()?)
            .map(|h| h.to_str().map(str::to_owned))
            .transpose()?
            .unwrap_or_default();
        private_write(&dir.join("sms.json"), &serde_json::to_vec(&self.state)?)
    }
    pub fn run(
        &mut self,
        options: &crate::Login,
        config: &mut Config,
        dir: &Path,
    ) -> Result<Value> {
        if let Some(hash) = &options.request_hash {
            self.state.request_hash = hash.clone();
        }
        if let Some(url) = &options.validate_url {
            self.state.validate_url = url.clone();
        }
        if let Some(code) = &options.code {
            anyhow::ensure!(
                !self.state.validate_url.is_empty(),
                "send an SMS first or supply --validate-url"
            );
            let page = self.request(&self.state.validate_url, None)?.text()?;
            let hash = Self::hash(&page)?;
            let fields = vec![
                ("submit".into(), "1".into()),
                ("requestHash".into(), hash),
                ("code".into(), code.clone()),
                ("type".into(), "code".into()),
                ("randomNumber".into(), auth::timestamp()?.to_string()),
                ("nscode".into(), "200".into()),
                ("nstoken".into(), "coolapk_cli".into()),
            ];
            let response = self.request(&self.state.validate_url, Some(&fields))?;
            self.save(dir)?;
            let candidate = self.state.cookies.clone();
            if config.set_cookie(&candidate).is_ok() {
                config.save(dir)?;
                std::fs::remove_file(dir.join("sms.json"))?;
                return Ok(json!({"status":"ok","uid":config.identity().0}));
            }
            if response.status().is_redirection() {
                bail!("login redirected without uid/token cookies");
            }
            let value: Value = response.json().context("invalid SMS login response")?;
            bail!(
                "SMS login did not return credentials: {}",
                value.get("message").unwrap_or(&Value::Null)
            );
        }
        let phone = options
            .phone
            .as_ref()
            .context("SMS login requires --phone or --code")?;
        if let Some(captcha) = &options.captcha {
            anyhow::ensure!(
                !self.state.request_hash.is_empty(),
                "fetch captcha before sending SMS"
            );
            let fields = vec![
                ("submit".into(), "1".into()),
                ("requestHash".into(), self.state.request_hash.clone()),
                ("country".into(), options.country.to_string()),
                ("mobile".into(), phone.clone()),
                ("captcha".into(), captcha.clone()),
                ("randomNumber".into(), auth::timestamp()?.to_string()),
                ("nscode".into(), "200".into()),
                ("nstoken".into(), "coolapk_cli".into()),
            ];
            let response = self.request("/auth/login?type=mobile", Some(&fields))?;
            let result = if response.status().is_redirection() {
                self.state.validate_url = response
                    .headers()
                    .get(header::LOCATION)
                    .context("SMS response has no Location")?
                    .to_str()?
                    .to_owned();
                json!({"step":"sms_code_required","validate_url":self.state.validate_url})
            } else {
                response.json().context("invalid SMS response")?
            };
            if let Some(path) = result
                .get("validate_url")
                .or_else(|| result.get("message"))
                .and_then(Value::as_str)
                && (path.starts_with("/auth/")
                    || path.starts_with("https://account.coolapk.com/auth/"))
            {
                self.state.validate_url = path.to_owned();
            }
            self.save(dir)?;
            anyhow::ensure!(
                !result.get("status").is_some_and(|v| v
                    .as_i64()
                    .or_else(|| v.as_str().and_then(|v| v.parse().ok()))
                    .is_some_and(|n| n <= 0)),
                "SMS request rejected: {}",
                result.get("message").unwrap_or(&Value::Null)
            );
            return Ok(result);
        }
        let response = self.request("/auth/login?type=mobile", None)?;
        self.state.request_hash = Self::hash(&response.text()?)?;
        self.state.validate_url.clear();
        let image = self.request(
            &format!("/auth/showCaptchaImage?{}", auth::timestamp()?),
            None,
        )?;
        anyhow::ensure!(
            image
                .headers()
                .get(header::CONTENT_TYPE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|v| v.starts_with("image/")),
            "captcha endpoint did not return an image"
        );
        let path = options
            .captcha_file
            .clone()
            .unwrap_or_else(|| dir.join("captcha.jpg"));
        private_write(&path, &image.bytes()?)?;
        self.save(dir)?;
        Ok(
            json!({"step":"captcha_required","captcha_file":path,"next":"login --sms --phone <phone> --captcha <text>"}),
        )
    }
}
pub(crate) fn adb_output(args: &[&str]) -> Result<String> {
    let mut child = std::process::Command::new("adb")
        .args(args)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .context("launching adb; connect a rooted phone with Coolapk logged in")?;
    // Drain the pipe concurrently so large preferences do not block adb.
    let mut stdout = child.stdout.take().context("ADB stdout unavailable")?;
    let reader = std::thread::spawn(move || {
        let mut data = String::new();
        std::io::Read::read_to_string(&mut stdout, &mut data).map(|_| data)
    });
    let started = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait()? {
            anyhow::ensure!(
                status.success(),
                "adb failed; verify root and device authorization"
            );
            break;
        }
        if started.elapsed() > Duration::from_secs(15) {
            child.kill()?;
            child.wait()?;
            bail!("ADB timed out");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    reader
        .join()
        .map_err(|_| anyhow::anyhow!("ADB reader failed"))?
        .context("reading ADB output")
}

pub fn adb_cookie() -> Result<String> {
    let xml = adb_output(&[
        "shell",
        "su",
        "-c",
        "cat /data/data/com.coolapk.market/shared_prefs/coolapk_preferences_v7.xml",
    ])?;
    parse_adb_preferences(&xml)
}

fn parse_adb_preferences(xml: &str) -> Result<String> {
    #[derive(Deserialize)]
    struct Map {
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
    let map: Map = quick_xml::de::from_str(xml)?;
    let mut cookies = Vec::new();
    for name in ["uid", "username", "token"] {
        let item = map
            .entries
            .iter()
            .find(|x| x.name == name)
            .with_context(|| format!("ADB preferences missing {name}"))?;
        cookies.push(format!(
            "{name}={}",
            percent_encoding::utf8_percent_encode(&item.value, percent_encoding::NON_ALPHANUMERIC)
        ));
    }
    Ok(cookies.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_external_login_urls_before_sending_cookies() {
        let dir = tempfile::tempdir().unwrap();
        let sms = Sms::load(dir.path(), Some("SESSID=test")).unwrap();
        for path in [
            "https://example.com/auth/validateLogin",
            "//example.com/auth/login",
            "/v6/feed/detail",
        ] {
            assert!(sms.request(path, None).is_err());
        }
    }
    #[test]
    fn reads_interleaved_android_preferences() {
        let xml = r#"<map><string name="uid">123</string><boolean name="enabled" value="true"/><string name="username">中文&amp;name</string><int name="count" value="2"/><string name="token">a=b</string></map>"#;
        let cookie = parse_adb_preferences(xml).unwrap();
        assert_eq!(crate::config::cookie_value(&cookie, "uid"), Some("123"));
        assert_eq!(crate::config::cookie_value(&cookie, "token"), Some("a%3Db"));
        assert!(cookie.contains("%E4%B8%AD%E6%96%87%26name"));
    }
    #[test]
    fn parses_request_hash_and_rejects_missing_hash() {
        assert_eq!(Sms::hash("requestHash: 'abc123'").unwrap(), "abc123");
        assert!(Sms::hash("<html>blocked</html>").is_err());
    }
}
