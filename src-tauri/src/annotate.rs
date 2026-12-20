//! A Mobalytics adatból számolt segédinformációk. Az eredeti adatot NEM módosítja,
//! csak mellé tesz: haladási sorrend, váltási tippek, fegyvertípus, kiemelt figyelmeztetések.
use crate::model::{Build, Variant, WeaponInfo};
use regex::Regex;
use std::sync::LazyLock;

static LEVEL_RANGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:lvl|level|lv)?\.?\s*(\d{1,2})\s*(?:-|–|to)\s*(\d{1,3})").unwrap());
static LEVEL_PLUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:lvl|level|lv)?\.?\s*(\d{1,2})\s*\+").unwrap());
static LEVEL_ONE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:lvl|level|lv)\.?\s*(\d{1,2})\b").unwrap());
static ACT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bact\s*(\d)(?:\s*(?:-|–|to)\s*(\d))?").unwrap());
static HINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\b(swap|switch|change to|transition|once you|when you|after you|as soon as|until|reach|ready to|respec)\b").unwrap()
});
static HINT_SKIP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(click other versions|tech demonstration|step by step guide)").unwrap());
/// Az előző lépés szövegéből csak a valódi váltási pontok ("... until the Unarmed Swap at lvl 23+")
static PREV_HINT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)((swap|switch)\b.*\b(lvl|level|act|version|tree|node)\b|\buntil\b.*\b(swap|switch|lvl|level|act)\b)").unwrap()
});
static URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\s*-?\s*(https?://)?(youtu\.be|(www\.)?youtube\.com|(www\.)?twitch\.tv)/\S*").unwrap());
/// Kiemelt figyelmeztetés: ❗/IMPORTANT, vagy a szerző "kiabál" (DONT, MUST, NEVER, NOT ...)
static WARN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i:❗|⚠|\bimportant\b|\bmake sure\b|\bneed to allocate\b|without weapon|not working)|\bDON'?T\b|\bDO NOT\b|\bMUST\b|\bNEVER\b|\bNOT\b").unwrap()
});

/// Item osztály (játékbeli "Item Class:" vagy Mobalytics itemClassSlug) -> egységes fegyverkulcs
pub fn weapon_key(class: &str) -> Option<&'static str> {
    let c = class.to_lowercase().replace(['-', '_'], " ");
    const T: &[(&str, &str)] = &[
        ("quarterstaff", "quarterstaff"), ("quarterstave", "quarterstaff"), ("warstaff", "quarterstaff"), ("war staff", "quarterstaff"),
        ("crossbow", "crossbow"), ("bow", "bow"), ("staff", "staff"), ("stave", "staff"), ("wand", "wand"), ("sceptre", "sceptre"),
        ("talisman", "talisman"), ("spear", "spear"), ("claw", "claw"), ("dagger", "dagger"), ("flail", "flail"),
        ("two hand mace", "mace2"), ("one hand mace", "mace"), ("mace", "mace"),
        ("two hand sword", "sword2"), ("one hand sword", "sword"), ("sword", "sword"),
        ("two hand axe", "axe2"), ("one hand axe", "axe"), ("axe", "axe"),
        ("shield", "shield"), ("buckler", "buckler"), ("foci", "focus"), ("focus", "focus"), ("quiver", "quiver"),
    ];
    T.iter().find(|(k, _)| c.contains(k)).map(|x| x.1)
}

pub fn weapon_label(k: &str) -> &'static str {
    match k {
        "quarterstaff" => "Quarterstaff", "crossbow" => "Crossbow", "bow" => "Bow", "staff" => "Staff", "wand" => "Wand",
        "sceptre" => "Sceptre", "talisman" => "Talisman", "spear" => "Spear", "claw" => "Claw", "dagger" => "Dagger",
        "flail" => "Flail", "mace2" => "Two Hand Mace", "mace" => "One Hand Mace", "sword2" => "Two Hand Sword",
        "sword" => "One Hand Sword", "axe2" => "Two Hand Axe", "axe" => "One Hand Axe", "shield" => "Shield",
        "buckler" => "Buckler", "focus" => "Focus", "quiver" => "Quiver", _ => "Fegyver",
    }
}

pub fn two_handed(k: &str) -> bool {
    matches!(k, "quarterstaff" | "bow" | "crossbow" | "staff" | "talisman" | "mace2" | "sword2" | "axe2")
}
pub fn is_offhand(k: &str) -> bool { matches!(k, "shield" | "buckler" | "focus" | "quiver") }

/// Haladási fokozat (0–100) és olvasható tartomány a variáns címéből
pub fn stage_of(title: &str) -> (u32, String) {
    let t = title.to_lowercase();
    let has = |ws: &[&str]| ws.iter().any(|w| t.contains(w));
    if has(&["uber", "pinnacle", "min max", "min-max", "minmax", "mirror", "high budget", "end game final", "late endgame", "late game"]) {
        return (95, "Késői endgame".into());
    }
    if has(&["mid endgame", "mid-endgame", "mid end game", "mid game", "mid-game", "midgame"]) { return (85, "Közép endgame".into()); }
    if has(&["early endgame", "early end game", "early-endgame", "early game endgame", "low budget", "budget"]) { return (75, "Korai endgame".into()); }
    if has(&["campaign end", "end of campaign", "early maps", "early mapping", "first maps", "interlude"]) { return (65, "Kampány vége / első mapek".into()); }
    if let Some(c) = ACT.captures(&t) {
        const START: [u32; 7] = [0, 1, 13, 24, 33, 42, 52];
        let a: usize = c[1].parse().unwrap_or(1);
        let b: Option<usize> = c.get(2).and_then(|m| m.as_str().parse().ok());
        let range = match b { Some(b) => format!("{a}–{b}. felvonás"), None => format!("{a}. felvonás") };
        return (START[a.clamp(1, 6)], range);
    }
    if let Some(c) = LEVEL_RANGE.captures(&t) {
        let (a, b): (u32, u32) = (c[1].parse().unwrap_or(1), c[2].parse().unwrap_or(1));
        if b > a && b <= 100 { return (a.min(64), format!("{a}–{b}. szint")); }
    }
    if let Some(c) = LEVEL_PLUS.captures(&t) {
        let a: u32 = c[1].parse().unwrap_or(1);
        return (a.min(64), format!("{a}+. szint"));
    }
    if let Some(c) = LEVEL_ONE.captures(&t) {
        let a: u32 = c[1].parse().unwrap_or(1);
        return (a.min(64), format!("{a}. szinttől"));
    }
    if has(&["endgame", "end game", "maps", "mapping", "atlas", "t15", "t16", "t17"]) { return (80, "Endgame".into()); }
    if has(&["leveling", "levelling", "early", "starter", "start"]) { return (5, "Szintlépés".into()); }
    if has(&["campaign"]) { return (30, "Kampány".into()); }
    (70, String::new())
}

fn sentences(text: &str) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let mut cur = String::new();
        for (i, ch) in line.char_indices() {
            cur.push(ch);
            let next = line[i + ch.len_utf8()..].chars().next();
            if matches!(ch, '.' | '!' | '?') && next.map_or(true, |n| n == ' ') {
                out.push(cur.trim().to_string());
                cur.clear();
            }
        }
        if !cur.trim().is_empty() { out.push(cur.trim().to_string()); }
    }
    out.into_iter().filter(|s| s.chars().count() > 3).collect()
}

fn tidy(s: &str) -> String {
    s.trim_start_matches(|c: char| c == '❗' || c == '⚠' || c == '️' || c.is_whitespace() || c == '-' || c == '▸')
        .trim().to_string()
}

fn warnings_of(v: &Variant) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for src in [&v.description, &v.notes.gear, &v.notes.gems, &v.notes.passives] {
        let lines: Vec<&str> = src.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let mut i = 0;
        while i < lines.len() {
            let l = lines[i];
            if WARN.is_match(l) && !HINT_SKIP.is_match(l) {
                let mut t = tidy(l);
                // "❗IMPORTANT" egyedül -> a következő sor a lényeg
                if t.trim_end_matches(':').eq_ignore_ascii_case("important") {
                    if let Some(n) = lines.get(i + 1) { t = tidy(n); i += 1; } else { t.clear(); }
                }
                if t.chars().count() > 260 { t = t.chars().take(257).collect::<String>() + "…"; }
                if !t.is_empty() && !out.iter().any(|x| x == &t) { out.push(t); }
            }
            i += 1;
        }
    }
    out.truncate(8);
    out
}

fn weapon_of(v: &Variant) -> WeaponInfo {
    let key = |slot: &str| v.gear.get(slot).and_then(|i| i.item_class.as_deref()).and_then(weapon_key);
    let name = |slot: &str| v.gear.get(slot).map(|i| i.name.clone());
    let main_class = key("mainHand");
    let text = format!("{} {} {} {}", v.title, v.description, v.notes.gear, v.notes.gems).to_lowercase();
    let unarmed_hint = ["unarmed", "without weapon", "without a weapon", "dont have weapon", "don't have weapon", "dont have a weapon", "no weapon"]
        .iter().any(|w| text.contains(w));
    let kind = if main_class.is_some() { "weapon" } else if unarmed_hint { "unarmed" } else { "unknown" };
    WeaponInfo {
        kind: kind.into(),
        main: name("mainHand"),
        two_handed: main_class.map_or(false, two_handed),
        main_class: main_class.map(String::from),
        swap: name("mainHand2"),
        swap_class: key("mainHand2").map(String::from),
        off: name("offHand"),
        off_class: key("offHand").map(String::from),
    }
}

/// Minden számolt mező kitöltése (importkor és régi buildek betöltésekor is)
pub fn annotate(b: &mut Build) {
    for v in b.variants.iter_mut() {
        let (stage, range) = stage_of(&v.title);
        v.stage = stage;
        v.range = range;
        v.weapon = weapon_of(v);
        v.warnings = warnings_of(v);
    }
    // Sorrend: fokozat szerint, azonos fokozatnál a Mobalytics sorrend marad
    let mut order: Vec<usize> = (0..b.variants.len()).collect();
    order.sort_by_key(|&i| (b.variants[i].stage, i));
    for (pos, &i) in order.iter().enumerate() { b.variants[i].step = pos + 1; }

    // Váltási tippek: a variáns saját leírásából, plusz az előző lépés szövegéből az "until ..." mondatok
    for (pos, &i) in order.iter().enumerate() {
        let v = &b.variants[i];
        let mut hints: Vec<String> = sentences(&v.description).into_iter()
            .map(|s| URL.replace_all(&s, "").trim().to_string())
            .filter(|s| s.chars().count() > 12 && HINT.is_match(s) && !HINT_SKIP.is_match(s)).map(|s| tidy(&s)).collect();
        if pos > 0 {
            let prev = &b.variants[order[pos - 1]];
            let prev_text = format!("{}\n{}\n{}", prev.notes.gems, prev.notes.passives, prev.notes.gear);
            for s in sentences(&prev_text) {
                if PREV_HINT.is_match(&s) && !HINT_SKIP.is_match(&s) {
                    let t = tidy(&s);
                    if !hints.contains(&t) { hints.push(t); }
                }
            }
        }
        hints.truncate(3);
        b.variants[i].switch_hint = hints;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stages() {
        let titles = ["Mid Endgame (CI)", "Early Endgame", "Uber Full Screen AOE", "Lvl 1-23", "23+ Unarmed", "Act 3-6 ", "Campaign End / Early Maps"];
        let mut v: Vec<(u32, usize)> = titles.iter().enumerate().map(|(i, t)| (stage_of(t).0, i)).collect();
        v.sort();
        let order: Vec<&str> = v.iter().map(|(_, i)| titles[*i]).collect();
        assert_eq!(order, ["Lvl 1-23", "23+ Unarmed", "Act 3-6 ", "Campaign End / Early Maps", "Early Endgame", "Mid Endgame (CI)", "Uber Full Screen AOE"]);
        assert_eq!(stage_of("Lvl 1-23").1, "1–23. szint");
        assert_eq!(stage_of("Act 3-6").1, "3–6. felvonás");
    }

    #[test]
    fn weapons() {
        assert_eq!(weapon_key("Quarterstaves"), Some("quarterstaff"));
        assert_eq!(weapon_key("warstaff"), Some("quarterstaff"));
        assert_eq!(weapon_key("Staves"), Some("staff"));
        assert_eq!(weapon_key("Crossbows"), Some("crossbow"));
        assert_eq!(weapon_key("Bows"), Some("bow"));
        assert_eq!(weapon_key("Two Hand Maces"), Some("mace2"));
        assert_eq!(weapon_key("Foci"), Some("focus"));
        assert_eq!(weapon_key("Helmets"), None);
    }
}
