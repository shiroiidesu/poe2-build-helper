//! Konfiguráció, állapot és a mentett buildek. Minden a memóriában él, lemezre csak változáskor írunk.
use crate::model::{Build, Variant};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Hotkeys {
    pub toggle_overlay: String,
    pub next_tab: String,
    pub mark_passive: String,
    pub undo_passive: String,
    pub open_manager: String,
}
impl Default for Hotkeys {
    fn default() -> Self {
        Self {
            toggle_overlay: "F6".into(),
            next_tab: "F7".into(),
            mark_passive: "F8".into(),
            undo_passive: "Shift+F8".into(),
            open_manager: "Ctrl+Shift+F6".into(),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct OverlayCfg {
    pub width: f64,
    pub height: f64,
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub opacity: f64,
}
impl Default for OverlayCfg {
    fn default() -> Self { Self { width: 400.0, height: 680.0, x: None, y: None, opacity: 0.95 } }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub hotkeys: Hotkeys,
    pub item_check_on_copy: bool,
    pub item_popup_seconds: u64,
    pub overlay: OverlayCfg,
}
impl Default for Config {
    fn default() -> Self {
        Self { hotkeys: Hotkeys::default(), item_check_on_copy: true, item_popup_seconds: 8, overlay: OverlayCfg::default() }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AppState {
    pub active_slug: Option<String>,
    pub active_variant: usize,
    pub progress: HashMap<String, Vec<String>>,
    /// Buildenként a már meglévő gemek ("skill:<skill>" / "sup:<skill>:<support>", kisbetűvel).
    /// Nem variánshoz kötött: ugyanaz a setup minden variánsban pipálva marad.
    pub gems: HashMap<String, Vec<String>>,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct BuildSummary {
    pub slug: String,
    pub name: String,
    pub url: String,
    pub class: Option<String>,
    pub ascendancy: Option<String>,
    pub author: Option<String>,
    pub cover: Option<String>,
    pub class_icon: Option<String>,
    pub fetched_at: u64,
    pub variants: Vec<VariantOpt>,
}

#[derive(Serialize, Clone)]
pub struct VariantOpt {
    pub index: usize,
    pub label: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub build: Option<Build>,
    pub variant_index: usize,
    pub taken: Vec<String>,
    pub owned_gems: Vec<String>,
    pub builds: Vec<BuildSummary>,
    pub active_slug: Option<String>,
    pub config: Config,
}

pub struct Store {
    dir: PathBuf,
    pub config: Config,
    pub state: AppState,
    pub builds: BTreeMap<String, Build>,
}

fn read<T: for<'de> Deserialize<'de> + Default>(p: &PathBuf) -> T {
    // A UTF-8 BOM-ot (Jegyzettömb, PowerShell) eldobjuk, különben a JSON olvasás csendben elbukna
    let parse = |p: &PathBuf| fs::read(p).ok().and_then(|b| serde_json::from_slice(b.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(&b)).ok());
    // Ha a fő fájl hiányzik vagy sérült, a legutóbbi jó mentésből (.bak) töltünk
    parse(p).or_else(|| parse(&bak(p))).unwrap_or_default()
}

fn bak(p: &Path) -> PathBuf {
    let mut s = p.as_os_str().to_owned();
    s.push(".bak");
    PathBuf::from(s)
}

/// Atomikus írás: ideiglenes fájlba írunk, lemezre ürítjük, majd átnevezzük.
/// Áramszünet vagy kilövés közben sem marad félig írt (üres) JSON.
pub fn write_atomic(p: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = p.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(data)?;
        f.sync_all()?;
    }
    if p.exists() { let _ = fs::copy(p, bak(p)); }
    fs::rename(&tmp, p)
}

/// Régi adatmappa (AppData) átmásolása az újba, ha az új még üres.
pub fn migrate(old: &Path, new: &Path) {
    if new.join("state.json").exists() || !old.join("state.json").exists() { return; }
    let _ = fs::create_dir_all(new.join("builds"));
    for name in ["config.json", "state.json"] {
        let _ = fs::copy(old.join(name), new.join(name));
    }
    if let Ok(rd) = fs::read_dir(old.join("builds")) {
        for e in rd.flatten() {
            let _ = fs::copy(e.path(), new.join("builds").join(e.file_name()));
        }
    }
}

impl Store {
    pub fn load(dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(dir.join("builds"));
        let mut builds = BTreeMap::new();
        if let Ok(rd) = fs::read_dir(dir.join("builds")) {
            for e in rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")) {
                if let Ok(mut b) = serde_json::from_slice::<Build>(&fs::read(e.path()).unwrap_or_default()) {
                    crate::annotate::annotate(&mut b);
                    if !b.slug.is_empty() { builds.insert(b.slug.clone(), b); }
                }
            }
        }
        let s = Self { config: read(&dir.join("config.json")), state: read(&dir.join("state.json")), builds, dir };
        s.save_config();
        s
    }

    pub fn save_config(&self) {
        let _ = write_atomic(&self.dir.join("config.json"), &serde_json::to_vec_pretty(&self.config).unwrap());
    }
    pub fn save_state(&self) {
        let _ = write_atomic(&self.dir.join("state.json"), &serde_json::to_vec(&self.state).unwrap());
    }
    pub fn put_build(&mut self, b: Build) {
        let _ = write_atomic(&self.dir.join("builds").join(format!("{}.json", sanitize(&b.slug))), &serde_json::to_vec(&b).unwrap());
        if self.state.active_slug.is_none() {
            self.state.active_slug = Some(b.slug.clone());
            self.state.active_variant = 0;
            self.save_state();
        }
        self.builds.insert(b.slug.clone(), b);
    }
    pub fn delete_build(&mut self, slug: &str) {
        self.builds.remove(slug);
        let f = self.dir.join("builds").join(format!("{}.json", sanitize(slug)));
        let _ = fs::remove_file(bak(&f));
        let _ = fs::remove_file(f);
        if self.state.active_slug.as_deref() == Some(slug) {
            self.state.active_slug = None;
            self.save_state();
        }
    }

    pub fn active_build(&self) -> Option<&Build> {
        self.state.active_slug.as_ref().and_then(|s| self.builds.get(s))
    }
    pub fn active_variant(&self) -> Option<&Variant> {
        let b = self.active_build()?;
        b.variants.get(self.state.active_variant).or(b.variants.first())
    }
    pub fn progress_key(&self) -> Option<String> {
        Some(format!("{}::{}", self.active_build()?.slug, self.active_variant()?.id))
    }

    /// A következő passzív kipipálása / visszavonása
    pub fn mark_passive(&mut self, undo: bool) {
        let Some(key) = self.progress_key() else { return };
        let order: Vec<String> = self.active_variant().map(|v| {
            v.passives.notables.iter().chain(&v.passives.ascendancy).map(|n| n.slug.clone()).collect()
        }).unwrap_or_default();
        let taken = self.state.progress.entry(key).or_default();
        if undo { taken.pop(); }
        else if let Some(next) = order.into_iter().find(|s| !taken.contains(s)) { taken.push(next); }
        self.save_state();
    }
    /// Gem pipa: `on` = None -> váltás, Some(x) -> beállítás (több kulcs egyszerre is, pl. egész setup)
    pub fn set_gems(&mut self, keys: Vec<String>, on: Option<bool>) {
        let Some(slug) = self.state.active_slug.clone() else { return };
        let owned = self.state.gems.entry(slug).or_default();
        for k in keys {
            let k = k.trim().to_lowercase();
            if k.is_empty() || k.len() > 200 { continue; }
            let has = owned.iter().position(|x| *x == k);
            match (has, on.unwrap_or(has.is_none())) {
                (None, true) => owned.push(k),
                (Some(i), false) => { owned.remove(i); }
                _ => {}
            }
        }
        self.save_state();
    }

    pub fn toggle_passive(&mut self, slug: String) {
        let Some(key) = self.progress_key() else { return };
        let t = self.state.progress.entry(key).or_default();
        if let Some(i) = t.iter().position(|s| *s == slug) { t.remove(i); } else { t.push(slug); }
        self.save_state();
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            build: self.active_build().cloned(),
            variant_index: self.state.active_variant,
            taken: self.progress_key().and_then(|k| self.state.progress.get(&k).cloned()).unwrap_or_default(),
            owned_gems: self.state.active_slug.as_ref().and_then(|s| self.state.gems.get(s).cloned()).unwrap_or_default(),
            builds: self.builds.values().map(|b| BuildSummary {
                slug: b.slug.clone(), name: b.name.clone(), url: b.url.clone(), class: b.class.clone(),
                ascendancy: b.ascendancy.clone(), author: b.author.clone(), cover: b.cover.clone(),
                class_icon: b.class_icon.clone(), fetched_at: b.fetched_at,
                // Haladási sorrendben: "1. Lvl 1-23 · 1–23. szint", az érték az eredeti index
                variants: {
                    let mut o: Vec<(usize, String, usize)> = b.variants.iter().enumerate().map(|(i, v)| {
                        let label = if v.range.is_empty() { format!("{}. {}", v.step, v.title) } else { format!("{}. {} · {}", v.step, v.title, v.range) };
                        (v.step, label, i)
                    }).collect();
                    o.sort();
                    o.into_iter().map(|(_, l, i)| VariantOpt { index: i, label: l }).collect()
                },
            }).collect(),
            active_slug: self.state.active_slug.clone(),
            config: self.config.clone(),
        }
    }
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn persist_and_migrate() {
        let root = std::env::temp_dir().join(format!("p2bh-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (old, new) = (root.join("old"), root.join("new"));
        {
            let mut s = Store::load(old.clone());
            s.put_build(Build { slug: "abc".into(), name: "Teszt".into(), ..Default::default() });
            s.state.progress.insert("abc::0".into(), vec!["n1".into()]);
            s.save_state();
            s.save_state(); // a .bak is a haladást tartalmazza
        }
        // sérült fő fájl -> a .bak-ból töltünk vissza
        fs::write(old.join("state.json"), b"{").unwrap();
        fs::write(old.join("config.json"), b"\xEF\xBB\xBF{\"itemPopupSeconds\": 3}").unwrap();
        assert_eq!(Store::load(old.clone()).config.item_popup_seconds, 3);
        let s = Store::load(old.clone());
        assert_eq!(s.state.active_slug.as_deref(), Some("abc"));
        assert_eq!(s.builds.len(), 1);
        s.save_state();
        migrate(&old, &new);
        let n = Store::load(new);
        assert_eq!(n.builds.get("abc").map(|b| b.name.as_str()), Some("Teszt"));
        assert_eq!(n.state.progress["abc::0"], vec!["n1".to_string()]);
        let mut n = n;
        n.set_gems(vec!["skill:Storm Wave".into(), "sup:storm wave:rage ii".into()], None);
        n.set_gems(vec!["sup:storm wave:rage ii".into()], None);
        n.set_gems(vec!["skill:storm wave".into()], Some(true));
        assert_eq!(n.snapshot().owned_gems, vec!["skill:storm wave".to_string()]);
        let _ = fs::remove_dir_all(&root);
    }
}
