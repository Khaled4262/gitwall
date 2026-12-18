// The control panel. gitwall calls render(state) with everything it shows, and the page sends it
// messages such as {cmd: 'set', display, id}. The page may not run inline handlers or styles, so
// generated controls carry data attributes that the listeners below read.
let S = null, sel = '*';
const $ = id => document.getElementById(id);
const send = m => window.ipc.postMessage(JSON.stringify(m));
const esc = s => String(s).replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const on = (el, type, f, o) => el.addEventListener(type, f, o);
const still = matchMedia('(prefers-reduced-motion: reduce)');
// The live data a web wallpaper can ask for, by the names gitwall gives them.
const GRANTS = {internet: 'The internet', system: 'How busy the PC is', music: 'The song playing', audio: 'Sound levels'};

for (const el of document.querySelectorAll('.opt')) on(el, 'change', () => send({cmd: 'opt', key: el.id, value: el.checked}));
on($('paused'), 'click', () => send({cmd: 'opt', key: 'paused', value: !S.paused}));
on($('brightness'), 'input', e => send({cmd: 'opt', key: 'brightness', value: +e.target.value}));
on($('addUrl'), 'click', () => site($('site').hidden));
on($('site'), 'submit', e => { e.preventDefault(); if ($('url').value.trim()) send({cmd: 'addUrl', url: $('url').value.trim()}); site(false); });
on($('folder'), 'click', () => send({cmd: 'folder'}));
on($('desktopShortcut'), 'click', e => { send({cmd: 'desktopShortcut'}); e.target.textContent = 'Added'; });
hold($('remove'), () => send({cmd: 'remove'}));
for (const key of ['fps', 'rotate']) {
  on($(key), 'click', e => { const b = e.target.closest('button'); if (b) send({cmd: 'opt', key, value: +b.dataset.v}); });
}
on($('displays'), 'click', e => { const b = e.target.closest('button'); if (b) { sel = b.dataset.name; render(S); } });
on($('grid'), 'click', e => {
  const card = e.target.closest('.card');
  if (card && card.dataset.i) send({cmd: 'set', display: sel, id: S.wallpapers[+card.dataset.i].id});
  else if (card) send({cmd: 'add'});
});
on($('grants'), 'change', e => send({cmd: 'grant', id: side.w.id, key: e.target.dataset.grant, value: e.target.checked}));
on($('side'), 'change', e => { if (e.target.dataset.n) prop(+e.target.dataset.n, e.target); });
on($('side'), 'input', e => { const shown = $(e.target.id + '_v'); if (shown) shown.textContent = e.target.value; });
on($('side'), 'click', e => {
  const b = e.target.closest('button');
  if (b && b.dataset.press) send({cmd: 'prop', id: side.w.id, key: side.keys[+b.dataset.press], value: true, once: true});
  else if (b && b.dataset.reset) send({cmd: 'reset', id: side.w.id});
});
// Esc closes the website box, or else the open section.
on(document, 'keydown', e => {
  if (e.key !== 'Escape') return;
  if (!$('site').hidden) return site(false);
  const open = document.querySelector('details[open]');
  if (open) { open.open = false; open.querySelector('summary').focus(); }
});

function site(show) {
  $('site').hidden = !show;
  $('addUrl').setAttribute('aria-expanded', show);
  if (show) { $('url').value = ''; $('url').focus(); } else $('addUrl').focus();
}

// Runs `done` once the button is held for 0.8 s, by mouse, touch, Enter or Space.
function hold(b, done) {
  let timer;
  const start = e => {
    if (timer || (e.type === 'keydown' ? e.repeat || (e.key !== 'Enter' && e.key !== ' ') : e.button)) return;
    if (e.type === 'keydown') e.preventDefault();
    b.classList.add('holding');
    timer = setTimeout(() => { stop(); done(); }, 800);
  };
  const stop = () => { clearTimeout(timer); timer = null; b.classList.remove('holding'); };
  on(b, 'pointerdown', start); on(b, 'keydown', start);
  for (const t of ['pointerup', 'pointerleave', 'pointercancel', 'keyup', 'blur']) on(b, t, stop);
}

// Mouse only: buttons lean toward the pointer.
if (matchMedia('(hover: hover) and (pointer: fine)').matches) {
  let near = null;
  const lean = b => { if (near && near !== b) near.style.translate = ''; near = b; };
  on(document, 'pointermove', e => {
    const b = e.pointerType === 'mouse' && !still.matches && e.target.closest('button');
    lean(b || null);
    if (!b) return;
    const r = b.getBoundingClientRect(), d = (p, mid) => Math.max(-3, Math.min(3, (p - mid) * 0.15));
    b.style.translate = `${d(e.clientX, r.x + r.width / 2)}px ${d(e.clientY, r.y + r.height / 2)}px`;
  });
  on(document, 'pointerleave', () => lean(null));
}

// The page stretches a little past its top and bottom, and springs back.
{
  let pull = 0, settle;
  on(window, 'wheel', e => {
    const el = document.scrollingElement, max = el.scrollHeight - el.clientHeight;
    const past = (e.deltaY < 0 && el.scrollTop <= 0) || (e.deltaY > 0 && el.scrollTop >= max - 1);
    if (still.matches || !past || e.target.closest('#grid, input[type=range], select')) return;
    pull = Math.max(-40, Math.min(40, pull - e.deltaY * 0.15 * (1 - Math.abs(pull) / 48)));
    $('page').classList.add('pull');
    $('page').style.translate = `0 ${pull}px`;
    clearTimeout(settle);
    settle = setTimeout(() => { pull = 0; $('page').classList.remove('pull'); $('page').style.translate = ''; }, 120);
  }, {passive: true});
}

function render(state) {
  S = state;
  if (sel !== '*' && !S.displays.some(d => d.name === sel)) sel = '*';
  for (const k of ['pauseOnCover', 'pauseOnBattery', 'autostart', 'icons', 'clock', 'calendar', 'mouse']) $(k).checked = S[k];
  // One clear primary action: Resume, while paused.
  $('paused').textContent = S.paused ? 'Resume' : 'Pause';
  $('paused').classList.toggle('primary', S.paused);
  $('version').textContent = 'v' + S.version;
  if (document.activeElement !== $('brightness')) $('brightness').value = S.brightness;
  const choices = (list, now) => list.map(([v, t]) => `<button aria-pressed="${now === v}" data-v="${v}">${t}</button>`).join('');
  $('fps').innerHTML = choices([[30, '30'], [60, '60'], [120, '120'], [0, 'Max']], S.fps);
  $('rotate').innerHTML = choices([[0, 'Never'], [15, '15 min'], [60, 'Hourly'], [1440, 'Daily']], S.rotate);
  const chips = S.displays.length > 1 ? [{name: '*', label: 'All displays'}, ...S.displays] : [];
  $('displays').innerHTML = chips.map(d =>
    `<button aria-pressed="${d.name === sel}" data-name="${esc(d.name)}">${esc(d.label)}</button>`).join('');
  const cur = (S.displays.find(d => d.name === sel) || S.displays[0] || {}).wallpaper;
  $('grid').innerHTML = S.wallpapers.map((w, i) => `<button class="card" aria-pressed="${w.id === cur}" data-i="${i}">
      ${w.kind === 'video' && w.thumb ? `<video src="${esc(w.thumb)}#t=1" muted preload="metadata"></video>`
        : w.thumb ? `<img src="${esc(w.thumb)}" alt="" loading="lazy">` : `<span class="img">${esc(w.kind)}</span>`}
      <span class="t" title="${esc(w.title)}">${esc(w.title)}</span></button>`).join('')
    + '<button class="card add"><b aria-hidden="true">+</b>Add files</button>';
  side(S.wallpapers.find(w => w.id === cur));
}

function side(w) {
  side.w = w;
  const G = w && S.permissions[w.id];
  $('grantsBox').hidden = !G;
  $('grants').innerHTML = G ? Object.keys(GRANTS).filter(k => G.asks[k]).map(k =>
    `<label class="row"><span>${GRANTS[k]}</span><input type="checkbox" class="sw" data-grant="${k}" ${G.has[k] ? 'checked' : ''}></label>`).join('') : '';
  const P = (w && w.props) || {};
  $('propsBox').hidden = !Object.keys(P).length;
  if (!w) return;
  const vals = S.values[w.id] || {};
  let h = '';
  side.keys = Object.keys(P);
  side.keys.forEach((k, n) => {
    // Controls refer to a setting by its position, so any setting name is safe in them.
    const p = P[k], v = vals[k] ?? p.value, id = 'p_' + n, at = `id="${id}" data-n="${n}"`;
    switch (p.type) {
      case 'slider': h += `<label class="p" for="${id}">${esc(p.text)} <b id="${id}_v">${esc(v)}</b></label>
        <input type="range" ${at} min="${esc(p.min)}" max="${esc(p.max)}" step="${esc(p.step || 1)}" value="${esc(v)}">`; break;
      case 'checkbox': h += `<label class="row"><span>${esc(p.text)}</span><input type="checkbox" class="sw" ${at} ${v ? 'checked' : ''}></label>`; break;
      case 'dropdown': h += `<label class="p" for="${id}">${esc(p.text)}</label><select ${at}>${(p.items || []).map((t, i) =>
          `<option value="${i}" ${i == v ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>`; break;
      case 'color': h += `<label class="row"><span>${esc(p.text)}</span><input type="color" ${at} value="${esc(v)}"></label>`; break;
      case 'textbox': h += `<label class="p" for="${id}">${esc(p.text)}</label><input type="text" ${at} value="${esc(v)}">`; break;
      case 'button': h += `<div class="row"><button data-press="${n}">${esc(p.value || p.text)}</button></div>`; break;
      case 'label': h += `<p>${esc(p.value)}</p>`; break;
    }
  });
  $('side').innerHTML = h + '<div class="row"><button data-reset="1">Reset to defaults</button></div>';
}

function prop(n, el) {
  const k = side.keys[n], p = side.w.props[k];
  const value = p.type === 'checkbox' ? el.checked : (p.type === 'slider' || p.type === 'dropdown') ? +el.value : el.value;
  send({cmd: 'prop', id: side.w.id, key: k, value});
}

send({cmd: 'ready'});
