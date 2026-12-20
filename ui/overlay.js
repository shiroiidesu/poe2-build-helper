// Overlay: mindig betöltve, rejtve vár. Minden fül előre renderelve – fülváltás = CSS osztály.
const { invoke, listen, esc, icon, ico, NODE, SLOT, WEAPON, evaluationHtml, authorText, noteBox, linkBtns, weaponChip, weaponBanner, ordered } = window.H;
const $ = (s) => document.querySelector(s);
const TABS = ['guide', 'passives', 'gems', 'gear', 'item'];

let S = null;
let tab = 'passives';
let prevTab = 'passives';

document.querySelectorAll('[data-i]').forEach((el) => { el.outerHTML = icon(el.dataset.i); });
$('#settings').innerHTML = icon('settings');
$('#close').innerHTML = icon('close');
$('#vprev').innerHTML = icon('left');
$('#vnext').innerHTML = icon('right');
$('#tab-item').innerHTML = `<div class="empty wait"><div class="big">${icon('item')}</div><h4>Item ellenőrzés</h4>
  <div>Játékban vidd az egeret egy itemre és nyomj <kbd>Ctrl</kbd> + <kbd>C</kbd>-t.<br>Az eredmény azonnal itt jelenik meg.</div></div>`;

function setTab(t) {
  tab = t;
  document.querySelectorAll('#tabs button').forEach((b) => b.classList.toggle('on', b.dataset.tab === t));
  TABS.forEach((x) => $(`#tab-${x}`).classList.toggle('on', x === t));
  $('main').scrollTop = 0;
}

const variant = () => (S && S.build ? S.build.variants[S.variantIndex] || S.build.variants[0] : null);
const kbd = (acc) => (acc || '').split('+').map((k) => `<kbd>${esc(k)}</kbd>`).join('');

function renderPassives(v) {
  const taken = new Set(S.taken);
  const all = [...v.passives.notables, ...v.passives.ascendancy];
  const next = all.find((n) => !taken.has(n.slug));
  const done = all.filter((n) => taken.has(n.slug)).length;
  const pct = all.length ? Math.round((done / all.length) * 100) : 0;
  const list = (arr) => arr.map((n, i) => {
    const cls = taken.has(n.slug) ? 'taken' : n === next ? 'cur' : '';
    return `<div class="node ${cls}" data-slug="${esc(n.slug)}" title="Kattints a pipáláshoz">
      <span class="n">${taken.has(n.slug) ? '✓' : i + 1}</span>${ico(n.icon, 26, 'round')}
      <span class="nm">${esc(n.name)}</span><span class="chip">${esc(NODE[n.kind] || n.kind.toLowerCase())}</span></div>`;
  }).join('');
  const attrs = Object.entries(v.passives.attributes || {});
  return `
    <div class="hero ${next ? '' : 'done'}">
      <div class="top"><span class="eyebrow" style="color:var(--gold)">Következő passzív</span><span class="count">${done} / ${all.length}</span></div>
      <div class="body">
        ${next ? ico(next.icon, 56, 'round') : `<span class="ico s56 round" style="color:var(--good)">${icon('check', 'width="26" height="26"')}</span>`}
        <div style="min-width:0">
          <div class="nm">${next ? esc(next.name) : 'Minden passzív kész'}</div>
          <div class="kind">${next ? `${esc(NODE[next.kind] || next.kind)} · ${next.kind.startsWith('ASC') ? 'Ascendancy fa' : 'Fő fa'}` : 'Ennél a variánsnál nincs több teendő'}</div>
        </div>
      </div>
      <div class="bar"><i style="width:${pct}%"></i></div>
      <div class="acts">
        <button class="btn primary" data-act="mark" ${next ? '' : 'disabled'}>${icon('check', 'width="15" height="15"')} Felvettem <kbd style="margin-left:4px">${esc(S.config.hotkeys.markPassive)}</kbd></button>
        <button class="btn" data-act="undo" title="Visszavonás">${icon('undo', 'width="15" height="15"')}</button>
      </div>
    </div>
    <div class="sec-title"><span class="eyebrow">Notable sorrend</span><span class="muted" style="font-size:11px">${v.passives.notables.length} node</span></div>
    <div class="nodes">${list(v.passives.notables) || '<div class="muted">Nincs megadva</div>'}</div>
    ${v.passives.ascendancy.length ? `<div class="sec-title"><span class="eyebrow">Ascendancy sorrend</span></div><div class="nodes">${list(v.passives.ascendancy)}</div>` : ''}
    <div class="sec-title"><span class="eyebrow">Összesítés</span></div>
    <div class="attrs">
      <div class="stat"><b>${v.passives.total}</b><span>Fő fa pont</span></div>
      ${attrs.map(([k, c]) => `<div class="stat"><b>${c}</b><span>${esc(k === 'any' ? 'attribútum' : k)}</span></div>`).join('')}
    </div>
    ${v.passives.jewels.length ? `<div class="note-line" style="margin-top:8px">Jewelek: ${esc(v.passives.jewels.join(', '))}</div>` : ''}
    <div class="links">
      <button class="btn" data-act="tree">${icon('external', 'width="14" height="14"')} Fa a Mobalyticsen</button>
      <button class="btn ghost" data-act="reset">Haladás törlése</button>
    </div>
    ${v.notes && v.notes.passives ? `<div class="sec-title"><span class="eyebrow">Mire figyelj a fánál</span></div>${noteBox('Passzív fa – magyarázat', v.notes.passives, true)}` : ''}`;
}

// Gem kulcsok: buildenként tárolva, kisbetűvel ("skill:<skill>", "sup:<skill>:<support>")
const gk = (...parts) => parts.join(':').toLowerCase();

function renderGems(v) {
  const g = v.gems;
  const owned = new Set(S.ownedGems || []);
  const req = g.req ? `<div class="req">
      <div class="stat"><b class="str">${g.req.str}</b><span>Str</span></div>
      <div class="stat"><b class="dex">${g.req.dex}</b><span>Dex</span></div>
      <div class="stat"><b class="int">${g.req.int}</b><span>Int</span></div></div>` : '';
  const cb = (on) => `<span class="cb ${on ? 'on' : ''}">${on ? icon('check', 'width="12" height="12" stroke-width="3"') : ''}</span>`;
  let total = 0, have = 0;
  const setups = g.setups.map((s) => {
    const sk = gk('skill', s.name);
    const keys = [sk, ...s.supports.map((x) => gk('sup', s.name, x.name))];
    const n = keys.filter((k) => owned.has(k)).length;
    total += keys.length; have += n;
    const full = n === keys.length;
    return `
    <div class="setup ${full ? 'full' : ''}">
      <div class="sh gemck" data-gem="${esc(sk)}" title="Kattints: megvan / nincs meg">
        ${cb(owned.has(sk))}${ico(s.icon, 40)}
        <div style="min-width:0;flex:1"><div class="sn">${esc(s.name)}</div>
          <div class="chips">${s.level ? `<span class="chip blue">lvl ${s.level}</span>` : ''}${s.weaponSet ? `<span class="chip">${esc(s.weaponSet.replace('set', 'Weapon set '))}</span>` : ''}<span class="chip">${s.supports.length} support</span></div>
        </div>
        <button class="btn sm cnt ${full ? 'ok' : ''}" data-gemall="${esc(JSON.stringify(keys))}" data-on="${full ? '0' : '1'}" title="${full ? 'Összes pipa le' : 'Mind megvan'}">${n}/${keys.length}</button>
      </div>
      ${s.supports.length ? `<div class="supports">${s.supports.map((x) => {
        const k = gk('sup', s.name, x.name);
        return `<div class="sup gemck ${owned.has(k) ? 'own' : ''}" data-gem="${esc(k)}" title="${esc(x.name)} – kattints: megvan / nincs meg">${cb(owned.has(k))}${ico(x.icon, 20)}<span>${esc(x.name)}</span></div>`;
      }).join('')}</div>` : ''}
    </div>`;
  }).join('');
  const has = (name) => { const n = name.toLowerCase(); return [...owned].some((k) => k === `skill:${n}` || k.endsWith(`:${n}`)); };
  const prio = g.priority.length ? `<div class="sec-title"><span class="eyebrow">Beszerzési sorrend</span></div>
    <div class="plist">${g.priority.map((p, i) => `<span class="pg ${has(p.name) ? 'own' : ''}">${ico(p.icon, 20, 'round')}<span>${esc(p.name)}</span><span class="n">${has(p.name) ? '✓' : i + 1}</span></span>`).join('')}</div>` : '';
  const pct = total ? Math.round((have / total) * 100) : 0;
  const summary = total ? `<div class="gemsum ${have === total ? 'done' : ''}">
      <div class="top"><span class="eyebrow" style="color:var(--gold)">Meglévő gemek</span><span class="count">${have} / ${total}</span></div>
      <div class="bar"><i style="width:${pct}%"></i></div>
      <div class="muted" style="font-size:11px">Kattints egy gemre a pipáláshoz – a pipák buildenként mentődnek, variánsváltásnál is megmaradnak.</div></div>` : '';
  return `${summary}${noteBox('Hogyan használd a gemeket', v.notes && v.notes.gems)}
    ${req ? `<div class="sec-title"><span class="eyebrow">Gem követelmény</span></div>${req}` : ''}
    <div class="sec-title"><span class="eyebrow">Skill setupok</span><span class="muted" style="font-size:11px">${g.setups.length} skill</span></div>
    ${setups || '<div class="empty">Nincs gem adat</div>'}${prio}`;
}

function renderGear(v) {
  const order = v.gear.priority.length ? `<div class="sec-title"><span class="eyebrow">Beszerzési sorrend</span></div>
    <div class="order">${v.gear.priority.map((p, i) => `<div class="row"><span class="n">${i + 1}</span>${ico(p.icon, 26)}<span>${esc(p.name)}</span><span class="chip">${esc(SLOT[p.slot] || p.slot)}</span></div>`).join('')}</div>` : '';
  const slots = v.gear.slots.map(({ slot, item }) => {
    const mods = item.mods.length ? item.mods : item.affixes;
    const must = new Set(item.mustHave);
    const extra = [...item.runes.map((r) => `<span class="chip">${esc(r)}</span>`), item.anoint ? `<span class="chip gold">Anoint: ${esc(item.anoint)}</span>` : ''].join('');
    const reqs = [...(item.requirements || []).map((r) => `<span class="chip">${esc(r)}</span>`),
      item.tradeUrl ? `<button class="btn sm" data-url="${esc(item.tradeUrl)}">${icon('search', 'width="12" height="12"')} Trade</button>` : ''].join('');
    return `<div class="slot">${ico(item.icon, 48)}
      <div style="min-width:0"><div class="sl">${esc(SLOT[slot] || slot)}</div>
        <div class="it ${item.unique ? 'unique' : 'rare'}">${esc(item.name)}</div>
        ${mods.length ? `<ul>${mods.map((m) => `<li class="${must.has(m) ? 'must' : ''}">${esc(m)}</li>`).join('')}</ul>` : ''}
        ${extra ? `<div class="extra">${extra}</div>` : ''}
        ${reqs ? `<div class="slreq">${reqs}</div>` : ''}
      </div></div>`;
  }).join('');
  return `${weaponBanner(v.weapon)}${noteBox('Felszerelés – mire figyelj', v.notes && v.notes.gear)}
    ${order}<div class="sec-title"><span class="eyebrow">Cél felszerelés</span></div>${slots || '<div class="empty">Nincs item adat</div>'}`;
}

function renderGuide(b, v) {
  const list = ordered(b);
  const pos = list.findIndex((x) => x.v === v);
  const next = list[pos + 1];
  const steps = list.map(({ v: x, i }, k) => `
    <div class="rstep ${k < pos ? 'done' : k === pos ? 'cur' : ''}" data-vi="${i}" title="Kattints: váltás erre a variánsra">
      <span class="n">${k < pos ? '✓' : k + 1}</span>
      <div style="min-width:0"><div class="rt">${esc(x.title)}</div>
        <div class="rs">${x.range ? `<span>${esc(x.range)}</span>` : ''}${weaponChip(x.weapon)}</div></div>
    </div>`).join('');
  const hints = (arr) => (arr && arr.length ? `<ul>${arr.map((h) => `<li>${authorText(h)}</li>`).join('')}</ul>` : '');
  const cur = `<div class="card"><div class="ct"><span class="eyebrow" style="color:var(--gold)">Most ezt játszod</span>${weaponChip(v.weapon)}</div>
      <div class="ctt" style="margin-top:4px">${pos + 1}. ${esc(v.title)}</div>
      ${v.range ? `<div class="muted" style="font-size:11.5px">${esc(v.range)}</div>` : ''}
      ${v.switchHint && v.switchHint.length ? `<div class="eyebrow" style="margin-top:9px">Mikor válts erre</div>${hints(v.switchHint)}` : ''}</div>`;
  const nxt = next ? `<div class="card next"><div class="ct"><span class="eyebrow" style="color:var(--blue)">Következő lépés</span>${weaponChip(next.v.weapon)}</div>
      <div class="ctt" style="margin-top:4px">${pos + 2}. ${esc(next.v.title)}</div>
      ${next.v.range ? `<div class="muted" style="font-size:11.5px">${esc(next.v.range)}</div>` : ''}
      ${next.v.switchHint && next.v.switchHint.length ? `<div class="eyebrow" style="margin-top:9px">Akkor válts, ha</div>${hints(next.v.switchHint)}`
        : '<div class="muted" style="font-size:12px;margin-top:6px">A szerző nem ír konkrét váltási pontot – válts, ha a jelenlegi szakasz végére értél.</div>'}
      ${next.v.weapon && v.weapon && next.v.weapon.kind !== v.weapon.kind ? `<div class="note-line warnl" style="margin-top:6px">⚠ Fegyverváltás: ${next.v.weapon.kind === 'unarmed' ? 'a következő lépés FEGYVER NÉLKÜL megy – vedd le a fegyvert!' : `a következő lépéshez ${esc(WEAPON[next.v.weapon.mainClass] || 'fegyver')} kell.`}</div>` : ''}
      <button class="btn" style="width:100%;margin-top:9px" data-vi="${next.i}">${icon('right', 'width="14" height="14"')} Váltás erre a lépésre</button></div>` : '';
  const warns = (v.warnings || []).length ? `<div class="sec-title"><span class="eyebrow">Mire figyelj</span><span class="muted" style="font-size:11px">${v.warnings.length} tipp</span></div>
    <div class="warns">${v.warnings.map((w) => `<div class="warn">${icon('warn')}<span>${authorText(w)}</span></div>`).join('')}</div>` : '';
  const links = [...(v.links || []), ...(b.links || []).filter((l) => !(v.links || []).some((x) => x.url === l.url))];
  const vids = links.length ? `<div class="sec-title"><span class="eyebrow">Videók és linkek</span></div><div class="lbtns">${linkBtns(links)}</div>` : '';
  const sw = (b.strengths || []).length || (b.weaknesses || []).length ? `<div class="sec-title"><span class="eyebrow">Erősségek / gyengeségek</span></div>
    <div class="sw"><div class="card" style="margin:0"><div class="eyebrow good">Erős</div><ul>${(b.strengths || []).map((x) => `<li>${esc(x)}</li>`).join('')}</ul></div>
    <div class="card" style="margin:0"><div class="eyebrow bad">Gyenge</div><ul>${(b.weaknesses || []).map((x) => `<li>${esc(x)}</li>`).join('')}</ul></div></div>` : '';
  const guide = (b.guide || []).length ? `<div class="sec-title"><span class="eyebrow">A szerző útmutatója</span></div>
    ${b.guide.map((g) => noteBox(g.title, g.text, /how it plays/i.test(g.title))).join('')}` : '';
  const desc = v.description ? noteBox('Variáns leírás', v.description) : '';
  const old = !b.schema || b.schema < 2 ? `<div class="warn">${icon('warn')}<span>A magyarázatok betöltéséhez frissítsd a buildet (automatikusan megtörténik, ha van internet).</span></div>` : '';
  return `${old}<div class="sec-title"><span class="eyebrow">Útiterv</span><span class="muted" style="font-size:11px">${pos + 1}. / ${list.length} lépés</span></div>
    <div class="road">${steps}</div>${cur}${nxt}${warns}${vids}<div style="height:10px"></div>${desc}${sw}${guide}`;
}

function render() {
  const b = S && S.build;
  const v = variant();
  $('#panel').style.setProperty('--alpha', S ? S.config.overlay.opacity : 0.95);
  $('#bname').textContent = b ? b.name.replace(/^\[[^\]]+\]\s*/, '') : 'PoE2 Build Helper';
  $('#bsub').textContent = b ? [b.ascendancy || b.class, b.author && `by ${b.author}`].filter(Boolean).join(' · ') : 'Nincs aktív build – nyisd meg a buildkezelőt';
  $('#hicon').outerHTML = (b && b.classIcon ? ico(b.classIcon, 40, 'round') : '<span class="ico s40 round ph"></span>').replace('<span class="', '<span id="hicon" data-tauri-drag-region class="');
  $('#vname').textContent = v ? `${v.step || S.variantIndex + 1}. ${v.title}` : '—';
  $('#vcount').textContent = v ? (v.range || `${v.step || S.variantIndex + 1}/${b.variants.length}`) : '';
  $('#variant').style.display = b && b.variants.length > 1 ? '' : 'none';
  const h = S ? S.config.hotkeys : {};
  $('#keys').innerHTML = `<span>${kbd(h.toggleOverlay)} ki/be</span><span>${kbd(h.nextTab)} fül</span><span>${kbd(h.markPassive)} passzív kész</span><span><kbd>Ctrl</kbd><kbd>C</kbd> item</span>`;
  if (!v) {
    const e = `<div class="empty"><div class="big">${icon('library')}</div><h4>Nincs aktív build</h4><div>Importálj egy buildet a buildkezelőben.</div><br><button class="btn primary" data-act="manager">Buildkezelő megnyitása</button></div>`;
    ['guide', 'passives', 'gems', 'gear'].forEach((t) => { $(`#tab-${t}`).innerHTML = e; });
    return;
  }
  $('#tab-guide').innerHTML = renderGuide(b, v);
  $('#tab-passives').innerHTML = renderPassives(v);
  $('#tab-gems').innerHTML = renderGems(v);
  $('#tab-gear').innerHTML = renderGear(v);
}

// ---- események ----
document.querySelectorAll('#tabs button').forEach((b) => b.addEventListener('click', () => setTab(b.dataset.tab)));
$('#close').addEventListener('click', () => invoke('hide_overlay'));
$('#settings').addEventListener('click', () => invoke('show_manager'));
// Lépés a haladási sorrendben (nem a Mobalytics listasorrendjében)
const stepVariant = (d) => {
  if (!S || !S.build) return;
  const list = ordered(S.build);
  const pos = list.findIndex((x) => x.i === S.variantIndex);
  const n = list[(pos + d + list.length) % list.length];
  invoke('set_variant', { index: n.i });
};
$('#vprev').addEventListener('click', () => stepVariant(-1));
$('#vnext').addEventListener('click', () => stepVariant(1));
document.addEventListener('click', (e) => {
  const node = e.target.closest('.node[data-slug]');
  if (node) return invoke('toggle_passive', { slug: node.dataset.slug });
  const all = e.target.closest('[data-gemall]');
  if (all) return invoke('set_gems', { keys: JSON.parse(all.dataset.gemall), on: all.dataset.on === '1' });
  const gem = e.target.closest('[data-gem]');
  if (gem) return invoke('set_gems', { keys: [gem.dataset.gem], on: null });
  const url = e.target.closest('[data-url]');
  if (url) return invoke('open_build_page', { url: url.dataset.url });
  const vi = e.target.closest('[data-vi]');
  if (vi) return invoke('set_variant', { index: Number(vi.dataset.vi) });
  const act = e.target.closest('[data-act]');
  if (!act) return;
  ({
    mark: () => invoke('mark_passive', { undo: false }),
    undo: () => invoke('mark_passive', { undo: true }),
    tree: () => invoke('open_build_page', { url: null }),
    reset: () => invoke('reset_progress'),
    manager: () => invoke('show_manager'),
  })[act.dataset.act]?.();
});

listen('state', (s) => { S = s; render(); });
listen('item', (r) => { if (tab !== 'item') prevTab = tab; $('#tab-item').innerHTML = evaluationHtml(r); setTab('item'); });
listen('cmd', (c) => {
  if (c.type === 'nextTab') setTab(TABS[(TABS.indexOf(tab) + 1) % TABS.length]);
  if (c.type === 'tab') setTab(c.tab);
  if (c.type === 'itemTimeout' && tab === 'item') setTab(prevTab);
});

invoke('get_state').then((s) => { S = s; render(); setTab('passives'); });
