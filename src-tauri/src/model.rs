//! A buildek kompakt, gyorsan renderelhető formája (lemezre is ez kerül).
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A mentett build formátum verziója. Régebbi buildeket induláskor automatikusan újratöltünk.
pub const SCHEMA: u32 = 2;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Build {
    pub slug: String,
    pub url: String,
    pub name: String,
    pub author: Option<String>,
    pub class: Option<String>,
    pub ascendancy: Option<String>,
    pub class_icon: Option<String>,
    pub cover: Option<String>,
    pub updated_at: Option<String>,
    pub fetched_at: u64,
    pub variants: Vec<Variant>,
    pub schema: u32,
    /// A szerző általános útmutatója (Build Overview, How it Plays, ...)
    pub guide: Vec<GuideSection>,
    pub strengths: Vec<String>,
    pub weaknesses: Vec<String>,
    pub links: Vec<Link>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct Link {
    pub label: String,
    pub url: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GuideSection {
    pub title: String,
    pub text: String,
}

/// A szerző variánsonkénti magyarázatai az egyes fülekhez
#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Notes {
    pub gear: String,
    pub gems: String,
    pub passives: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct WeaponInfo {
    /// "weapon" | "unarmed" | "unknown"
    pub kind: String,
    pub main: Option<String>,
    pub main_class: Option<String>,
    pub swap: Option<String>,
    pub swap_class: Option<String>,
    pub off: Option<String>,
    pub off_class: Option<String>,
    pub two_handed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Variant {
    pub id: String,
    pub title: String,
    pub description: String,
    pub passives: Passives,
    pub gems: Gems,
    pub gear: Gear,
    pub notes: Notes,
    /// Haladási sorrend (1 = első), a címből/leírásból számolva
    pub step: usize,
    pub stage: u32,
    /// Pl. "1–23. szint", "3–6. felvonás", "Endgame"
    pub range: String,
    /// Mikor válts erre a variánsra (a szerző szövegéből)
    pub switch_hint: Vec<String>,
    pub weapon: WeaponInfo,
    /// A variánshoz tartozó videók / linkek (a szerző szövegéből)
    pub links: Vec<Link>,
    /// Kiemelt figyelmeztetések (❗, IMPORTANT, DON'T ...)
    pub warnings: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Node {
    pub slug: String,
    pub name: String,
    pub kind: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Passives {
    pub notables: Vec<Node>,
    pub ascendancy: Vec<Node>,
    pub total: usize,
    pub attributes: BTreeMap<String, u32>,
    pub jewels: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GemRef {
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GemSetup {
    pub name: String,
    pub slug: String,
    pub icon: Option<String>,
    pub level: Option<u32>,
    pub weapon_set: Option<String>,
    pub supports: Vec<GemRef>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PrioGem {
    pub name: String,
    pub kind: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Req {
    pub str: u32,
    pub dex: u32,
    pub int: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Gems {
    pub setups: Vec<GemSetup>,
    pub priority: Vec<PrioGem>,
    pub req: Option<Req>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Item {
    pub name: String,
    pub unique: bool,
    pub item_class: Option<String>,
    pub icon: Option<String>,
    pub mods: Vec<String>,
    pub must_have: Vec<String>,
    pub affixes: Vec<String>,
    pub stats: Vec<String>,
    pub runes: Vec<String>,
    pub anoint: Option<String>,
    /// Pl. "Level: 80" – ahogy a Mobalyticsen
    pub requirements: Vec<String>,
    pub trade_url: Option<String>,
}

impl Item {
    /// A célmodok: a pontos mod szövegek, ha nincsenek, az affix nevek
    pub fn target_mods(&self) -> &[String] {
        if self.mods.is_empty() { &self.affixes } else { &self.mods }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SlotItem {
    pub slot: String,
    pub item: Item,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct GearPrio {
    pub slot: String,
    pub name: String,
    pub icon: Option<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Gear {
    pub slots: Vec<SlotItem>,
    pub priority: Vec<GearPrio>,
}

impl Gear {
    pub fn get(&self, slot: &str) -> Option<&Item> {
        self.slots.iter().find(|s| s.slot == slot).map(|s| &s.item)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ListEntry {
    pub url: String,
    pub name: String,
    pub image: Option<String>,
}
