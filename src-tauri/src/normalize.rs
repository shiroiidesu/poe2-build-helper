//! A Mobalytics oldalba ágyazott build dokumentum (JSON) -> `Build`
use crate::annotate::annotate;
use crate::model::*;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

const SLOTS: &[&str] = &[
    "helmet", "body", "gloves", "boots", "belt", "amulet", "leftRing", "rightRing", "extraRing",
    "mainHand", "offHand", "flask1", "flask2", "charm1", "charm2", "charm3", "charm4", "charm5", "charm6",
];

fn st(v: &Value, k: &str) -> Option<String> {
    v.get(k).and_then(|x| x.as_str()).map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(|x| x.as_array()).map(|a| a.as_slice()).unwrap_or(&[])
}

pub fn slug_to_name(slug: &str) -> String {
    slug.split('-')
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "IncreasedEnergyShield8" -> "Increased Energy Shield"
pub fn affix_to_text(slug: &str) -> String {
    let s = slug.trim_end_matches(|c: char| c.is_ascii_digit());
    let mut out = String::new();
    let chars: Vec<char> = s.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && c.is_uppercase() {
            let prev = chars[i - 1];
            let next_lower = chars.get(i + 1).map_or(false, |n| n.is_lowercase());
            if prev.is_lowercase() || (prev.is_uppercase() && next_lower) {
                out.push(' ');
            }
        }
        out.push(c);
    }
    out
}

/// Lexical rich text JSON -> sima szöveg. A beágyazott gem/node/item "chipek" címkéjét is kiírjuk.
pub fn rich_text(v: &Value) -> String {
    fn walk(v: &Value, out: &mut String) {
        match v {
            Value::String(s) => out.push_str(s),
            Value::Object(o) => {
                if let Some(inner) = o.get("value").filter(|x| x.is_object()).or_else(|| o.get("root")) {
                    return walk(inner, out);
                }
                let ty = o.get("type").and_then(|x| x.as_str()).unwrap_or("");
                if let Some(t) = o.get("text").and_then(|x| x.as_str()) {
                    out.push_str(t);
                } else if ty == "linebreak" {
                    out.push('\n');
                } else if let Some(l) = o.get("label").and_then(|x| x.as_str()) {
                    out.push(' '); out.push_str(l); out.push(' ');
                } else if ty != "root" {
                    if let Some(n) = o.get("name").and_then(|x| x.as_str()) { out.push_str(n); }
                }
                if let Some(ch) = o.get("children").and_then(|x| x.as_array()) {
                    for c in ch { walk(c, out); }
                }
                if matches!(ty, "paragraph" | "heading" | "listitem" | "quote") {
                    out.push('\n');
                }
            }
            Value::Array(a) => for x in a { walk(x, out); },
            _ => {}
        }
    }
    let mut s = String::new();
    walk(v, &mut s);
    clean_text(&s)
}

/// Szóközök összevonása, díszítő vonalak (▬▬▬) és dupla üres sorok eltávolítása
pub fn clean_text(s: &str) -> String {
    let mut out: Vec<String> = vec![];
    for line in s.lines() {
        let l = line.split_whitespace().collect::<Vec<_>>().join(" ");
        let l = l.replace(" ,", ",").replace(" .", ".").replace(" ?", "?").replace("( ", "(").replace(" )", ")");
        let deco = l.chars().count() >= 3 && l.chars().all(|c| "▬━─-=_*~•·".contains(c));
        if deco { continue; }
        if l.is_empty() && out.last().map_or(true, |x| x.is_empty()) { continue; }
        out.push(l);
    }
    while out.last().map_or(false, |x| x.is_empty()) { out.pop(); }
    out.join("\n")
}

/// Engedélyezett külső linkek (videó / trade / stream), a szerző szövegében szereplő sorrendben
pub fn allowed_link(u: &str) -> bool {
    const HOSTS: &[&str] = &["https://youtu.be/", "https://www.youtube.com/", "https://youtube.com/", "https://m.youtube.com/",
        "https://www.twitch.tv/", "https://twitch.tv/", "https://www.pathofexile.com/", "https://pathofexile2.com/", "https://mobalytics.gg/"];
    HOSTS.iter().any(|h| u.starts_with(h))
}

fn links(v: &Value) -> Vec<Link> {
    fn walk(v: &Value, out: &mut Vec<Link>) {
        match v {
            Value::Object(o) => {
                let url = o.get("url").or_else(|| o.get("videoUrl")).and_then(|x| x.as_str()).map(str::trim);
                if let Some(u) = url.filter(|u| allowed_link(u)) {
                    let mut label = String::new();
                    if let Some(ch) = o.get("children") { label = rich_text(&serde_json::json!({"children": ch})); }
                    let label = if label.is_empty() || label.starts_with("http") || label.contains("youtu") || label.eq_ignore_ascii_case("video") {
                        if u.contains("youtu") { "Videó".to_string() } else if u.contains("twitch") { "Twitch".into() } else if u.contains("trade") { "Trade keresés".into() } else { "Link".into() }
                    } else { label };
                    let l = Link { label, url: u.to_string() };
                    if !out.contains(&l) { out.push(l); }
                }
                for x in o.values() { walk(x, out); }
            }
            Value::Array(a) => for x in a { walk(x, out); },
            _ => {}
        }
    }
    let mut out = vec![];
    walk(v, &mut out);
    out
}

/// A szövegekbe ágyazott chipek (id = slug, label = pontos név)
fn collect_labels(v: &Value, out: &mut HashMap<String, (String, Option<String>)>) {
    match v {
        Value::Object(o) => {
            if o.get("type").and_then(|x| x.as_str()) == Some("static-data-widget") {
                if let (Some(id), Some(l)) = (st(v, "id"), st(v, "label")) {
                    out.entry(id).or_insert((l, st(v, "icon")));
                }
            }
            for x in o.values() { collect_labels(x, out); }
        }
        Value::Array(a) => for x in a { collect_labels(x, out); },
        _ => {}
    }
}

fn norm_item(entry: &Value) -> Option<Item> {
    if entry.is_null() { return None; }
    let ci = if entry.get("commonItem").map_or(false, |c| !c.is_null()) { &entry["commonItem"] } else { entry };
    let name = st(ci, "name")?;
    let descs = arr(ci, "explicitDescriptions");
    let mods = descs.iter().filter_map(|d| st(d, "description")).collect();
    let must_have = descs.iter()
        .filter(|d| d.get("mustHave").and_then(|m| m.as_bool()).unwrap_or(false))
        .filter_map(|d| st(d, "description")).collect();
    let affixes = arr(ci, "prefixes").iter().chain(arr(ci, "suffixes"))
        .filter_map(|a| st(a, "slug")).map(|s| affix_to_text(&s)).filter(|s| !s.is_empty()).collect();
    Some(Item {
        name,
        unique: ci.get("isUnique").and_then(|x| x.as_bool()).unwrap_or(false),
        item_class: st(ci, "itemClassSlug"),
        icon: st(ci, "iconURL"),
        mods,
        must_have,
        affixes,
        stats: arr(ci, "stats").iter()
            .filter_map(|s| Some(format!("{}: {}", st(s, "name")?, st(s, "value")?))).collect(),
        runes: arr(entry, "runes").iter().filter_map(|r| st(r, "slug")).map(|s| slug_to_name(&s)).collect(),
        anoint: entry.get("anointment").and_then(|a| st(a, "slug")).map(|s| slug_to_name(&s)),
        requirements: arr(ci, "requirements").iter()
            .filter_map(|r| Some(format!("{}: {}", st(r, "name")?, st(r, "value")?))).collect(),
        trade_url: ci.get("poe2TradeRequest").and_then(|t| st(t, "url")).filter(|u| u.starts_with("https://")),
    })
}

fn norm_gear(eq: &Value) -> Gear {
    let mut slots = Vec::new();
    for &key in SLOTS {
        let e = &eq[key];
        if e.is_null() { continue; }
        if key == "mainHand" || key == "offHand" {
            for (i, set) in ["set1", "set2", "set3"].iter().enumerate() {
                if let Some(item) = norm_item(&e[*set]) {
                    let slot = if i == 0 { key.to_string() } else { format!("{key}{}", i + 1) };
                    slots.push(SlotItem { slot, item });
                }
            }
        } else if let Some(item) = norm_item(e) {
            slots.push(SlotItem { slot: key.to_string(), item });
        }
    }
    let priority = arr(eq, "priorityList").iter()
        .filter(|p| !p.get("isExcluded").and_then(|x| x.as_bool()).unwrap_or(false))
        .map(|p| GearPrio { slot: st(p, "type").unwrap_or_default(), name: st(p, "name").unwrap_or_default(), icon: st(p, "iconURL") })
        .collect();
    Gear { slots, priority }
}

fn norm_gems(sg: &Value, names: &HashMap<String, (String, Option<String>)>) -> Gems {
    let setups = arr(sg, "gems").iter().filter(|g| !g["activeSkill"].is_null()).map(|g| {
        let a = &g["activeSkill"];
        let slug = st(a, "gemSlug").unwrap_or_default();
        let ws = &g["weaponSet"];
        let ws = if ws.is_null() { &g["grantedByWeaponSet"] } else { ws };
        GemSetup {
            name: st(a, "name").unwrap_or_else(|| slug_to_name(&slug)),
            icon: st(a, "iconURL"),
            level: a.get("level").and_then(|l| l.as_u64()).map(|l| l as u32),
            weapon_set: ws.as_str().map(|s| s.to_string()),
            supports: arr(g, "subSkills").iter().map(|s| {
                let gs = st(s, "gemSlug").unwrap_or_default();
                let (name, icon) = names.get(&gs).cloned().unwrap_or_else(|| (slug_to_name(&gs), None));
                GemRef { name, icon: st(s, "iconURL").or(icon) }
            }).collect(),
            slug,
        }
    }).collect();
    let priority = arr(sg, "priorityGems").iter().map(|p| PrioGem {
        name: st(p, "name").unwrap_or_else(|| slug_to_name(&st(p, "gemSlug").unwrap_or_default())),
        kind: if st(p, "gemType").as_deref() == Some("SUPPORT") { "support".into() } else { "skill".into() },
        icon: st(p, "iconURL"),
    }).collect();
    let r = &sg["gemRequirements"];
    let req = if r.is_null() { None } else {
        let g = |k: &str| r.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        Some(Req { str: g("str"), dex: g("dex"), int: g("int") })
    };
    Gems { setups, priority, req }
}

fn norm_passives(pt: &Value) -> Passives {
    let node = |p: &Value| Node {
        slug: st(p, "slug").unwrap_or_default(),
        name: st(p, "name").unwrap_or_default(),
        kind: st(p, "type").unwrap_or_default(),
        icon: st(p, "iconURL"),
    };
    let mut attributes = BTreeMap::new();
    for a in arr(pt, "attributeNodes") {
        *attributes.entry(st(a, "attribute").unwrap_or_else(|| "?".into()).to_lowercase()).or_insert(0) += 1;
    }
    Passives {
        notables: arr(&pt["mainTree"], "priorityList").iter().map(node).collect(),
        ascendancy: arr(&pt["ascendancyTree"], "priorityList").iter().map(node).collect(),
        total: arr(&pt["mainTree"], "selectedSlugs").len(),
        attributes,
        jewels: arr(pt, "jewels").iter().filter_map(|j| st(j, "jewelSlug")).map(|s| slug_to_name(&s)).collect(),
    }
}

pub fn normalize(doc: &Value, url: &str, now: u64) -> Result<Build, String> {
    let d = &doc["data"];
    let values = arr(&d["buildVariants"], "values");
    if values.is_empty() { return Err("A dokumentumban nincs build variáns".into()); }

    let content = arr(doc, "content");
    let by_id: HashMap<&str, &Value> = content.iter().filter_map(|c| Some((c.get("id")?.as_str()?, c))).collect();
    fn subtree<'a>(ids: &[Value], by_id: &HashMap<&str, &'a Value>, out: &mut Vec<&'a Value>, depth: usize) {
        if depth > 8 { return; }
        for id in ids.iter().filter_map(|x| x.as_str()) {
            if let Some(w) = by_id.get(id) {
                out.push(w);
                subtree(arr(&w["data"], "childrenIds"), by_id, out, depth + 1);
            }
        }
    }
    let mut meta: HashMap<String, (String, String, Notes)> = HashMap::new();
    let mut in_variant: std::collections::HashSet<&str> = Default::default();
    let mut variant_links: HashMap<String, Vec<Link>> = HashMap::new();
    let mut guide_links: Vec<Link> = vec![];
    for c in content {
        for cv in arr(&c["data"], "childrenVariants") {
            let Some(id) = st(cv, "id") else { continue };
            let mut ws = vec![];
            subtree(arr(cv, "childrenIds"), &by_id, &mut ws, 0);
            let mut notes = Notes::default();
            for w in &ws {
                if let Some(i) = w.get("id").and_then(|x| x.as_str()) { in_variant.insert(i); }
                let d = &w["data"];
                for (key, dst) in [("descriptionPoeEquipment", &mut notes.gear), ("descriptionPoeSkillGems", &mut notes.gems), ("descriptionPoe2PassiveTree", &mut notes.passives)] {
                    if d.get(key).map_or(false, |x| !x.is_null()) {
                        let t = rich_text(&d[key]);
                        if !t.is_empty() { if !dst.is_empty() { dst.push_str("\n\n"); } dst.push_str(&t); }
                    }
                }
            }
            let mut lk = links(&cv["description"]);
            for w in &ws { for l in links(&w["data"]) { if !lk.contains(&l) { lk.push(l); } } }
            variant_links.insert(id.clone(), lk);
            meta.insert(id, (st(cv, "title").unwrap_or_default(), rich_text(&cv["description"]), notes));
        }
    }
    let mut guide = vec![];
    let (mut strengths, mut weaknesses) = (vec![], vec![]);
    let lines = |v: &Value| rich_text(v).lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).collect::<Vec<_>>();
    for c in content {
        if c.get("id").and_then(|x| x.as_str()).map_or(false, |i| in_variant.contains(i)) { continue; }
        let ty = c.get("__typename").and_then(|x| x.as_str()).unwrap_or("");
        let d = &c["data"];
        if ty.contains("RichText") || ty.contains("WidgetVideo") {
            for l in links(d) { if !guide_links.contains(&l) { guide_links.push(l); } }
        }
        if ty.contains("RichText") {
            let text = rich_text(&d["simplifiedContent"]);
            let title = st(d, "title").unwrap_or_else(|| rich_text(&d["title"]));
            if !text.is_empty() { guide.push(GuideSection { title: if title.is_empty() { "Útmutató".into() } else { title }, text }); }
        } else if ty.contains("StrengthsAndWeaknesses") {
            strengths = lines(&d["strengths"]);
            weaknesses = lines(&d["weaknesses"]);
        }
    }
    // Pontos gem nevek: minden variáns priorityGems listája + a szövegekben szereplő gem chipek
    let mut gem_names: HashMap<String, (String, Option<String>)> = HashMap::new();
    collect_labels(doc, &mut gem_names);
    for v in values {
        for p in arr(&v["skillGems"], "priorityGems") {
            if let (Some(s), Some(n)) = (st(p, "gemSlug"), st(p, "name")) { gem_names.insert(s, (n, st(p, "iconURL"))); }
        }
    }
    let tags = arr(&doc["tags"], "data");
    let tag = |g: &str| tags.iter().find(|t| st(t, "groupSlug").as_deref() == Some(g));
    let class_tag = tag("class");
    let asc_tag = tag("ascendancy");

    let variants = values.iter().enumerate().map(|(i, v)| {
        let id = st(v, "id").unwrap_or_else(|| i.to_string());
        let (title, description, notes) = meta.get(&id).cloned().unwrap_or_default();
        let title = if title.is_empty() { format!("Variáns {}", i + 1) } else { title.split_whitespace().collect::<Vec<_>>().join(" ") };
        let links = variant_links.get(&id).cloned().unwrap_or_default();
        Variant {
            id,
            title,
            description,
            passives: norm_passives(&v["passiveTree"]),
            gems: norm_gems(&v["skillGems"], &gem_names),
            gear: norm_gear(&v["equipment"]),
            notes,
            links,
            ..Default::default()
        }
    }).collect();

    let slug = st(doc, "slugifiedName").unwrap_or_else(|| url.rsplit('/').next().unwrap_or("build").to_string());
    let cover = match (class_tag.and_then(|t| st(t, "slug")), asc_tag.and_then(|t| st(t, "slug"))) {
        (Some(c), Some(a)) => Some(format!("https://cdn.mobalytics.gg/assets/poe-2/images/game/classes/header/{c}-{a}.jpg?v4")),
        _ => None,
    };
    let mut b = Build {
        slug,
        url: url.to_string(),
        name: st(d, "name").unwrap_or_else(|| "Névtelen build".into()),
        author: st(&doc["author"], "name").or_else(|| st(&doc["author"], "username")),
        class: class_tag.and_then(|t| st(t, "name")),
        ascendancy: asc_tag.and_then(|t| st(t, "name")),
        class_icon: asc_tag.or(class_tag).and_then(|t| st(t, "imageUrl")),
        cover,
        updated_at: st(doc, "updatedAt"),
        fetched_at: now,
        variants,
        schema: SCHEMA,
        guide,
        strengths,
        weaknesses,
        links: guide_links,
    };
    annotate(&mut b);
    Ok(b)
}

#[allow(dead_code)]
pub fn find_doc(state: &Value) -> Option<&Value> {
    let mut stack = vec![state];
    while let Some(v) = stack.pop() {
        match v {
            Value::Object(o) => {
                if v["data"].get("buildVariants").is_some() && v["content"].is_array() { return Some(v); }
                stack.extend(o.values());
            }
            Value::Array(a) => stack.extend(a.iter()),
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Valódi letöltött oldal ellenőrzése: P2BH_RAW=raw.json cargo test real_doc -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_doc() {
        let raw = std::fs::read_to_string(std::env::var("P2BH_RAW").unwrap()).unwrap();
        let doc: Value = serde_json::from_str(&raw).unwrap();
        let b = normalize(&doc, "https://mobalytics.gg/poe-2/builds/x", 0).unwrap();
        println!("GUIDE: {:?}", b.guide.iter().map(|g| (&g.title, g.text.len())).collect::<Vec<_>>());
        println!("STRENGTHS: {:?}\nWEAK: {:?}\nLINKS: {:?}", b.strengths, b.weaknesses, b.links);
        let mut vs: Vec<&Variant> = b.variants.iter().collect();
        vs.sort_by_key(|v| v.step);
        for v in vs {
            println!("\n#{} {} [{}] stage={} weapon={} {:?} swap={:?}", v.step, v.title, v.range, v.stage, v.weapon.kind, v.weapon.main, v.weapon.swap);
            println!("  hints: {:?}", v.switch_hint);
            for w in &v.warnings { println!("  ! {w}"); }
            println!("  notes: gear {} / gems {} / passives {} | links {:?}", v.notes.gear.len(), v.notes.gems.len(), v.notes.passives.len(), v.links);
            println!("  supports: {:?}", v.gems.setups.iter().flat_map(|s| s.supports.iter().map(|x| x.name.clone())).take(8).collect::<Vec<_>>());
            println!("  desc: {:?}", v.description);
        }
    }
    #[test]
    fn affix() {
        assert_eq!(affix_to_text("IncreasedEnergyShield8"), "Increased Energy Shield");
        assert_eq!(affix_to_text("LocalIncreasedEvasionAndEnergyShield"), "Local Increased Evasion And Energy Shield");
        assert_eq!(slug_to_name("cold-mastery"), "Cold Mastery");
    }
}
