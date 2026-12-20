// Közös segédek: Tauri hívások, escape, ikonok, item-értékelés renderelése
(function () {
  const T = window.__TAURI__;
  const esc = (s) => String(s == null ? '' : s).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const imgOk = (u) => typeof u === 'string' && u.startsWith('https://cdn.mobalytics.gg/');

  const SLOT = {
    helmet: 'Sisak', body: 'Páncél', gloves: 'Kesztyű', boots: 'Csizma', belt: 'Öv', amulet: 'Amulett',
    leftRing: 'Gyűrű', rightRing: 'Gyűrű', extraRing: 'Gyűrű (extra)',
    mainHand: 'Fegyver', mainHand2: 'Fegyver · 2. set', mainHand3: 'Fegyver · 3. set',
    offHand: 'Off-hand', offHand2: 'Off-hand · 2. set', offHand3: 'Off-hand · 3. set',
    flask1: 'Flask', flask2: 'Flask', charm1: 'Charm', charm2: 'Charm', charm3: 'Charm',
  };
  const WEAPON = {
    quarterstaff: 'Quarterstaff', crossbow: 'Crossbow', bow: 'Bow', staff: 'Staff', wand: 'Wand', sceptre: 'Sceptre',
    talisman: 'Talisman', spear: 'Spear', claw: 'Claw', dagger: 'Dagger', flail: 'Flail', mace2: 'Two Hand Mace', mace: 'One Hand Mace',
    sword2: 'Two Hand Sword', sword: 'One Hand Sword', axe2: 'Two Hand Axe', axe: 'One Hand Axe', shield: 'Shield', buckler: 'Buckler', focus: 'Focus', quiver: 'Quiver',
  };
  const NODE = { NOTABLE: 'Notable', KEYSTONE: 'Keystone', ASCENDANCY_LARGE: 'Ascendancy', ASCENDANCY_SMALL: 'Asc. kicsi', SMALL: 'Kicsi' };

  const SVG = {
    passive: '<path d="M12 2.5l9.5 9.5-9.5 9.5L2.5 12z"/><path d="M12 7.5l4.5 4.5-4.5 4.5L7.5 12z"/>',
    gem: '<path d="M6 3h12l4 6-10 12L2 9z"/><path d="M2 9h20M9 3l3 6 3-6M12 9v12"/>',
    gear: '<path d="M12 3l7 3v5c0 5-3 8.5-7 10-4-1.5-7-5-7-10V6z"/><path d="M12 8v8M9 11h6"/>',
    item: '<path d="M20 12a8 8 0 1 1-16 0 8 8 0 0 1 16 0z"/><path d="M8.5 12l2.5 2.5 4.5-5"/>',
    close: '<path d="M6 6l12 12M18 6L6 18"/>',
    min: '<path d="M5 12h14"/>',
    max: '<rect x="5.5" y="5.5" width="13" height="13" rx="1.5"/>',
    settings: '<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z"/>',
    left: '<path d="M15 5l-7 7 7 7"/>',
    right: '<path d="M9 5l7 7-7 7"/>',
    check: '<path d="M5 12.5l4.5 4.5L19 7.5"/>',
    undo: '<path d="M9 14L4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
    external: '<path d="M14 4h6v6M20 4l-9 9"/><path d="M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5"/>',
    library: '<rect x="3" y="4" width="7" height="7" rx="1.5"/><rect x="14" y="4" width="7" height="7" rx="1.5"/><rect x="3" y="15" width="7" height="5" rx="1.5"/><rect x="14" y="15" width="7" height="5" rx="1.5"/>',
    search: '<circle cx="11" cy="11" r="6.5"/><path d="M20 20l-4.2-4.2"/>',
    refresh: '<path d="M20 11a8 8 0 0 0-14.6-4.5L4 8"/><path d="M4 3v5h5"/><path d="M4 13a8 8 0 0 0 14.6 4.5L20 16"/><path d="M20 21v-5h-5"/>',
    trash: '<path d="M4 7h16M10 11v6M14 11v6M6 7l1 13h10l1-13M9 7V4h6v3"/>',
    download: '<path d="M12 4v11M7 10.5l5 5 5-5M5 20h14"/>',
    keyboard: '<rect x="2.5" y="6" width="19" height="12" rx="2"/><path d="M6 10h.01M10 10h.01M14 10h.01M18 10h.01M7 14h10"/>',
    flask: '<path d="M9 3h6M10 3v6L4.5 18.5A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.5-2.5L14 9V3"/><path d="M7 15h10"/>',
    link: '<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>',
    route: '<circle cx="6" cy="19" r="2.2"/><circle cx="18" cy="5" r="2.2"/><path d="M8.2 19H15a3.5 3.5 0 0 0 0-7H9a3.5 3.5 0 0 1 0-7h6.8"/>',
    warn: '<path d="M12 3.5l9.5 16.5h-19z"/><path d="M12 10v4.5M12 17.5h.01"/>',
    play: '<rect x="2.5" y="5" width="19" height="14" rx="3"/><path d="M10 9.2v5.6l4.8-2.8z"/>',
    hand: '<path d="M8 11V5.5a1.5 1.5 0 0 1 3 0V10M11 9.5V4a1.5 1.5 0 0 1 3 0v6M14 9.5V5.5a1.5 1.5 0 0 1 3 0V13c0 4-2.5 7-6.5 7S5 17.5 4.5 15L3 11.5a1.5 1.5 0 0 1 2.6-1.4L8 13"/>',
    sword: '<path d="M14.5 4H20v5.5L9 20.5 3.5 15z"/><path d="M5 13l6 6M3 21l3-3"/>',
    copy: '<rect x="8" y="8" width="12" height="12" rx="2"/><path d="M16 8V5a1 1 0 0 0-1-1H5a1 1 0 0 0-1 1v10a1 1 0 0 0 1 1h3"/>',
  };
  const icon = (n, extra = '') => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" ${extra}>${SVG[n] || ''}</svg>`;
  const ico = (url, size = 26, cls = '') => `<span class="ico s${size} ${cls} ${imgOk(url) ? '' : 'ph'}">${imgOk(url) ? `<img src="${esc(url)}" loading="lazy" alt="">` : ''}</span>`;

  // A szerző (angol) szövege: escape + kattintható linkek (csak engedélyezett oldalak – a Rust oldal is ellenőrzi)
  const URLRE = /\b((?:https?:\/\/)?(?:www\.)?(?:youtu\.be|youtube\.com|twitch\.tv|pathofexile\.com|pathofexile2\.com|mobalytics\.gg)\/[^\s)]+)/g;
  const authorText = (t) => esc(t).replace(URLRE, (m) => {
    const url = m.startsWith('http') ? m : `https://${m.startsWith('www.') || m.startsWith('youtu') ? '' : 'www.'}${m}`;
    return `<a class="ext" data-url="${url}">${m.length > 38 ? m.slice(0, 36) + '…' : m}</a>`;
  });
  const noteBox = (title, text, open = false) => text ? `<details class="anote" ${open ? 'open' : ''}>
      <summary><span>${esc(title)}</span><span class="muted">a szerzőtől · angol</span></summary>
      <div class="atext">${authorText(text)}</div></details>` : '';
  const linkBtns = (links) => (links || []).map((l) => `<button class="btn sm" data-url="${esc(l.url)}">${icon(l.url.includes('youtu') ? 'play' : 'external', 'width="13" height="13"')} ${esc(l.label)}</button>`).join('');
  const weaponChip = (w) => !w ? '' : w.kind === 'unarmed' ? `<span class="chip red">${icon('hand', 'width="11" height="11"')} fegyver nélkül</span>`
    : w.kind === 'weapon' ? `<span class="chip">${icon('sword', 'width="11" height="11"')} ${esc(WEAPON[w.mainClass] || w.main || 'fegyver')}</span>` : '';
  const weaponBanner = (w) => {
    if (!w || w.kind === 'unknown') return '';
    const swap = w.swap ? `<div class="wb-sub">2. fegyverszett (swap): <b>${esc(w.swap)}</b></div>` : '';
    if (w.kind === 'unarmed') return `<div class="wbanner bad">${icon('hand', 'width="22" height="22"')}<div>
      <div class="wb-t">FEGYVER NÉLKÜL – az 1. fegyverszett maradjon üres!</div>
      <div class="wb-sub">Ha fegyvert teszel be, a variáns skilljei nem működnek.</div>${swap}</div></div>`;
    const cls = WEAPON[w.mainClass] || 'fegyver';
    return `<div class="wbanner">${icon('sword', 'width="22" height="22"')}<div>
      <div class="wb-t">Fegyver: ${esc(cls)}${w.twoHanded ? ' (kétkezes)' : ''}</div>
      <div class="wb-sub">A skillek csak ${esc(cls)} típusú fegyverrel működnek${w.twoHanded ? ', off-hand nem fér mellé' : ''}.</div>${swap}</div></div>`;
  };
  /** A variánsok haladási sorrendben: [{v, i}] */
  const ordered = (b) => (b ? b.variants.map((v, i) => ({ v, i })).sort((a, c) => (a.v.step || a.i) - (c.v.step || c.i)) : []);

  function evaluationHtml(r) {
    if (!r) return '';
    const it = r.item;
    const rar = (it.rarity || '').toLowerCase();
    const chips = [it.rarity && `<span class="chip">${esc(it.rarity)}</span>`, it.itemLevel && `<span class="chip">ilvl ${it.itemLevel}</span>`, r.slot && `<span class="chip gold">${esc(SLOT[r.slot] || r.slot)}</span>`].filter(Boolean).join('');
    const p = r.score == null ? (r.verdict === 'good' ? 100 : 0) : r.score;
    const ringTxt = r.score == null ? (r.verdict === 'good' ? '✔' : '✘') : `${r.score}%`;
    const matches = (r.matches || []).map((m) => {
      if (!m.have) return `<div class="mrow miss"><span class="g">✘</span><div><div class="t">${esc(m.want)}</div><div class="sub">hiányzik</div></div></div>`;
      const ok = m.exact && m.ratio >= 0.8;
      return `<div class="mrow ${ok ? 'ok' : 'part'}"><span class="g">${ok ? '✔' : '≈'}</span><div><div class="t">${esc(m.have)}</div><div class="sub">cél: ${esc(m.want)}</div></div></div>`;
    }).join('');
    const extras = (r.extras || []).map((e) => `<div class="mrow ok"><span class="g">+</span><div class="t">${esc(e)}</div></div>`).join('');
    return `
      <div class="verdict ${esc(r.verdict)}">
        <div class="ring" style="--p:${p}"><span>${ringTxt}</span></div>
        <div style="min-width:0;position:relative">
          <div class="vt">${esc(r.title)}</div>
          <div class="vn ${rar}">${esc(it.name)}</div>
          ${it.base && it.base !== it.name ? `<div class="muted" style="font-size:12px">${esc(it.base)}</div>` : ''}
          <div class="chips">${chips}</div>
        </div>
      </div>
      ${(r.lines || []).length ? `<div style="margin:10px 2px 2px">${r.lines.map((l) => `<div class="note-line ${l.startsWith('⚠') ? 'warnl' : ''}">${esc(l)}</div>`).join('')}</div>` : ''}
      ${matches ? `<div class="eyebrow" style="margin:14px 2px 4px">Build modok erre a slotra</div>${matches}` : ''}
      ${extras ? `<div class="eyebrow" style="margin:14px 2px 4px">Hasznos extrák</div>${extras}` : ''}`;
  }

  window.H = {
    invoke: (cmd, args) => T.core.invoke(cmd, args),
    listen: (ev, fn) => T.event.listen(ev, (e) => fn(e.payload)),
    esc, icon, ico, imgOk, SLOT, NODE, WEAPON, evaluationHtml, authorText, noteBox, linkBtns, weaponChip, weaponBanner, ordered,
    errText: (e) => String((e && e.message) || e).replace(/^Error:\s*/, ''),
  };
})();
