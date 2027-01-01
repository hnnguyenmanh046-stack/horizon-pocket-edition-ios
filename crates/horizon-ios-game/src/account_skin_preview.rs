//! Asynchronous preview of the selected Microsoft profile's public texture.
//! Never includes credentials; does not modify the in-game skin selection.

/// Accept only a direct Mojang texture URL; no redirects, ports, query or userinfo.
pub fn official_texture_url(url: &str) -> Option<String> {
    let path = url.strip_prefix("https://textures.minecraft.net/texture/")
        .or_else(|| url.strip_prefix("http://textures.minecraft.net/texture/"))?;
    if !(1..=128).contains(&path.len()) || !path.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("https://textures.minecraft.net/texture/{path}"))
}

#[cfg(target_os = "ios")]
mod fetch {
    use std::io::Read;
    use std::sync::{Mutex, OnceLock};
    use std::time::Duration;

    const MAX_BYTES: u64 = 1024 * 1024;
    #[derive(Clone)]
    pub enum Preview { Pending, Ready(Vec<u8>), Failed }
    struct Entry { key: String, url: String, result: Preview }
    static CACHE: OnceLock<Mutex<Option<Entry>>> = OnceLock::new();
    fn cache() -> &'static Mutex<Option<Entry>> { CACHE.get_or_init(|| Mutex::new(None)) }

    /// Cache is keyed by current profile and URL. Old workers cannot overwrite a new account.
    pub fn request(key: &str, url: &str) -> Preview {
        let Some(url) = super::official_texture_url(url) else { return Preview::Failed; };
        let mut slot = cache().lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = slot.as_ref() {
            if entry.key == key && entry.url == url { return entry.result.clone(); }
        }
        let key = key.to_owned();
        *slot = Some(Entry { key: key.clone(), url: url.clone(), result: Preview::Pending });
        std::thread::spawn(move || {
            let result = (|| {
                let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(6))
                    .timeout(Duration::from_secs(15)).redirects(0).build();
                let response = agent.get(&url).call().ok()?;
                let mut bytes = Vec::new();
                response.into_reader().take(MAX_BYTES + 1).read_to_end(&mut bytes).ok()?;
                if bytes.is_empty() || bytes.len() as u64 > MAX_BYTES { return None; }
                horizon_client::own_skin::decode(&bytes).ok()
            })().map_or(Preview::Failed, Preview::Ready);
            let mut slot = cache().lock().unwrap_or_else(|e| e.into_inner());
            if let Some(entry) = slot.as_mut() {
                if entry.key == key && entry.url == url { entry.result = result; }
            }
        });
        Preview::Pending
    }
}
#[cfg(target_os = "ios")]
pub use fetch::{Preview, request};

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn official_urls_only_and_upgrades_http() {
        assert_eq!(official_texture_url("http://textures.minecraft.net/texture/ab12"), Some("https://textures.minecraft.net/texture/ab12".into()));
        for url in ["https://textures.minecraft.net.evil.example/texture/ab12", "https://textures.minecraft.net@evil.example/texture/ab12", "https://textures.minecraft.net:443/texture/ab12", "https://textures.minecraft.net/texture/abc?x=1", "https://textures.minecraft.net/texture/../abc", "https://textures.minecraft.net/texture/", "https://textures.minecraft.net/texture/zz"] {
            assert_eq!(official_texture_url(url), None, "{url}");
        }
        assert!(official_texture_url(&format!("https://textures.minecraft.net/texture/{}", "a".repeat(129))).is_none());
    }
}
