use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub cookie: String,
    pub device: String,
    pub app_version: String,
    pub version_code: u64,
    pub sdk_int: String,
    pub user_agent: String,
}
impl Config {
    pub fn load(dir: &Path) -> Result<Self> {
        let path = dir.join("config.json");
        match fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).context("invalid configuration"),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e).context("reading configuration"),
        }
    }
    pub fn save(&self, dir: &Path) -> Result<()> {
        private_write(&dir.join("config.json"), &serde_json::to_vec_pretty(self)?)
    }
    pub fn identity(&self) -> (Option<&str>, Option<&str>) {
        (
            cookie_value(&self.cookie, "uid"),
            cookie_value(&self.cookie, "username"),
        )
    }
    pub fn logged_in(&self) -> bool {
        self.identity().0.is_some_and(|x| !x.is_empty())
            && cookie_value(&self.cookie, "token").is_some_and(|x| !x.is_empty())
    }
    pub fn set_cookie(&mut self, cookie: &str) -> Result<()> {
        let cookie = cookie.trim();
        if cookie.contains(['\r', '\n']) {
            bail!("cookie contains a newline");
        }
        let old = std::mem::replace(&mut self.cookie, cookie.trim().to_owned());
        if !self.logged_in() {
            self.cookie = old;
            bail!("cookie requires nonempty uid and token");
        }
        Ok(())
    }
}
pub fn cookie_value<'a>(cookie: &'a str, name: &str) -> Option<&'a str> {
    cookie
        .split(';')
        .filter_map(|x| x.trim().split_once('='))
        .find_map(|(k, v)| (k == name).then_some(v))
}
pub fn directory() -> Result<PathBuf> {
    if let Some(p) = std::env::var_os("COOLAPK_CONFIG_DIR") {
        return Ok(p.into());
    }
    if let Some(p) = std::env::var_os("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(p).join("coolapk-cli"));
    }
    Ok(
        PathBuf::from(std::env::var_os("HOME").context("set COOLAPK_CONFIG_DIR or HOME")?)
            .join(".config/coolapk-cli"),
    )
}
pub fn private_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    file.write_all(bytes)?;
    file.as_file().sync_all()?;
    file.persist(path).context("saving file atomically")?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_login_does_not_destroy_session() {
        let mut c = Config::default();
        c.set_cookie("uid=12; username=test; token=a=b").unwrap();
        assert!(c.set_cookie("uid=12").is_err());
        assert!(c.set_cookie("uid=12;token=x\nheader:bad").is_err());
        assert_eq!(cookie_value(&c.cookie, "token"), Some("a=b"));
        let dir = tempfile::tempdir().unwrap();
        c.save(dir.path()).unwrap();
        assert!(Config::load(dir.path()).unwrap().logged_in());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(dir.path().join("config.json"))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o777,
                0o600
            );
        }
    }
}
