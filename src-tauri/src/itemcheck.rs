//! PoE2 item szöveg (játékban Ctrl+C) elemzése és pontozása az aktív build céljai alapján.
//! Tisztán szinkron, allokáció-szegény – mikroszekundumos nagyságrend.
use crate::annotate::{is_offhand, weapon_key, weapon_label};
use crate::model::{Build, Item, Variant};
use regex::Regex;
use serde::Serialize;
use std::collections::HashSet;
use std::sync::LazyLock;

static NUM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[+-]?\d+(?:\.\d+)?").unwrap());
static PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\([^)]*\)").unwrap());
static PROP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[A-Z][A-Za-z' ]{1,40}: ").unwrap());
static KEEP_COLON: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(Grants Skill|Allocates|Has \d)").unwrap());
static SKIP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(Corrupted|Unidentified|Mirrored|Unmodifiable|Note:|Place into|Right click|Can be|Shift click)").unwrap()
});
static TAG: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\s*\((implicit|rune|enchant|fractured|crafted|desecrated|augmented)\)\s*$").unwrap()
});
static REQ_LEVEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)Level:?\s*(\d+)").unwrap());
static REQ_ATTR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(\d+)\s*(?:\([a-z ]+\)\s*)?(Str|Dex|Int)\b|(Str|Dex|Int)(?:ength|terity|elligence)?:?\s*(\d+)").unwrap());
const STOP: &[&str] = &[
    "to", "of", "the", "and", "with", "a", "an", "on", "for", "you", "your", "is", "are", "#", "#%",
    "increased", "reduced", "more", "less", "adds", "gain", "gains", "all", "per",
];

#[derive(Serialize, Clone, Debug)]
pub struct Mod {
    pub text: String,
    pub kind: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ParsedItem {
    pub item_class: String,
    pub rarity: String,
    pub name: String,
    pub base: String,
    pub props: Vec<String>,
    pub mods: Vec<Mod>,
    pub item_level: Option<u32>,
    pub is_gem: bool,
    pub req_level: Option<u32>,
    /// str, dex, int
    pub req_attr: [u32; 3],
}

#[derive(Serialize, Clone, Debug)]
pub struct Match {
    pub want: String,
    pub have: Option<String>,
    pub ratio: f64,
    pub exact: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Evaluation {
    pub item: ParsedItem,
    pub verdict: &'static str,
    pub score: Option<u32>,
    pub slot: Option<String>,
    pub title: String,
    pub lines: Vec<String>,
    pub matches: Vec<Match>,
    pub extras: Vec<String>,
    pub icon: Option<String>,
}

pub fn parse(text: &str) -> Option<ParsedItem> {
    if !text.lines().any(|l| l.starts_with("Item Class:")) { return None; }
    let mut sections: Vec<Vec<&str>> = vec![vec![]];
    for l in text.lines().map(str::trim) {
        if l.len() >= 4 && l.chars().all(|c| c == '-') { sections.push(vec![]); }
        else if !l.is_empty() { sections.last_mut().unwrap().push(l); }
    }
    let head = &sections[0];
    let val = |p: &str| head.iter().find_map(|l| l.strip_prefix(p)).map(|s| s.trim().to_string()).unwrap_or_default();
    let item_class = val("Item Class:");
    let rarity = val("Rarity:");
    let names: Vec<&str> = head.iter().copied().filter(|l| !l.starts_with("Item Class:") && !l.starts_with("Rarity:")).collect();
    let name = names.first().copied().unwrap_or("").to_string();
    let base = names.get(1).or(names.first()).copied().unwrap_or("").to_string();

    let mut props = vec![];
    let mut mods = vec![];
    let last = sections.len() - 1;
    for (si, sec) in sections.iter().enumerate().skip(1) {
        let flavour = rarity == "Unique" && si == last && !sec.is_empty()
            && sec.iter().all(|l| !l.chars().any(|c| c.is_ascii_digit()) && !KEEP_COLON.is_match(l));
        if flavour { continue; }
        for &l in sec {
            if SKIP.is_match(l) { continue; }
            if PROP.is_match(l) && !KEEP_COLON.is_match(l) { props.push(l.to_string()); continue; }
            let kind = TAG.captures(l).map(|c| c[1].to_lowercase()).unwrap_or_else(|| "explicit".into());
            mods.push(Mod { text: TAG.replace(l, "").to_string(), kind });
        }
    }
    let item_level = props.iter().find_map(|p| p.strip_prefix("Item Level:")).and_then(|v| v.trim().parse().ok());
    let is_gem = item_class.to_lowercase().ends_with("gems") || item_class.to_lowercase().ends_with("gem");
    // "Requires: Level 45, 61 Dex, 30 Int" (egy sorban vagy több sorban)
    let mut req_level = None;
    let mut req_attr = [0u32; 3];
    let req_text: String = sections.iter().flatten()
        .filter(|l| l.starts_with("Requires") || l.starts_with("Requirements"))
        .chain(sections.iter().filter(|sec| sec.first().map_or(false, |l| l.starts_with("Requirements"))).flatten().skip(1))
        .copied().collect::<Vec<_>>().join(", ");
    if !req_text.is_empty() {
        req_level = REQ_LEVEL.captures(&req_text).and_then(|c| c[1].parse().ok());
        for c in REQ_ATTR.captures_iter(&req_text) {
            let (n, a) = match (c.get(1), c.get(2), c.get(3), c.get(4)) {
                (Some(n), Some(a), _, _) => (n.as_str(), a.as_str()),
                (_, _, Some(a), Some(n)) => (n.as_str(), a.as_str()),
                _ => continue,
            };
            let i = match a.to_lowercase().as_str() { "str" => 0, "dex" => 1, _ => 2 };
            req_attr[i] = n.parse().unwrap_or(0);
        }
    }
    Some(ParsedItem { item_class, rarity, name, base, props, mods, item_level, is_gem, req_level, req_attr })
}

pub fn template(t: &str) -> String {
    let lower = t.to_lowercase();
    let no_paren = PAREN.replace_all(&lower, "");
    let hashed = NUM.replace_all(&no_paren, "#");
    hashed.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn words(t: &str) -> HashSet<String> {
    template(t)
        .chars()
        .map(|c| if c.is_ascii_lowercase() || c == '#' || c == '%' { c } else { ' ' })
        .collect::<String>()
        .split_whitespace()
        .filter(|w| !STOP.contains(w))
        .map(String::from)
        .collect()
}

pub fn similarity(a: &str, b: &str) -> f64 {
    let (wa, wb) = (words(a), words(b));
    if wa.is_empty() || wb.is_empty() { return 0.0; }
    wa.intersection(&wb).count() as f64 / wa.len().max(wb.len()) as f64
}

fn first_num(t: &str) -> Option<f64> {
    NUM.find(t).and_then(|m| m.as_str().trim_start_matches('+').parse::<f64>().ok()).map(f64::abs)
}

fn slots_for(item: &ParsedItem, v: &Variant) -> Vec<String> {
    let c = item.item_class.to_lowercase();
    let list: &[&str] = match c.as_str() {
        "helmet" | "helmets" => &["helmet"],
        "body armour" | "body armours" => &["body"],
        "gloves" => &["gloves"],
        "boots" => &["boots"],
        "belt" | "belts" => &["belt"],
        "amulet" | "amulets" => &["amulet"],
        "ring" | "rings" => &["leftRing", "rightRing", "extraRing"],
        "charm" | "charms" => &["charm1", "charm2", "charm3", "charm4", "charm5", "charm6"],
        _ if c.ends_with("flasks") || c.ends_with("flask") => &["flask1", "flask2"],
        _ => &[],
    };
    list.iter().filter(|s| v.gear.get(s).is_some()).map(|s| s.to_string()).collect()
}

struct Scored { score: u32, matches: Vec<Match>, extras: Vec<String> }

fn score_against(item: &ParsedItem, target: &Item, global: &HashSet<String>) -> Scored {
    let wanted = target.target_mods();
    let item_tpl: Vec<String> = item.mods.iter().map(|m| template(&m.text)).collect();
    let mut used = vec![false; item.mods.len()];
    let mut points = 0.0;
    let mut matches = vec![];
    for w in wanted {
        let wt = template(w);
        let mut best: Option<(usize, f64, bool)> = None;
        for (i, m) in item.mods.iter().enumerate() {
            if used[i] { continue; }
            let exact = item_tpl[i] == wt;
            let sim = if exact { 1.0 } else { similarity(&m.text, w) };
            if sim >= 0.6 && best.map_or(true, |b| sim > b.1) { best = Some((i, sim, exact)); }
        }
        match best {
            Some((i, _, exact)) => {
                used[i] = true;
                let ratio = match (first_num(&item.mods[i].text), first_num(w)) {
                    (Some(h), Some(t)) if t > 0.0 => (h / t).min(1.5),
                    _ => 1.0,
                };
                points += (if exact { 1.0 } else { 0.7 }) * (0.5 + ratio / 2.0).min(1.0);
                matches.push(Match { want: w.clone(), have: Some(item.mods[i].text.clone()), ratio, exact });
            }
            None => matches.push(Match { want: w.clone(), have: None, ratio: 0.0, exact: false }),
        }
    }
    let mut extras = vec![];
    for (i, m) in item.mods.iter().enumerate() {
        if used[i] || m.kind == "implicit" || m.kind == "rune" { continue; }
        if global.contains(&item_tpl[i]) { extras.push(m.text.clone()); points += 0.35; }
    }
    let denom = wanted.len().max(1) as f64;
    Scored { score: ((points / denom) * 100.0).round().min(100.0) as u32, matches, extras }
}

fn eval_gem(item: ParsedItem, v: &Variant) -> Evaluation {
    let n = item.name.to_lowercase();
    let mut ev = Evaluation { item, verdict: "bad", score: None, slot: None, title: String::new(), lines: vec![], matches: vec![], extras: vec![], icon: None };
    if let Some(s) = v.gems.setups.iter().find(|s| s.name.to_lowercase() == n) {
        ev.verdict = "good";
        ev.title = format!("Skill gem a buildben: {}", s.name);
        ev.icon = s.icon.clone();
        ev.lines.push(format!("Supportok: {}", if s.supports.is_empty() { "—".into() } else { s.supports.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", ") }));
        return ev;
    }
    let hosts: Vec<_> = v.gems.setups.iter().filter(|s| s.supports.iter().any(|x| x.name.to_lowercase() == n)).collect();
    if !hosts.is_empty() {
        ev.verdict = "good";
        ev.title = format!("Support a buildben: {}", ev.item.name);
        ev.icon = hosts[0].supports.iter().find(|x| x.name.to_lowercase() == n).and_then(|x| x.icon.clone());
        ev.lines = hosts.iter().map(|s| format!("→ ide: {}", s.name)).collect();
        return ev;
    }
    ev.title = format!("{} nem része a buildnek", ev.item.name);
    ev
}

#[allow(dead_code)]
pub fn evaluate(text: &str, variant: Option<&Variant>) -> Option<Evaluation> {
    evaluate_in(text, None, variant)
}

fn variant_name(v: &Variant) -> String {
    if v.title.is_empty() { "ez a variáns".into() } else { format!("„{}”", v.title) }
}

/// Fegyverek és off-handek: típusegyezés kell, különben a skillek nem működnek
fn eval_weapon(ev: &mut Evaluation, k: &str, build: Option<&Build>, v: &Variant) -> Option<Vec<String>> {
    let w = &v.weapon;
    let item_label = weapon_label(k);
    let item_class = ev.item.item_class.clone();
    let slot_key = |slot: &str| v.gear.get(slot).and_then(|i| i.item_class.as_deref()).and_then(weapon_key);
    let slots: Vec<String> = ["mainHand", "mainHand2", "mainHand3", "offHand", "offHand2", "offHand3"].iter()
        .filter(|s| slot_key(s) == Some(k)).map(|s| s.to_string()).collect();
    let others = || -> Vec<String> {
        build.map(|b| b.variants.iter().filter(|o| o.id != v.id && (o.weapon.main_class.as_deref() == Some(k) || o.weapon.swap_class.as_deref() == Some(k)))
            .map(|o| o.title.clone()).collect()).unwrap_or_default()
    };
    let mut bad = |title: String, lines: Vec<String>| {
        ev.verdict = "bad";
        ev.score = Some(0);
        ev.title = title;
        ev.lines = lines;
        let o = others();
        if !o.is_empty() { ev.lines.push(format!("{item_label}-t ezek a variánsok használnak: {}", o.join(", "))); }
    };
    if !slots.is_empty() {
        let mut notes = vec![];
        if w.kind == "unarmed" || (w.main_class.is_none() && slots.iter().all(|s| s.starts_with("mainHand") && s != "mainHand")) {
            notes.push("Csak a 2. fegyverszettbe (weapon swap) tedd – az 1. szett maradjon üres, különben a skilljeid nem működnek!".to_string());
        }
        if is_offhand(k) && w.two_handed && !(k == "quiver" && w.main_class.as_deref() == Some("bow")) {
            bad(format!("NE vedd fel – kétkezes fegyver mellé nem fér {item_label}"), vec![]);
            return None;
        }
        return Some(slots).map(|s| { ev.lines.extend(notes); s });
    }
    // Nincs ilyen típus a variánsban
    if is_offhand(k) {
        if w.two_handed && !(k == "quiver" && w.main_class.as_deref() == Some("bow")) {
            bad(format!("NE vedd fel – a build kétkezes fegyvert használ ({})", w.main.clone().unwrap_or_else(|| weapon_label(w.main_class.as_deref().unwrap_or("")).into())),
                vec![format!("Kétkezes {} mellé nem tudsz {item_label}-t tenni.", weapon_label(w.main_class.as_deref().unwrap_or("")))]);
        } else {
            bad(format!("A build nem használ {item_label}-t"), vec![format!("{} off-hand: {}", variant_name(v), w.off.clone().unwrap_or_else(|| "nincs".into()))]);
        }
        return None;
    }
    match w.kind.as_str() {
        "unarmed" => bad("NE vedd fel – ez a variáns FEGYVER NÉLKÜL megy".into(), vec![
            format!("{} unarmed (fegyver nélküli) setup: ha fegyvert teszel az 1. szettbe, a skilljeid nem fognak működni.", variant_name(v)),
            w.swap.as_ref().map(|s| format!("Csak a 2. szettben van fegyver: {s}")).unwrap_or_default(),
        ].into_iter().filter(|l| !l.is_empty()).collect()),
        "weapon" => {
            let need = weapon_label(w.main_class.as_deref().unwrap_or(""));
            bad(format!("Rossz fegyvertípus – a build {need}-t használ"), vec![
                format!("Ez egy {item_label} ({item_class}). A build skilljei {need}-t igényelnek, ezzel nem tudod őket használni."),
                format!("Cél fegyver: {}", w.main.clone().unwrap_or_default()),
            ]);
        }
        _ => {
            ev.verdict = "maybe";
            ev.score = None;
            ev.title = "A variáns nem ad meg fegyvert".into();
            ev.lines = vec![format!("{} nem ír elő fegyvert – nézd meg a szerző magyarázatát a Felszerelés fülön.", variant_name(v))];
            let o = others();
            if !o.is_empty() { ev.lines.push(format!("{item_label}-t ezek a variánsok használnak: {}", o.join(", "))); }
        }
    }
    None
}

/// Attribútum / szint követelmény figyelmeztetés a build gem követelményeihez képest
fn req_warnings(item: &ParsedItem, v: &Variant) -> Vec<String> {
    let mut out = vec![];
    let Some(r) = &v.gems.req else { return out };
    let have = [r.str, r.dex, r.int];
    for (i, name) in ["Str", "Dex", "Int"].iter().enumerate() {
        let need = item.req_attr[i];
        if need == 0 { continue; }
        let plan = have[i];
        if need > plan + 15 && need as f64 > plan as f64 * 1.25 {
            out.push(format!("⚠ {need} {name} kell hozzá – a build kb. {plan} {name}-re tervez, lehet hogy nem tudod felvenni."));
        }
    }
    out
}

pub fn evaluate_in(text: &str, build: Option<&Build>, variant: Option<&Variant>) -> Option<Evaluation> {
    let item = parse(text)?;
    let mut ev = Evaluation { item, verdict: "none", score: None, slot: None, title: "Nincs aktív build".into(), lines: vec![], matches: vec![], extras: vec![], icon: None };
    let Some(v) = variant else { return Some(ev) };
    if ev.item.is_gem { return Some(eval_gem(ev.item, v)); }
    let req = req_warnings(&ev.item, v);

    if ev.item.rarity == "Unique" {
        let n = ev.item.name.to_lowercase();
        if let Some(s) = v.gear.slots.iter().find(|s| s.item.unique && s.item.name.to_lowercase() == n) {
            ev.verdict = "good";
            ev.score = Some(100);
            ev.slot = Some(s.slot.clone());
            ev.title = "BUILD UNIQUE – ez kell!".into();
            ev.icon = s.item.icon.clone();
            ev.lines = s.item.mods.iter().take(4).cloned().collect();
            ev.lines.extend(req);
            return Some(ev);
        }
    }

    let global: HashSet<String> = v.gear.slots.iter().flat_map(|s| s.item.target_mods().iter().map(|m| template(m))).collect();
    let cands = match weapon_key(&ev.item.item_class) {
        Some(k) => match eval_weapon(&mut ev, k, build, v) {
            Some(slots) => slots,
            None => { ev.lines.extend(req); return Some(ev); }
        },
        None => {
            let c = slots_for(&ev.item, v);
            if c.is_empty() {
                ev.verdict = "none";
                ev.title = "Ehhez a slothoz a variáns nem ad célt".into();
                ev.lines = vec![format!("{} – {} nem szerepel a build felszerelésében.", ev.item.item_class, variant_name(v))];
                return Some(ev);
            }
            c
        }
    };
    let uniques: Vec<&Item> = cands.iter().filter_map(|s| v.gear.get(s)).filter(|t| t.unique).collect();

    let mut best: Option<(String, &Item, Scored)> = None;
    for s in &cands {
        let Some(t) = v.gear.get(s) else { continue };
        if t.unique { continue; }
        let r = score_against(&ev.item, t, &global);
        if best.as_ref().map_or(true, |b| r.score > b.2.score) { best = Some((s.clone(), t, r)); }
    }

    let Some((slot, target, sc)) = best else {
        ev.verdict = "bad";
        ev.score = Some(0);
        ev.title = "Ebbe a slotba unique kell".into();
        ev.lines = uniques.iter().map(|t| format!("Build unique ide: {}", t.name)).collect();
        ev.lines.extend(req);
        return Some(ev);
    };
    ev.verdict = if sc.score >= 60 { "good" } else if sc.score >= 30 { "maybe" } else { "bad" };
    ev.title = match ev.verdict { "good" => "Jó – vedd fel", "maybe" => "Átmenetinek jó", _ => "Nem a buildhez" }.into();
    if !uniques.is_empty() {
        ev.lines.push(format!("Végcél ide: {} (unique)", uniques.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", ")));
    }
    let base_match = !target.name.is_empty() && ev.item.base.to_lowercase().contains(&target.name.to_lowercase());
    ev.lines.push(if base_match { format!("Base: {} ✔ egyezik", ev.item.base) } else { format!("Base: {} (build: {})", ev.item.base, target.name) });
    if !req.is_empty() && ev.verdict == "good" { ev.verdict = "maybe"; ev.title = "Jó modok – de nézd a követelményt".into(); }
    ev.lines.extend(req);
    ev.icon = target.icon.clone();
    ev.score = Some(sc.score);
    ev.slot = Some(slot);
    ev.matches = sc.matches;
    ev.extras = sc.extras;
    Some(ev)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    fn variant() -> Variant {
        let mut v = Variant::default();
        v.gear.slots.push(SlotItem { slot: "helmet".into(), item: Item {
            name: "Face Mask".into(),
            mods: vec!["+10 to maximum Life".into(), "+6% to Fire Resistance".into(), "+6% to Cold Resistance".into()],
            ..Default::default()
        }});
        v.gear.slots.push(SlotItem { slot: "leftRing".into(), item: Item {
            name: "Iron Ring".into(), mods: vec!["+5% to Lightning Resistance".into()], ..Default::default()
        }});
        v.gems.setups.push(GemSetup { name: "Shrapnel Trap".into(), supports: vec![GemRef { name: "Rearm I".into(), icon: None }], ..Default::default() });
        v
    }

    const GOOD: &str = "Item Class: Helmets\nRarity: Rare\nGrim Visage\nFace Mask\n--------\nEvasion Rating: 40\n--------\nItem Level: 18\n--------\n+22 to maximum Life\n+14% to Fire Resistance\n+9% to Cold Resistance (fractured)\n+5% to Lightning Resistance";

    #[test]
    fn good_item() {
        let e = evaluate(GOOD, Some(&variant())).unwrap();
        assert_eq!(e.verdict, "good");
        assert_eq!(e.slot.as_deref(), Some("helmet"));
        assert_eq!(e.item.item_level, Some(18));
        assert_eq!(e.extras, vec!["+5% to Lightning Resistance".to_string()]);
        assert_eq!(e.item.mods[2].kind, "fractured");
    }

    #[test]
    fn bad_item() {
        let t = "Item Class: Helmets\nRarity: Magic\nThorny Iron Cap\n--------\nArmour: 30\n--------\nReflects 4 Physical Damage to Melee Attackers\n+5 to Strength";
        assert_eq!(evaluate(t, Some(&variant())).unwrap().verdict, "bad");
    }

    #[test]
    fn gems() {
        let t = "Item Class: Support Gems\nRarity: Gem\nRearm I\n--------\nLevel: 1";
        let e = evaluate(t, Some(&variant())).unwrap();
        assert_eq!(e.verdict, "good");
        assert!(e.lines[0].contains("Shrapnel Trap"));
    }

    fn staff_variant(unarmed: bool) -> Variant {
        let mut v = variant();
        v.title = if unarmed { "23+ Unarmed".into() } else { "Endgame".into() };
        v.description = if unarmed { "Make sure you DONT have weapon equipped".into() } else { String::new() };
        if !unarmed {
            v.gear.slots.push(SlotItem { slot: "mainHand".into(), item: Item {
                name: "Sinister Quarterstaff".into(), item_class: Some("warstaff".into()),
                mods: vec!["Adds 10 to 20 Fire Damage".into(), "+3 to Level of all Melee Skills".into()], ..Default::default() } });
        }
        v.gear.slots.push(SlotItem { slot: "mainHand2".into(), item: Item {
            name: "Frenzied Talisman".into(), item_class: Some("talisman".into()), mods: vec!["+20 to maximum Life".into()], ..Default::default() } });
        let mut b = Build { variants: vec![v], ..Default::default() };
        crate::annotate::annotate(&mut b);
        b.variants.remove(0)
    }
    const STAFF: &str = "Item Class: Quarterstaves\nRarity: Rare\nDoom Pole\nSinister Quarterstaff\n--------\nRequires: Level 40, 70 Dex, 40 Int\n--------\nAdds 12 to 22 Fire Damage\n+3 to Level of all Melee Skills";
    const MACE: &str = "Item Class: Two Hand Maces\nRarity: Rare\nSkull Crack\nTemple Maul\n--------\nAdds 12 to 22 Fire Damage\n+3 to Level of all Melee Skills";
    const FOCUS: &str = "Item Class: Foci\nRarity: Rare\nMind Eye\nCrystal Focus\n--------\n+20 to maximum Life";

    #[test]
    fn weapon_types() {
        let staff = staff_variant(false);
        let e = evaluate(STAFF, Some(&staff)).unwrap();
        assert_eq!(e.slot.as_deref(), Some("mainHand"));
        assert_ne!(e.verdict, "bad");
        let e = evaluate(MACE, Some(&staff)).unwrap();
        assert_eq!(e.verdict, "bad", "{:?}", e.title);
        assert!(e.title.contains("Rossz fegyvertípus"));
        let e = evaluate(FOCUS, Some(&staff)).unwrap();
        assert_eq!(e.verdict, "bad");
        assert!(e.title.contains("kétkezes"));
    }

    #[test]
    fn unarmed_rejects_weapons() {
        let v = staff_variant(true);
        assert_eq!(v.weapon.kind, "unarmed");
        let e = evaluate(STAFF, Some(&v)).unwrap();
        assert_eq!(e.verdict, "bad");
        assert!(e.title.contains("FEGYVER NÉLKÜL"));
        // a 2. szett talismanja viszont mehet, figyelmeztetéssel
        let t = "Item Class: Talismans\nRarity: Rare\nBeast Charm\nFrenzied Talisman\n--------\n+25 to maximum Life";
        let e = evaluate(t, Some(&v)).unwrap();
        assert_eq!(e.slot.as_deref(), Some("mainHand2"));
        assert!(e.lines.iter().any(|l| l.contains("2. fegyverszett")));
    }

    #[test]
    fn requirements() {
        let mut v = staff_variant(false);
        v.gems.req = Some(Req { str: 10, dex: 30, int: 40 });
        let e = evaluate(STAFF, Some(&v)).unwrap();
        assert_eq!(e.item.req_level, Some(40));
        assert_eq!(e.item.req_attr, [0, 70, 40]);
        assert!(e.lines.iter().any(|l| l.contains("70 Dex")));
    }

    #[test]
    fn not_item() { assert!(evaluate("hello", Some(&variant())).is_none()); }

    #[test]
    fn speed() {
        let v = variant();
        let _ = evaluate(GOOD, Some(&v));
        let t = std::time::Instant::now();
        for _ in 0..1000 { let _ = evaluate(GOOD, Some(&v)); }
        let per = t.elapsed().as_micros() as f64 / 1000.0;
        println!("evaluate: {per:.1} µs/item");
        assert!(per < 2000.0);
    }
}
