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
const MARKS = [30, 60, 120, 240], MAX_FPS = 240;
const GRANTS = {internet: 'The internet', system: 'How busy the PC is', music: 'The song playing', audio: 'Sound levels', volume: 'Your PC\'s volume'};

for (const el of document.querySelectorAll('.opt')) on(el, 'change', () => send({cmd: 'opt', key: el.id, value: el.checked}));
on($('legal'), 'click', e => { const b = e.target.closest('button'); if (b) send({cmd: 'legal', doc: b.dataset.doc}); });
on($('docClose'), 'click', () => { $('doc').hidden = true; });
// Keep controls usable throughout the tour. Never change a preference for a demo.
let tourStep = -1, offered = false, previousSection, previousScroll;
function tourSteps() {
  const steps = [['grid', 'Pick a wallpaper', side.w ? 'Try a tile to switch instantly. You’re showing ' + side.w.title + '.' : 'Select a tile or use Add files to bring in a wallpaper.']];
  if (S.displays.length > 1) steps.push(['displays', 'Choose a screen', 'Choose a display to show the wallpaper there alone, or All displays to fill every screen.']);
  return steps.concat([
    ['paused', 'Pause and resume', S.paused ? 'Press Play to resume your wallpapers.' : 'Press Pause to stop motion across all displays. The button beside it changes the panel theme.'],
    ['fps', 'Adjust motion', 'Try 30 fps to save power or 60 for smoother motion. Use the slider below it to dim the wallpaper.'],
    ['mouse', 'Try the desktop', 'Turn on mouse interaction to explore PC components, make ripples in Koi Pond or drag the volume knob on Vinyl.'],
    $('grantsBox').hidden ? ['pauseOnCover', 'Save power', 'Pause behind full-screen apps or on battery. Web wallpaper permissions also appear here when available.']
      : ['grantsBox', 'Control access', 'Added web wallpapers start offline. Use these switches to decide what this page can access.'],
    ['cmdk', 'Find a command', 'Press Ctrl K and type a few letters to find a setting or wallpaper. Replay this tour anytime below the tiles.'],
  ]);
}
function showStep(index, move = true) {
  const steps = tourSteps();
  if (index >= steps.length) return endTour();
  tourStep = Math.max(0, index);
  const [id, title, text] = steps[tourStep], control = $(id);
  const target = control.closest('.row') || control;
  document.querySelector('.tourTarget')?.classList.remove('tourTarget');
  target.classList.add('tourTarget');
  $('tour').hidden = false;
  $('tourCount').textContent = (tourStep + 1) + ' / ' + steps.length;
  $('tourTitle').textContent = title;
  if ($('tourText').textContent !== text) $('tourText').textContent = text;
  $('tourBack').disabled = !tourStep;
  $('tourNext').textContent = tourStep === steps.length - 1 ? 'Finish' : 'Next';
  if (!move) return;
  const section = target.closest('details');
  if (section) section.open = true;
  $('tourNext').focus({preventScroll: true});
  positionStep();
}
function positionStep() {
  const target = document.querySelector('.tourTarget');
  if (!target) return;
  const space = $('tour').offsetHeight + 32;
  document.body.style.setProperty('--tour-space', space + 'px');
  const rect = target.getBoundingClientRect();
  window.scrollBy({top: rect.top - Math.max(12, (innerHeight - space - rect.height) / 2), behavior: 'instant'});
}
function startTour() {
  if (!S || tourStep >= 0) return;
  offered = true;
  previousSection = document.querySelector('details[open]');
  previousScroll = scrollY;
  showStep(0);
}
function endTour() {
  tourStep = -1;
  $('tour').hidden = true;
  document.querySelector('.tourTarget')?.classList.remove('tourTarget');
  for (const section of document.querySelectorAll('details')) section.open = section === previousSection;
  $('startTour').focus({preventScroll: true});
  scrollTo(0, previousScroll);
  if (!S.tourSeen) send({cmd: 'opt', key: 'tourSeen', value: true});
}
on($('startTour'), 'click', startTour);
on($('skipTour'), 'click', endTour);
on($('tourNext'), 'click', () => showStep(tourStep + 1));
on($('tourBack'), 'click', () => showStep(tourStep - 1));
on(window, 'resize', positionStep);
new ResizeObserver(positionStep).observe($('tour'));
on($('paused'), 'click', () => send({cmd: 'opt', key: 'paused', value: !S.paused}));
on($('theme'), 'click', () => send({cmd: 'opt', key: 'theme', value: dark() ? 'light' : 'dark'}));
on($('brightness'), 'input', e => { dial(e.target); send({cmd: 'opt', key: 'brightness', value: +e.target.value}); });
on($('folder'), 'click', () => send({cmd: 'folder'}));
on($('desktopShortcut'), 'click', e => { send({cmd: 'desktopShortcut'}); e.target.textContent = 'Added'; });
hold($('remove'), () => send({cmd: 'remove'}));
hold($('quit'), () => send({cmd: 'quit'}));
on($('rotate'), 'click', e => { const b = e.target.closest('button'); if (b) send({cmd: 'opt', key: 'rotate', value: +b.dataset.v}); });
// The frame-rate dial clings to its marks: 30, 60, 120 and Max (the right end).
on($('fps'), 'input', e => {
  const near = MARKS.find(m => Math.abs(m - e.target.value) <= 6);
  if (near) e.target.value = near;
  dial(e.target);
});
on($('fps'), 'change', e => send({cmd: 'opt', key: 'fps', value: +e.target.value === MAX_FPS ? 0 : +e.target.value}));
on($('displays'), 'click', e => {
  const b = e.target.closest('button');
  if (b) { sel = b.dataset.name; send({cmd: 'show', display: sel, id: (S.displays.find(d => d.wallpaper) || {}).wallpaper || S.wallpapers[0]?.id}); }
});
on($('grid'), 'click', e => {
  const card = e.target.closest('.card');
  if (card && card.dataset.i) send({cmd: 'set', display: sel, id: S.wallpapers[+card.dataset.i].id});
  else if (card) send({cmd: 'add'});
});
on($('grants'), 'change', e => send({cmd: 'grant', id: side.w.id, key: e.target.dataset.grant, value: e.target.checked}));
on($('side'), 'change', e => { if (e.target.dataset.n) prop(+e.target.dataset.n, e.target); });
on($('side'), 'input', e => { const out = $(e.target.id + '_v'); if (out) out.textContent = e.target.value; });
on($('side'), 'click', e => {
  const b = e.target.closest('button');
  if (b && b.dataset.press) send({cmd: 'prop', id: side.w.id, key: side.keys[+b.dataset.press], value: true, once: true});
  else if (b && b.dataset.reset) send({cmd: 'reset', id: side.w.id});
});
// Esc closes the command box, or else a document, then the walkthrough or the open section.
on(document, 'keydown', e => {
  if (e.key !== 'Escape' || !$('palette').hidden) return;
  if (!$('doc').hidden) { $('doc').hidden = true; return; }
  if (tourStep >= 0) { endTour(); return; }
  const open = document.querySelector('details[open]');
  if (open) { open.open = false; open.querySelector('summary').focus(); }
});

// Whether the panel is showing its dark colors, whichever way the theme was chosen.
const dark = () => S.theme === 'dark' || (S.theme === 'auto' && matchMedia('(prefers-color-scheme: dark)').matches);

// Brightness and frame rate: the fill follows the dot, and a label says what it is set to.
function dial(input) {
  const {min, max, value} = input;
  input.style.setProperty('--fill', (value - min) / (max - min) * 100 + '%');
  if (input.id === 'fps') $('fpsv').textContent = +value === MAX_FPS ? 'Max' : value + ' fps';
  else if (input.id === 'brightness') $('brightnessv').textContent = Math.round(value * 100) + '%';
}

// Marks under the frame-rate dial, each centred on where the dot sits at that rate.
for (const m of MARKS) {
  const mark = document.createElement('span'), at = (m - 30) / (MAX_FPS - 30);
  mark.textContent = m === MAX_FPS ? 'Max' : m;
  mark.style.left = at * 100 + '%';
  mark.style.translate = -at * 100 + '% 0';
  $('marks').append(mark);
}

// Switches can be dragged as well as clicked. The dot follows the pointer with resistance, slow at
// either end and quick through the middle, and lands on the side it is nearer to when let go.
{
  let drag = null, caught = false;
  const sw = e => e.target.closest && e.target.closest('.sw');
  on(document, 'pointerdown', e => {
    const el = sw(e);
    if (el && !e.button) drag = {el, x: e.clientX, from: el.checked ? 1 : 0, at: null};
  });
  on(document, 'pointermove', e => {
    if (!drag || (drag.at === null && Math.abs(e.clientX - drag.x) < 4)) return;
    drag.at = Math.min(1, Math.max(0, drag.from + (e.clientX - drag.x) / 18));
    drag.el.classList.add('drag');
    drag.el.style.setProperty('--p', drag.at * drag.at * (3 - 2 * drag.at));
  });
  const end = e => {
    if (!drag) return;
    const {el, at} = drag;
    drag = null;
    el.classList.remove('drag');
    el.style.removeProperty('--p');
    if (at === null || e.type === 'pointercancel') return;
    caught = true;
    if (el.checked !== at > 0.5) { el.checked = at > 0.5; el.dispatchEvent(new Event('change', {bubbles: true})); }
  };
  on(document, 'pointerup', end); on(document, 'pointercancel', end);
  // The click that ends a drag must not flip the switch again.
  on(document, 'click', e => { if (caught && sw(e)) e.preventDefault(); caught = false; }, true);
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
  // Whether `el`, or what it sits in, can still scroll by `dy`.
  const scrolls = (el, dy) => {
    for (; el; el = el.parentElement) {
      const room = el.scrollHeight - el.clientHeight;
      if (room > 1 && (dy < 0 ? el.scrollTop > 0 : el.scrollTop < room - 1) && el !== document.body && el !== document.documentElement) return true;
    }
    const page = document.scrollingElement;
    return dy < 0 ? page.scrollTop > 0 : page.scrollTop < page.scrollHeight - page.clientHeight - 1;
  };
  on(window, 'wheel', e => {
    if (still.matches || scrolls(e.target, e.deltaY)) return;
    pull = Math.max(-60, Math.min(60, pull - e.deltaY * 0.2 * (1 - Math.abs(pull) / 72)));
    $('page').classList.add('pull');
    $('page').style.translate = `0 ${pull}px`;
    clearTimeout(settle);
    settle = setTimeout(() => { pull = 0; $('page').classList.remove('pull'); $('page').style.translate = ''; }, 140);
  }, {passive: true});
}

// A document gitwall carries inside the exe, sent when asked for: the large ones stay out of the state.
function showDoc(title, text) {
  $('docTitle').textContent = title;
  $('docText').textContent = text;
  $('docText').scrollTop = 0;
  $('doc').hidden = false;
  $('docClose').focus();
}

function render(state) {
  S = state;
  document.documentElement.dataset.theme = S.theme;
  // The display the wallpaper is on: all, or the one that has it alone. Otherwise the last pick.
  const lit = S.displays.filter(d => d.wallpaper);
  if (lit.length === S.displays.length && new Set(lit.map(d => d.wallpaper)).size === 1) sel = '*';
  else if (lit.length === 1) sel = lit[0].name;
  else if (sel !== '*' && !S.displays.some(d => d.name === sel)) sel = '*';
  for (const k of ['pauseOnCover', 'pauseOnBattery', 'autostart', 'icons', 'clock', 'calendar', 'mouse']) $(k).checked = S[k];
  // One clear primary action: Resume, while paused.
  $('paused').classList.toggle('resume', S.paused);
  $('paused').setAttribute('aria-label', S.paused ? 'Resume' : 'Pause');
  $('theme').classList.toggle('light', !dark());
  $('theme').setAttribute('aria-label', dark() ? 'Switch to light theme' : 'Switch to dark theme');
  $('version').textContent = 'v' + S.version;
  for (const [input, value] of [[$('brightness'), S.brightness], [$('fps'), S.fps || MAX_FPS]]) {
    if (document.activeElement !== input) { input.value = value; dial(input); }
  }
  const choices = (list, now) => list.map(([v, t]) => `<button aria-pressed="${now === v}" data-v="${v}">${t}</button>`).join('');
  $('rotate').innerHTML = choices([[0, 'Off'], [60, '1 hour'], [180, '3 hours'], [1440, '24 hours']], S.rotate);
  const chips = S.displays.length > 1 ? [{name: '*', label: 'All displays'}, ...S.displays] : [];
  $('displays').innerHTML = chips.map(d =>
    `<button aria-pressed="${d.name === sel}" data-name="${esc(d.name)}">${esc(d.label)}</button>`).join('');
  const cur = (S.displays.find(d => d.name === sel) || lit[0] || {}).wallpaper;
  $('grid').innerHTML = S.wallpapers.map((w, i) => `<button class="card" aria-pressed="${w.id === cur}" data-i="${i}">
      ${w.kind === 'video' && w.thumb ? `<video src="${esc(w.thumb)}#t=1" muted preload="metadata"></video>`
        : w.thumb ? `<img src="${esc(w.thumb)}" alt="" loading="lazy">` : `<span class="img">${esc(w.kind)}</span>`}
      <span class="t" title="${esc(w.title)}">${esc(w.title)}</span></button>`).join('')
    + '<button class="card add"><b aria-hidden="true">+</b>Add files</button>';
  side(S.wallpapers.find(w => w.id === cur));
  if (!offered && !S.tourSeen) startTour();
  else if (tourStep >= 0) showStep(tourStep, false);
}

function side(w) {
  side.w = w;
  const G = w && Object.hasOwn(S.permissions, w.id) && S.permissions[w.id];
  $('grantsBox').hidden = !G;
  $('grants').innerHTML = G ? Object.keys(GRANTS).filter(k => G.asks[k]).map(k =>
    `<label class="row"><span>${GRANTS[k]}</span><input type="checkbox" class="sw" data-grant="${k}" ${G.has[k] ? 'checked' : ''}></label>`).join('') : '';
  const P = (w && w.props) || {};
  $('sideBox').hidden = !Object.keys(P).length;
  if (!w) return;
  $('sideTitle').textContent = w.title + ' settings';
  const vals = S.values[w.id] || {};
  let h = '';
  side.keys = Object.keys(P);
  side.keys.forEach((k, n) => {
    // Controls refer to a setting by its position, so any setting name is safe in them.
    const p = P[k];
    if (!p || (p.type === 'dropdown' && !Array.isArray(p.items))) return;
    const v = vals[k] ?? p.value, id = 'p_' + n, at = `id="${id}" data-n="${n}"`;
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

// The command box (Ctrl K): everything in the panel, reachable from the keyboard.
{
  let list = [], shown = [], at = 0, back = null;
  const toggle = (key, name) => [`Turn ${name} ${S[key] ? 'off' : 'on'}`, () => send({cmd: 'opt', key, value: !S[key]})];
  const commands = () => [
    [S.paused ? 'Resume' : 'Pause', () => send({cmd: 'opt', key: 'paused', value: !S.paused})],
    [dark() ? 'Switch to light theme' : 'Switch to dark theme', () => send({cmd: 'opt', key: 'theme', value: dark() ? 'light' : 'dark'})],
    ...(S.displays.length > 1 ? [['All displays', '*'], ...S.displays.map(d => [d.label, d.name])].map(([t, name]) =>
      [`Show on ${t}`, () => { sel = name; send({cmd: 'show', display: name, id: (S.displays.find(d => d.wallpaper) || {}).wallpaper || S.wallpapers[0]?.id}); }]) : []),
    ...S.wallpapers.map(w => [`Wallpaper: ${w.title}`, () => send({cmd: 'set', display: sel, id: w.id})]),
    ...[30, 60, 120, 0].map(f => [`Frame rate: ${f || 'Max'}${f ? ' fps' : ''}`, () => send({cmd: 'opt', key: 'fps', value: f})]),
    ['Brightness up', () => send({cmd: 'opt', key: 'brightness', value: Math.min(1, +(S.brightness + 0.1).toFixed(2))})],
    ['Brightness down', () => send({cmd: 'opt', key: 'brightness', value: Math.max(0.1, +(S.brightness - 0.1).toFixed(2))})],
    toggle('icons', 'desktop icons'), toggle('clock', 'the clock'), toggle('calendar', 'the calendar'), toggle('mouse', 'mouse reaction'),
    toggle('pauseOnCover', 'pause behind full-screen apps'), toggle('pauseOnBattery', 'pause on battery'), toggle('autostart', 'start with Windows'),
    ...[[0, 'Off'], [60, '1 hour'], [180, '3 hours'], [1440, '24 hours']].map(([m, t]) => [`Change wallpaper: ${t}`, () => send({cmd: 'opt', key: 'rotate', value: m})]),
    ['Take a tour', startTour],
    ['Open the wallpaper folder', () => send({cmd: 'folder'})],
    ['Add wallpaper files', () => send({cmd: 'add'})],
    ['Add a desktop shortcut', () => send({cmd: 'desktopShortcut'})],
    ['Open wallpaper settings', () => section($('settingsBox'))],
    ['Open more settings', () => section($('settingsBox').nextElementSibling)],
    ['Quit gitwall', () => send({cmd: 'quit'})],
  ];
  const section = d => { d.open = true; d.querySelector('summary').focus(); };
  const draw = () => {
    const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
    shown = list.filter(([t]) => words.every(w => t.toLowerCase().includes(w)));
    at = Math.min(at, Math.max(0, shown.length - 1));
    $('cmds').innerHTML = shown.map(([t], i) => `<li role="option" id="c${i}" aria-selected="${i === at}" data-i="${i}">${esc(t)}</li>`).join('');
    $('q').setAttribute('aria-activedescendant', shown.length ? 'c' + at : '');
    const li = $('cmds').children[at];
    if (li) li.scrollIntoView({block: 'nearest'});
  };
  const close = () => { $('palette').hidden = true; if (back) back.focus(); };
  const run = i => { const f = shown[i]; if (!f) return; close(); f[1](); };
  const open = () => {
    if (!S) return;
    back = document.activeElement; list = commands(); at = 0;
    $('q').value = '';
    $('palette').hidden = false;
    draw(); $('q').focus();
  };
  on($('cmdk'), 'click', open);
  on($('q'), 'input', () => { at = 0; draw(); });
  on($('cmds'), 'click', e => { const li = e.target.closest('li'); if (li) run(+li.dataset.i); });
  on($('palette'), 'pointerdown', e => { if (e.target === $('palette')) close(); });
  on(document, 'keydown', e => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); $('palette').hidden ? open() : close(); return; }
    if ($('palette').hidden) return;
    const step = {ArrowDown: 1, ArrowUp: -1}[e.key];
    if (step) { e.preventDefault(); at = (at + step + shown.length) % (shown.length || 1); draw(); }
    else if (e.key === 'Enter') { e.preventDefault(); run(at); }
    else if (e.key === 'Escape') { e.preventDefault(); close(); }
    else if (e.key === 'Tab') { e.preventDefault(); $('q').focus(); }
  });
}

function prop(n, el) {
  const k = side.keys[n], p = side.w.props[k];
  const value = p.type === 'checkbox' ? el.checked : (p.type === 'slider' || p.type === 'dropdown') ? +el.value : el.value;
  send({cmd: 'prop', id: side.w.id, key: k, value});
}

send({cmd: 'ready'});
