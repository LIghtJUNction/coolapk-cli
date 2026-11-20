use crate::{auth, config::Config};
use anyhow::{Context, Result, bail};
use reqwest::{
    blocking::{Client, RequestBuilder, multipart},
    header,
};
use serde_json::Value;
use std::{path::Path, time::Duration};

pub struct Api {
    pub http: Client,
    headers: header::HeaderMap,
}
impl Api {
    pub fn new(config: &Config, dir: &Path) -> Result<Self> {
        let blob = std::fs::read(dir.join("auth_blob.bin"))
            .context("auth data missing; run coolapk auth --extract <APK>")?;
        let device = if config.device.is_empty() {
            auth::DEVICE
        } else {
            &config.device
        };
        let code = if config.version_code == 0 {
            auth::CODE
        } else {
            config.version_code
        };
        let version = if config.app_version.is_empty() {
            auth::VERSION
        } else {
            &config.app_version
        };
        let token = auth::current_token(&blob, device, code)?;
        let mut headers = header::HeaderMap::new();
        for (k, v) in [
            (
                "X-Sdk-Int",
                if config.sdk_int.is_empty() {
                    "35"
                } else {
                    &config.sdk_int
                },
            ),
            ("X-Sdk-Locale", "zh-CN"),
            ("X-App-Mode", "universal"),
            ("X-App-Channel", "coolapk"),
            ("X-App-Id", "com.coolapk.market"),
            ("X-App-Device", device),
            ("X-App-Version", version),
            ("X-Api-Version", "16"),
            ("X-Requested-With", "XMLHttpRequest"),
            ("X-Dark-Mode", "0"),
        ] {
            headers.insert(header::HeaderName::from_bytes(k.as_bytes())?, v.parse()?);
        }
        for k in ["X-App-Code", "X-App-Supported"] {
            headers.insert(
                header::HeaderName::from_bytes(k.as_bytes())?,
                code.to_string().parse()?,
            );
        }
        headers.insert("X-App-Token", token.parse()?);
        let user_agent = if config.user_agent.is_empty() {
            format!(
                "Dalvik/2.1.0 (Linux; U; Android 16; 23113RKC6C Build/AQ3A.250226.002) +CoolMarket/{version}-{code}-universal"
            )
        } else {
            config.user_agent.clone()
        };
        headers.insert(header::USER_AGENT, user_agent.parse()?);
        if !config.cookie.is_empty() {
            let mut cookie: header::HeaderValue = config
                .cookie
                .parse()
                .context("cookie must be percent encoded ASCII")?;
            cookie.set_sensitive(true);
            headers.insert(header::COOKIE, cookie);
        }
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        Ok(Self { http, headers })
    }
    pub fn request(
        &self,
        method: reqwest::Method,
        path: &str,
        query: &[(String, String)],
    ) -> Result<RequestBuilder> {
        anyhow::ensure!(
            path.starts_with("/v6/") && !path.contains(['?', '#']),
            "invalid API path"
        );
        Ok(self
            .http
            .request(method, format!("https://api.coolapk.com{path}"))
            .headers(self.headers.clone())
            .query(query))
    }
    pub fn finish(request: RequestBuilder) -> Result<Value> {
        let response = request
            .send()
            .context("API request failed")?
            .error_for_status()
            .context("API HTTP error")?;
        let value: Value = response.json().context("API returned invalid JSON")?;
        decode(value)
    }
    pub fn get(&self, path: &str, query: &[(String, String)]) -> Result<Value> {
        Self::finish(self.request(reqwest::Method::GET, path, query)?)
    }
    pub fn post(
        &self,
        path: &str,
        query: &[(String, String)],
        data: &[(String, String)],
        multi: bool,
    ) -> Result<Value> {
        let req = self.request(reqwest::Method::POST, path, query)?;
        Self::finish(if multi {
            req.multipart(data.iter().fold(multipart::Form::new(), |f, (k, v)| {
                f.text(k.clone(), v.clone())
            }))
        } else {
            req.form(data)
        })
    }
    pub fn upload(&self, path: &Path, dir: &str) -> Result<Value> {
        let form = multipart::Form::new().file("picFile", path)?;
        let data = Self::finish(
            self.request(
                reqwest::Method::POST,
                "/v6/feed/uploadImage",
                &[
                    ("fieldName".into(), "picFile".into()),
                    ("uploadDir".into(), dir.into()),
                ],
            )?
            .multipart(form),
        )?;
        let url = data
            .as_str()
            .or_else(|| data.get("url").and_then(Value::as_str))
            .or_else(|| data.get("picUrl").and_then(Value::as_str))
            .context("upload response has no image URL")?;
        Ok(serde_json::json!({"url":url}))
    }
}
pub fn decode(value: Value) -> Result<Value> {
    let error = value
        .get("error")
        .is_some_and(|x| !x.is_null() && x != 0 && x != "0" && x != "");
    if error || (value.get("data").is_none() && value.get("message").is_some()) {
        bail!(
            "API error: {} (code: {})",
            value.get("message").unwrap_or(&Value::Null),
            value.get("error").unwrap_or(&Value::Null)
        );
    }
    value
        .get("data")
        .cloned()
        .context("API response has no data field")
}
pub fn compact(value: &mut Value) {
    match value {
        Value::Object(map) => {
            for v in map.values_mut() {
                compact(v);
            }
            if !map.contains_key("images") {
                let images = map
                    .get("picArr")
                    .and_then(Value::as_array)
                    .filter(|arr| !arr.is_empty())
                    .cloned()
                    .or_else(|| {
                        map.get("pic").and_then(Value::as_str).map(|pic| {
                            pic.split(',')
                                .map(str::trim)
                                .filter(|s| !s.is_empty())
                                .map(|s| Value::String(s.to_owned()))
                                .collect()
                        })
                    });
                if let Some(images) = images.filter(|images| !images.is_empty()) {
                    map.insert("images".into(), Value::Array(images));
                }
            }
            map.retain(|_, v| {
                !v.is_null()
                    && v != ""
                    && v.as_array().is_none_or(|a| !a.is_empty())
                    && v.as_object().is_none_or(|m| !m.is_empty())
            });
        }
        Value::Array(items) => items.iter_mut().for_each(compact),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn business_errors_are_errors_even_with_data() {
        assert!(
            decode(json!({"error":"err_request_captcha_v2","message":"captcha","data":null}))
                .is_err()
        );
        assert_eq!(decode(json!({"data":0})).unwrap(), json!(0));
        assert!(decode(json!({"message":"expired"})).is_err());
    }
    #[test]
    fn compact_keeps_false_and_zero() {
        let mut value = json!({"empty":"","null":null,"list":[],"false":false,"count":0,"nested":{"x":null},"images":["https://example.com/a.jpg"]});
        compact(&mut value);
        assert_eq!(
            value,
            json!({"false":false,"count":0,"images":["https://example.com/a.jpg"]})
        );
    }
    #[test]
    fn compact_falls_back_from_empty_pic_arr_to_pic() {
        let mut value = json!({
            "picArr": [],
            "pic": "https://example.com/a.jpg",
            "count": 0,
            "enabled": false
        });
        compact(&mut value);
        assert_eq!(
            value,
            json!({
                "pic": "https://example.com/a.jpg",
                "count": 0,
                "enabled": false,
                "images": ["https://example.com/a.jpg"]
            })
        );
    }
    #[test]
    fn compact_prioritizes_nonempty_pic_arr_over_pic() {
        let mut value = json!({
            "picArr": ["https://example.com/arr.jpg"],
            "pic": "https://example.com/pic.jpg"
        });
        compact(&mut value);
        assert_eq!(
            value,
            json!({
                "picArr": ["https://example.com/arr.jpg"],
                "pic": "https://example.com/pic.jpg",
                "images": ["https://example.com/arr.jpg"]
            })
        );
    }
    #[test]
    fn compact_preserves_existing_images_and_recurses_arrays() {
        let mut value = json!([
            {
                "images": ["https://example.com/existing.jpg"],
                "picArr": ["https://example.com/arr.jpg"],
                "pic": "https://example.com/pic.jpg"
            },
            {
                "picArr": [],
                "pic": "https://example.com/fallback.jpg"
            }
        ]);
        compact(&mut value);
        assert_eq!(
            value,
            json!([
                {
                    "images": ["https://example.com/existing.jpg"],
                    "picArr": ["https://example.com/arr.jpg"],
                    "pic": "https://example.com/pic.jpg"
                },
                {
                    "pic": "https://example.com/fallback.jpg",
                    "images": ["https://example.com/fallback.jpg"]
                }
            ])
        );
    }
    #[test]
    fn unicode_query_is_encoded_as_one_parameter() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("auth_blob.bin"), vec![b'A'; 800]).unwrap();
        let profile = Config {
            device: "test-imported-device".into(),
            sdk_int: "36".into(),
            user_agent: "test-imported-user-agent".into(),
            ..Config::default()
        };
        let api = Api::new(&profile, dir.path()).unwrap();
        let req = api
            .request(
                reqwest::Method::GET,
                "/v6/topic/newTagDetail",
                &[("tag".into(), "中文 & #手机?".into())],
            )
            .unwrap()
            .build()
            .unwrap();
        assert_eq!(req.headers()["X-Sdk-Int"], "36");
        assert_eq!(req.headers()["X-App-Device"], "test-imported-device");
        assert_eq!(
            req.headers()[header::USER_AGENT],
            "test-imported-user-agent"
        );
        assert_eq!(
            req.url().query_pairs().collect::<Vec<_>>(),
            vec![("tag".into(), "中文 & #手机?".into())]
        );
        assert!(
            req.headers()
                .get("X-App-Token")
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("v3")
        );
    }
}
