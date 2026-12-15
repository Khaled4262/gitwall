// The control panel. gitwall calls render(state) with everything it shows, and the page sends it
// messages such as {cmd: 'set', display, id}. The page may not run inline handlers, so generated
// controls carry data attributes that the listeners below read.
let S = null, sel = '*';
const $ = id => document.getElementById(id);
const send = m => window.ipc.postMessage(JSON.stringify(m));
const esc = s => String(s).replace(/[&<>"']/g, c => '&#' + c.charCodeAt(0) + ';');
const on = (el, type, f) => el.addEventListener(type, f);
// The live data a web wallpaper can ask for, by the names gitwall gives them.
const GRANTS = {internet: 'The internet', system: 'How busy the PC is', music: 'The song playing', audio: 'Sound levels'};

for (const el of document.querySelectorAll('.opt')) on(el, 'change', () => send({cmd: 'opt', key: el.id, value: el.checked}));
on($('brightness'), 'input', e => send({cmd: 'opt', key: 'brightness', value: +e.target.value}));
on($('addUrl'), 'click', () => { const u = prompt('Website address'); if (u) send({cmd: 'addUrl', url: u}); });
on($('folder'), 'click', () => send({cmd: 'folder'}));
on($('desktopShortcut'), 'click', e => { send({cmd: 'desktopShortcut'}); e.target.textContent = 'Added'; });
on($('remove'), 'click', () => {
  if (confirm('Remove gitwall from this PC? It quits, and its shortcuts, its start with Windows and its data in ' +
      'AppData go. The wallpapers you added and your settings stay in the gitwall folder: delete that folder to ' +
      'remove them too.')) send({cmd: 'remove'});
});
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

function render(state) {
  S = state;
  if (sel !== '*' && !S.displays.some(d => d.name === sel)) sel = '*';
  for (const k of ['paused', 'pauseOnCover', 'pauseOnBattery', 'autostart', 'icons', 'clock', 'calendar', 'mouse']) $(k).checked = S[k];
  $('version').textContent = 'v' + S.version;
  if (document.activeElement !== $('brightness')) $('brightness').value = S.brightness;
  const choices = (list, now) => list.map(([v, t]) => `<button class="${now === v ? 'on' : ''}" data-v="${v}">${t}</button>`).join('');
  $('fps').innerHTML = choices([[30, '30'], [60, '60'], [120, '120'], [0, 'Max']], S.fps);
  $('rotate').innerHTML = choices([[0, 'Never'], [15, '15 min'], [60, 'Hourly'], [1440, 'Daily']], S.rotate);
  const chips = S.displays.length > 1 ? [{name: '*', label: 'All displays'}, ...S.displays] : [];
  $('displays').innerHTML = chips.map(d =>
    `<button class="${d.name === sel ? 'on' : ''}" data-name="${esc(d.name)}">${esc(d.label)}</button>`).join('');
  const cur = (S.displays.find(d => d.name === sel) || S.displays[0] || {}).wallpaper;
  $('grid').innerHTML = S.wallpapers.map((w, i) => `<div class="card ${w.id === cur ? 'on' : ''}" data-i="${i}">
      ${w.kind === 'video' && w.thumb ? `<video src="${esc(w.thumb)}#t=1" muted preload="metadata"></video>`
        : `<div class="img" style="${w.thumb ? `background-image:url('${esc(w.thumb)}')` : ''}">${w.thumb ? '' : w.kind}</div>`}
      <div class="t" title="${esc(w.title)}">${esc(w.title)}</div></div>`).join('')
    + '<div class="card add"><b>+</b>Add files</div>';
  side(S.wallpapers.find(w => w.id === cur));
}

function side(w) {
  side.w = w;
  const G = w && S.permissions[w.id];
  $('grantsBox').style.display = G ? '' : 'none';
  $('grants').innerHTML = G ? Object.keys(GRANTS).filter(k => G.asks[k]).map(k =>
    `<div class="row"><span>${GRANTS[k]}</span><input type="checkbox" class="sw" data-grant="${k}" ${G.has[k] ? 'checked' : ''}></div>`).join('') : '';
  const P = (w && w.props) || {};
  $('propsBox').style.display = Object.keys(P).length ? '' : 'none';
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
      case 'checkbox': h += `<div class="row"><span>${esc(p.text)}</span><input type="checkbox" class="sw" ${at} ${v ? 'checked' : ''}></div>`; break;
      case 'dropdown': h += `<label class="p" for="${id}">${esc(p.text)}</label><select ${at}>${(p.items || []).map((t, i) =>
          `<option value="${i}" ${i == v ? 'selected' : ''}>${esc(t)}</option>`).join('')}</select>`; break;
      case 'color': h += `<div class="row"><span>${esc(p.text)}</span><input type="color" ${at} value="${esc(v)}"></div>`; break;
      case 'textbox': h += `<label class="p" for="${id}">${esc(p.text)}</label><input type="text" ${at} value="${esc(v)}">`; break;
      case 'button': h += `<div class="row"><button data-press="${n}">${esc(p.value || p.text)}</button></div>`; break;
      case 'label': h += `<p class="muted">${esc(p.value)}</p>`; break;
    }
  });
  $('side').innerHTML = h + '<p><button data-reset="1">Reset to defaults</button></p>';
}

function prop(n, el) {
  const k = side.keys[n], p = side.w.props[k];
  const value = p.type === 'checkbox' ? el.checked : (p.type === 'slider' || p.type === 'dropdown') ? +el.value : el.value;
  send({cmd: 'prop', id: side.w.id, key: k, value});
}

send({cmd: 'ready'});
