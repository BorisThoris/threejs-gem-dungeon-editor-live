//! Four small text records: settings, the run in progress, what this machine remembers, and what the place above does. A folder on the desktop,
//! localStorage on the web, and nowhere at all for tests and captures.

pub enum Store { Nowhere, #[cfg(not(target_arch = "wasm32"))] Folder(std::path::PathBuf), #[cfg(target_arch = "wasm32")] Browser(web_sys::Storage),
    /// As a browser: so many letters, and no more.
    #[cfg(test)] Small(std::rc::Rc<std::cell::RefCell<std::collections::BTreeMap<String, String>>>, usize) }

impl Store {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn open() -> Store {
        let var = |k: &str| std::env::var_os(k).map(std::path::PathBuf::from);
        let dir = var("GEM_DUNGEON_DATA").or_else(|| var("APPDATA").map(|d| d.join("Gem Dungeon")))
            .or_else(|| var("XDG_DATA_HOME").map(|d| d.join("gem-dungeon"))).or_else(|| var("HOME").map(|d| d.join(".local/share/gem-dungeon")));
        match dir { Some(d) if std::fs::create_dir_all(&d).is_ok() => Store::Folder(d), _ => Store::Nowhere }
    }
    #[cfg(target_arch = "wasm32")]
    pub fn open() -> Store {
        web_sys::window().and_then(|w| w.local_storage().ok().flatten()).map_or(Store::Nowhere, Store::Browser)
    }

    pub fn get(&self, key: &str) -> String {
        match self {
            Store::Nowhere => String::new(),
            #[cfg(not(target_arch = "wasm32"))]
            Store::Folder(d) => std::fs::read_to_string(d.join(format!("{key}.txt"))).unwrap_or_default(),
            #[cfg(target_arch = "wasm32")]
            Store::Browser(s) => s.get_item(&format!("gem-dungeon.{key}")).ok().flatten().unwrap_or_default(),
            #[cfg(test)]
            Store::Small(all, _) => all.borrow().get(key).cloned().unwrap_or_default(),
        }
    }
    /// Written beside the old one and moved over it, so a crash half way leaves the old one. Says whether it is there now: a
    /// disk may be full, and a browser gives each page only so much.
    pub fn put(&self, key: &str, text: &str) -> bool {
        match self {
            Store::Nowhere => true,
            #[cfg(not(target_arch = "wasm32"))]
            Store::Folder(d) => {
                let (tmp, to) = (d.join(format!("{key}.tmp")), d.join(format!("{key}.txt")));
                std::fs::write(&tmp, text).is_ok() && std::fs::rename(&tmp, &to).is_ok()
            }
            #[cfg(target_arch = "wasm32")]
            Store::Browser(s) => s.set_item(&format!("gem-dungeon.{key}"), text).is_ok(),
            #[cfg(test)]
            Store::Small(all, most) => { let fits = text.encode_utf16().count() <= *most; if fits { all.borrow_mut().insert(key.into(), text.into()); } fits }
        }
    }
}
