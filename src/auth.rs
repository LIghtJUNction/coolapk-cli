use anyhow::{Context, Result, bail};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, STANDARD_NO_PAD},
};
use std::{
    fs,
    io::Read,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

pub const VERSION: &str = "16.2.0";
pub const CODE: u64 = 2604201;
pub const DEVICE: &str = "AZmV2N4UzN0UmZ3kDOzEzYgsjMwAjL2IjMwUjMuE0MRFEI7MkMxITM4AjMyAyOp1GZlJFI7kWbvFWaYByOgsDI7AyOzYGO3okVq1GWOlEez8WYLlkWKVWbllzX3pUTjFTcjx2aPVFR";
pub fn timestamp() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}
fn digest(bytes: impl AsRef<[u8]>) -> String {
    format!("{:x}", md5::compute(bytes))
}
pub fn current_token(blob: &[u8], device: &str, code: u64) -> Result<String> {
    let now = timestamp()?;
    let mut last_error = None;
    for offset in 0..=15 {
        match token(blob, device, code, now + offset) {
            Ok(token) => return Ok(token),
            Err(error) => last_error = Some(error),
        }
    }
    Err(last_error.context("token generation failed")?)
        .context("no valid token salt in 16-second window")
}
pub fn token(blob: &[u8], device: &str, code: u64, ts: u64) -> Result<String> {
    let start = ((ts % 100 + code % 100) % 100) as usize * 4 + 128;
    let segment = STANDARD.decode(
        blob.get(start..start + 128)
            .context("auth blob is too short")?,
    )?;
    let mut plain = b"com.coolapk.market&".to_vec();
    plain.extend(segment);
    plain.extend(format!("&{}&{ts}&{code}", digest(device)).bytes());
    let password = digest(STANDARD.encode(&plain));
    let source = STANDARD_NO_PAD.encode(format!("{ts:x}/{}", digest(&plain)));
    let mut salt = source.as_bytes()[..22].to_vec();
    let alphabet = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let index = alphabet
        .iter()
        .position(|&x| x == salt[21])
        .context("invalid salt")?;
    salt[21] = alphabet[(index + 59) % 64];
    let salt = bcrypt::BASE_64
        .decode(&salt)
        .context("invalid bcrypt salt")?;
    let salt: [u8; 16] = salt
        .try_into()
        .map_err(|_| anyhow::anyhow!("invalid salt length"))?;
    let hash =
        bcrypt::hash_with_salt(password, 10, salt)?.format_for_version(bcrypt::Version::TwoY);
    Ok(format!("v3{}", STANDARD_NO_PAD.encode(hash)))
}
pub fn extract(path: &Path) -> Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(fs::File::open(path)?)?;
    let names: Vec<String> = zip
        .file_names()
        .map(|name| name.map(|n| n.into_owned()))
        .collect::<std::result::Result<_, _>>()?;
    let name = [
        "lib/arm64-v8a/libauth.so",
        "lib/armeabi-v7a/libauth.so",
        "lib/x86_64/libauth.so",
    ]
    .into_iter()
    .find(|n| names.iter().any(|x| x == n))
    .or_else(|| {
        names
            .iter()
            .find(|n| n.ends_with("/libauth.so"))
            .map(String::as_str)
    })
    .context("APK has no libauth.so")?;
    let mut bytes = Vec::new();
    zip.by_name(name)?
        .take(32 * 1024 * 1024)
        .read_to_end(&mut bytes)?;
    let pattern = regex::bytes::Regex::new(r"[A-Za-z0-9+/]{1000,}={0,2}")?;
    let mut best = None;
    let mut score = 0usize;
    for found in pattern.find_iter(&bytes) {
        let Ok(decoded) = STANDARD.decode(found.as_bytes()) else {
            continue;
        };
        let candidate: Vec<u8> = decoded.into_iter().map(|x| x ^ 0x5a).collect();
        if candidate.len() < 652 {
            continue;
        }
        if !(0..100).all(|i| {
            STANDARD
                .decode(&candidate[128 + i * 4..256 + i * 4])
                .is_ok()
        }) {
            continue;
        }
        let rank = candidate
            .iter()
            .filter(|&&x| (32..127).contains(&x))
            .count()
            * 1000
            / candidate.len();
        if best.is_none() || rank > score {
            score = rank;
            best = Some(candidate);
        }
    }
    if score < 950 {
        bail!("APK contains no valid v3 auth blob");
    }
    best.context("APK contains no valid v3 auth blob")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn token_matches_independent_python_bcrypt_vector() {
        assert_eq!(
            token(&vec![b'A'; 800], "test-device", CODE, 1783300002).unwrap(),
            "v3JDJ5JDEwJE5tRTBZV1ptWVRJdk5qVTNNRFppWXVPWG1ET1dKQkNjTzd2VVI2SEdoMDgxa2dzV0FxN1ND"
        );
        assert!(token(b"short", "device", CODE, 1783300002).is_err());
    }
}

#[cfg(test)]
mod extraction_tests {
    use super::*;
    use std::io::Write;
    #[test]
    fn extracts_protocol_data_from_apk_without_redistributing_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("test.apk");
        let blob = vec![b'A'; 800];
        let encrypted: Vec<u8> = blob.iter().map(|x| x ^ 0x5a).collect();
        let mut archive = zip::ZipWriter::new(fs::File::create(&path).unwrap());
        archive
            .start_file(
                "lib/arm64-v8a/libauth.so",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        archive.write_all(b"\0ELF\0").unwrap();
        archive
            .write_all(STANDARD.encode(encrypted).as_bytes())
            .unwrap();
        archive.write_all(b"\0").unwrap();
        archive.finish().unwrap();
        assert_eq!(extract(&path).unwrap(), blob);
    }
}
