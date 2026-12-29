// The control panel. gitwall calls render(state) with everything it shows, notify(text) when
// something went wrong and showDoc(title, text); the page sends it messages such as
// {cmd: 'set', display, id}. Wallpapers name themselves and their settings, so their words only go
// in as text, never as markup.
let S = null, sel = null; // the state, and the display to change: its name, or * for all of them
const $ = id => document.getElementById(id);
const send = m => window.ipc.postMessage(JSON.stringify(m));
const opt = (key, value) => send({cmd: 'opt', key, value});
const on = (target, type, f, o) => target.addEventListener(type, f, o);
// Writing the same text again would lay it out again.
const say = (n, text) => { if (n.textContent !== String(text)) n.textContent = text; };
const el = (tag, props, ...kids) => { const n = Object.assign(document.createElement(tag), props); n.append(...kids); return n; };
const still = matchMedia('(prefers-reduced-motion: reduce)');
const inside = (r, e) => e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;

const KINDS = {web: 'Web page', video: 'Video', image: 'Animation', url: 'Website', picture: 'Picture', shader: 'Shader', scene: 'Scene'};
const MARKS = [30, 60, 120, 240], MAX_FPS = 240;
// What a web wallpaper can be allowed, by the names gitwall gives it.
const GRANTS = {
  internet: ['Internet', 'Reach websites, not your network or PC'],
  system: ['PC activity', 'Names and load of your PC\'s parts'],
  music: ['Now playing', 'Title, artist and cover of the song'],
  audio: ['Sound levels', 'How loud your PC is, never the mic'],
  volume: ['Volume control', 'Read and change your PC\'s volume'],
};

const wall = id => S.wallpapers.find(w => w.id === id);
const targets = () => S.displays.filter(d => sel === '*' || d.name === sel);
const current = () => targets().map(d => wall(d.wallpaper)).find(Boolean);
const dark = () => S.theme === 'dark' || (S.theme === 'auto' && matchMedia('(prefers-color-scheme: dark)').matches);
const alike = () => new Set(S.displays.map(d => d.wallpaper)).size === 1;

function render(state) {
  const first = !S;
  S = state;
  if (sel !== '*' && !S.displays.some(d => d.name === sel)) sel = alike() ? '*' : S.displays[0]?.name;
  draw();
  if (first && !S.tourSeen) startTour();
}

function draw() {
  document.documentElement.dataset.theme = S.theme;
  drawDesk();
  drawNow();
  drawShelf();
  drawOwn();
  for (const input of document.querySelectorAll('.opt')) put(input, S[input.id]);
  put($('brightness'), S.brightness);
  put($('fps'), S.fps || MAX_FPS);
  for (const id of ['rotate', 'theme']) for (const b of $(id).children) b.ariaPressed = b.dataset.v === String(S[id]);
  say($('version'), 'Version ' + S.version);
  if (step >= 0) aim();
}

/* The desk */

// A wallpaper's picture: its preview, a video's first second, or colors of its own.
function art(w) {
  const blank = () => {
    const n = el('span', {className: 'art blank', textContent: KINDS[w.kind]});
    n.style.setProperty('--hue', hue(w));
    return n;
  };
  if (!w.thumb) return blank();
  const n = w.kind === 'video' ? el('video', {src: w.thumb + '#t=1', muted: true, preload: 'metadata'}) : el('img', {src: w.thumb, alt: ''});
  n.className = 'art';
  n.onerror = () => {
    const b = blank();
    for (const lamp of lamps) if (lamp.art === n) lamp.art = b;
    n.replaceWith(b);
    relight();
  };
  n.onload = n.onloadeddata = n.onseeked = () => { if ([...lamps].some(lamp => lamp.art === n)) relight(); };
  return n;
}
const hue = w => [...w.id].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 7);

const screens = new Map(); // display name -> its model on the desk
let placed = '';
function drawDesk() {
  const D = S.displays, left = Math.min(...D.map(d => d.x)), top = Math.min(...D.map(d => d.y));
  const W = Math.max(...D.map(d => d.x + d.w)) - left, H = Math.max(...D.map(d => d.y + d.h)) - top;
  Object.assign($('desk').style, {width: `min(84cqw, ${86 * W / H}cqh)`, aspectRatio: W / H});
  for (const [name, s] of screens) if (!D.some(d => d.name === name)) { s.node.remove(); s.lamp.goal = 0; screens.delete(name); }
  D.forEach((d, i) => {
    let s = screens.get(d.name);
    if (!s) {
      s = {node: $('screen').content.firstElementChild.cloneNode(true)};
      on(s.node, 'click', () => { sel = d.name; draw(); });
      screens.set(d.name, s);
      $('desk').append(s.node);
    }
    const w = wall(d.wallpaper), part = c => s.node.querySelector(c), gap = D.length > 1 ? 16 : 0;
    Object.assign(s.node.style, {
      left: `calc(${(d.x - left) / W * 100}% + ${gap / 2}px)`, top: `calc(${(d.y - top) / H * 100}% + ${gap / 2}px)`,
      width: `calc(${d.w / W * 100}% - ${gap}px)`, height: `calc(${d.h / H * 100}% - ${gap}px)`,
    });
    s.node.ariaPressed = D.length > 1 && (sel === '*' || sel === d.name);
    s.node.ariaLabel = `${d.label}: ${w ? w.title : 'no wallpaper'}`;
    s.node.classList.toggle('none', !w);
    say(part('.num'), D.length > 1 ? i + 1 : '');
    part('.dim').style.opacity = w ? 1 - S.brightness * (S.paused ? 0.5 : 1) : 0;
    part('.shortcuts').classList.toggle('off', !S.icons || !d.primary);
    part('.pointer').classList.toggle('off', !S.mouse || !d.primary || !w);
    part('.cards').classList.toggle('off', !d.primary || !w);
    part('.cards b').hidden = !S.clock;
    if (S.clock) say(part('.cards b'), new Date().toLocaleTimeString([], {hour: 'numeric', minute: '2-digit'}).replace(/ ?[AP]M/i, ''));
    part('.cards i').hidden = !S.calendar;
    if (s.id !== d.wallpaper) hang(s, w, d.wallpaper);
  });
  // Where the light falls depends on where the displays stand, and its color on the wall's.
  const place = JSON.stringify([D.map(d => [d.x, d.y, d.w, d.h]), dark()]);
  if (place !== placed) { placed = place; relight(); }
  glow();
}

// Put `w` on screen `s`: the new picture fades in over the old one, and so does its light.
function hang(s, w, id) {
  const old = s.lamp;
  s.id = id;
  s.lamp = {screen: s.node, w, art: w && art(w), on: 0, goal: w ? 1 : 0};
  lamps.add(s.lamp);
  if (old) old.goal = 0;
  if (w) s.node.firstChild.append(s.lamp.art);
  s.node.firstChild.animate([{}, {}], still.matches ? 0 : 450).onfinish = () => old?.art?.remove();
  s.lamp.art?.animate([{opacity: 0}, {opacity: 1}], still.matches ? 0 : 450);
}

// The light the screens throw on the wall: a blurred copy of each, drawn small and stretched over
// the panel, which costs next to nothing. The copies are kept, and the light is drawn only while
// something changes.
const lamps = new Set(), light = $('light').getContext('2d'), {width: LW, height: LH} = light.canvas;
let level = 0, last = 0, frame = 0, fade = null;
function glow() {
  frame ||= requestAnimationFrame(now => { last = now; shine(now); });
}
// Blur the pictures again: one has loaded, the displays have moved, or the wall has changed color.
function relight() {
  fade = null;
  for (const lamp of lamps) lamp.halos = null;
  if (S) glow();
}
// A lamp's light, close around its screen and wide over the wall.
function halos({screen, art, w}) {
  const r = screen.getBoundingClientRect(), kx = LW / innerWidth, ky = LH / innerHeight;
  return [[1.15, 6], [2.4, 20]].map(([grow, blur]) => {
    const g = new OffscreenCanvas(LW, LH).getContext('2d'), bw = r.width * kx * grow, bh = r.height * ky * grow;
    const box = [(r.x + r.width / 2) * kx - bw / 2, (r.y + scrollY + r.height / 2) * ky - bh / 2, bw, bh];
    g.filter = `blur(${blur}px) saturate(1.5) brightness(${dark() ? 1.15 : 2.1})`;
    if (art.naturalWidth || art.videoWidth) g.drawImage(art, ...box);
    else if (art.textContent) { g.fillStyle = `oklch(.5 .14 ${hue(w)})`; g.fillRect(...box); }
    return g.canvas;
  });
}
function shine(now) {
  const step = still.matches ? 1 : (now - last) / 700, goal = S.brightness * (S.paused ? 0.35 : 1);
  const ease = (from, to) => from + Math.max(-step, Math.min(step, to - from));
  // On a white wall by day, light only tints: paler, and less of it.
  const strength = dark() ? 1 : 0.6;
  last = now;
  if (fade && level === goal && [...lamps].every(lamp => lamp.halos && lamp.on === lamp.goal)) { frame = 0; return; }
  level = ease(level, goal);
  let busy = level !== goal;
  light.globalCompositeOperation = 'lighter';
  light.clearRect(0, 0, LW, LH);
  for (const lamp of lamps) {
    lamp.on = ease(lamp.on, lamp.goal);
    busy ||= lamp.on !== lamp.goal;
    if (!lamp.on && !lamp.goal) { lamps.delete(lamp); continue; }
    light.globalAlpha = level * lamp.on * 0.6 * strength;
    for (const halo of lamp.halos ??= halos(lamp)) light.drawImage(halo, 0, 0);
  }
  // The light fades behind the title bar and the title, so a bright wallpaper leaves them readable.
  if (!fade) {
    fade = light.createLinearGradient(0, 0, 0, LH);
    for (const [at, alpha] of [[48 / innerHeight, 0.6], [0.22, 1], [0.55, 1], [0.78, 0.4]]) fade.addColorStop(at, `rgb(0 0 0/${alpha})`);
  }
  light.globalCompositeOperation = 'destination-in';
  light.globalAlpha = 1;
  light.fillStyle = fade;
  light.fillRect(0, 0, LW, LH);
  frame = busy ? requestAnimationFrame(shine) : 0;
}
on(window, 'resize', () => { if (S) { relight(); aim(); } });
setInterval(() => { if (S?.clock) drawDesk(); }, 20000);

/* What is showing, and the wallpapers to choose from */

function drawNow() {
  const here = S.displays.find(d => d.name === sel), many = S.displays.length > 1;
  const playing = targets().filter(d => wall(d.wallpaper)), titles = [...new Set(playing.map(d => wall(d.wallpaper).title))];
  const on = playing.length ? playing : targets();
  const place = many ? ` on ${on.length === S.displays.length ? 'all displays' : on.map(d => d.label).join(' and ')}` : '';
  say($('title'), titles.join(' + ') || 'No wallpaper');
  say($('where'), titles.length ? (S.paused ? 'Paused' : 'Playing') + place : `Choose one to play${place}`);
  $('paused').classList.toggle('play', S.paused);
  $('paused').ariaLabel = $('paused').title = S.paused ? 'Resume wallpapers' : 'Pause wallpapers';
  $('all').hidden = !many;
  $('all').ariaPressed = sel === '*';
  $('only').hidden = !here || !titles.length || !S.displays.some(d => d !== here && wall(d.wallpaper));
  say($('only'), here ? `Only on ${here.label}` : '');
}

let shelved = '';
function drawShelf() {
  const key = JSON.stringify(S.wallpapers.map(w => [w.id, w.title, w.thumb, w.kind, w.url])), add = $('add'), focused = document.activeElement;
  if (key !== shelved) {
    shelved = key;
    $('shelf').replaceChildren(...S.wallpapers.map(w => {
      // A website can carry any title and picture, so it says what it is.
      const site = w.kind === 'url' ? URL.parse(w.url)?.host ?? w.url.split('/')[2] : '';
      const card = el('button', {className: 'card', title: site ? `${w.title} (website: ${site})` : w.title},
        el('span', {className: 'pic'}, art(w), el('span', {className: 'on'})), el('span', {className: 'name', textContent: w.title}),
        ...site ? [el('small', {className: 'site', textContent: `Website · ${site}`})] : []);
      card.dataset.id = w.id;
      return card;
    }), add);
    if (focused === add) add.focus();
  }
  for (const card of $('shelf').querySelectorAll('[data-id]')) {
    const uses = S.displays.flatMap((d, i) => d.wallpaper === card.dataset.id ? i + 1 : []);
    const badge = card.querySelector('.on'), chosen = targets().some(d => d.wallpaper === card.dataset.id);
    if (chosen && card.ariaPressed !== 'true') card.scrollIntoView({block: 'nearest', inline: 'nearest'});
    card.ariaPressed = chosen;
    say(badge, uses.join(' '));
    badge.hidden = !uses.length || alike();
  }
}

// Play `id` on `display`. Its picture flies there from `from` while gitwall loads the wallpaper.
function play(id, display, from) {
  $('notice').hidden = true;
  send({cmd: 'set', display, id});
  const chosen = S.displays.filter(d => display === '*' || d.name === display);
  Promise.all(chosen.map(d => {
    const to = screens.get(d.name).node.getBoundingClientRect(), ghost = el('div', {className: 'ghost'}, art(wall(id)));
    const at = r => ({transform: `translate(${r.x}px, ${r.y}px) scale(${r.width / to.width}, ${r.height / to.height})`});
    Object.assign(ghost.style, {width: to.width + 'px', height: to.height + 'px'});
    document.body.append(ghost);
    return ghost.animate([at(from), at(to)], {duration: still.matches ? 0 : 420, easing: 'cubic-bezier(.3,.7,.1,1)', fill: 'forwards'})
      .finished.then(() => { d.wallpaper = id; draw(); return ghost.animate([{opacity: 1}, {opacity: 0}], still.matches ? 0 : 300).finished; })
      .then(() => ghost.remove());
  }));
}
on($('shelf'), 'click', e => {
  const card = e.target.closest('.card');
  if (card === $('add')) send({cmd: 'add'});
  else if (card) play(card.dataset.id, sel, card.firstChild.getBoundingClientRect());
});
on($('shelf'), 'wheel', e => { if (!e.shiftKey) $('shelf').scrollLeft += e.deltaY; }, {passive: true});
on($('paused'), 'click', () => opt('paused', !S.paused));
on($('all'), 'click', () => { sel = '*'; draw(); });
on($('only'), 'click', () => send({cmd: 'show', display: sel, id: current().id}));

// With a mouse, a tile can be carried to one display, and a switch can be dragged across.
let held = null, moved = false;
on(document, 'pointerdown', e => {
  moved = false;
  const card = e.target.closest('[data-id]'), sw = e.target.closest('.sw');
  held = (card || sw) && e.pointerType === 'mouse' && !e.button ? {card, sw, x: e.clientX, y: e.clientY, was: sw?.checked} : null;
});
on(document, 'pointermove', e => {
  if (!held) {
    const lean = (at, size) => still.matches ? 0 : ((at / size - 0.5) * 7).toFixed(2);
    $('desk').style.transform = `rotateX(${lean(innerHeight - e.clientY, innerHeight)}deg) rotateY(${lean(e.clientX, innerWidth)}deg)`;
    return;
  }
  moved ||= Math.hypot(e.clientX - held.x, e.clientY - held.y) > 5;
  if (!moved) return;
  if (held.sw) {
    const r = held.sw.getBoundingClientRect();
    held.sw.checked = e.clientX > r.x + r.width / 2;
    return;
  }
  if (!held.ghost) {
    const {width, height} = held.card.firstChild.getBoundingClientRect();
    held.ghost = el('div', {className: 'ghost'}, art(wall(held.card.dataset.id)));
    Object.assign(held.ghost.style, {width: width + 'px', height: height + 'px'});
    document.body.append(held.ghost);
  }
  held.ghost.style.translate = `${e.clientX - held.ghost.offsetWidth / 2}px ${e.clientY - held.ghost.offsetHeight / 2}px`;
  held.over = null;
  for (const [name, {node}] of screens) {
    const over = inside(node.getBoundingClientRect(), e);
    node.classList.toggle('target', over);
    if (over) held.over = name;
  }
});
const drop = e => {
  const h = held;
  held = null;
  if (!h || !moved) return;
  if (h.sw && h.sw.checked !== h.was) h.sw.dispatchEvent(new Event('change', {bubbles: true}));
  if (!h.ghost) return;
  const from = h.ghost.getBoundingClientRect();
  h.ghost.remove();
  screens.forEach(s => s.node.classList.remove('target'));
  if (!h.over || e.type === 'pointercancel') return;
  if (S.displays.length > 1) sel = h.over;
  play(h.card.dataset.id, h.over, from);
};
on(document, 'pointerup', drop);
on(document, 'pointercancel', drop);
// The click that ends a drag does nothing more.
on(document, 'click', e => { if (moved) { moved = false; e.preventDefault(); e.stopPropagation(); } }, true);

/* Settings */

const UNITS = {brightness: v => Math.round(v * 100) + '%', fps: v => +v === MAX_FPS ? 'Max' : v + ' fps'};
// Set a control to `value`, unless the user is changing it right now.
function put(input, value) {
  if (input.matches(':active') || Date.now() - (input.touched || 0) < 500 || (input.type === 'text' && input === document.activeElement)) return;
  if (input.type === 'checkbox') input.checked = value;
  else input.value = value;
  if (input.type === 'range') fill(input);
}
// A slider's fill, up to the middle of its dot, and the number beside its name.
function fill(input) {
  const {min, max, value} = input, at = (value - min) / (max - min);
  input.style.setProperty('--at', `calc(10px + (100% - 20px) * ${at})`);
  say($(input.id + '_v'), (UNITS[input.id] || String)(value));
}
let dimming = 0;
on(document, 'input', e => {
  const input = e.target;
  if (input.type !== 'range') return;
  input.touched = Date.now();
  // The frame rate clings to its marks.
  if (input === $('fps')) { input.value = MARKS.find(m => Math.abs(m - input.value) <= 6) ?? input.value; sample(); }
  // The wallpapers dim along with the slider, once a frame; the brightness is saved when it stops.
  if (input === $('brightness')) dimming ||= requestAnimationFrame(() => {
    dimming = 0;
    S.brightness = +input.value;
    send({cmd: 'opt', key: 'brightness', value: S.brightness, once: true});
    drawDesk();
  });
  fill(input);
});
on($('brightness'), 'change', e => opt('brightness', +e.target.value));
on($('fps'), 'change', e => opt('fps', +e.target.value === MAX_FPS ? 0 : +e.target.value));
for (const input of document.querySelectorAll('.opt')) on(input, 'change', () => opt(input.id, input.checked));
on($('rotate'), 'click', e => { if (e.target.dataset.v) opt('rotate', +e.target.dataset.v); });
on($('theme'), 'click', e => { if (e.target.dataset.v) opt('theme', e.target.dataset.v); });

// The dot under the frame rate crosses at that rate for a few seconds.
let sampling = 0, until = 0, drawn = 0;
function sample() {
  until = performance.now() + 4000;
  sampling ||= requestAnimationFrame(cross);
}
function cross(now) {
  if (now - drawn >= 1000 / $('fps').value - 2) {
    const lap = now / 1300 % 2;
    drawn = now;
    $('sample').firstChild.style.translate = `${8 + (lap > 1 ? 2 - lap : lap) * ($('sample').clientWidth - 28)}px 8px`;
  }
  sampling = now < until ? requestAnimationFrame(cross) : 0;
}

let owned = '';
function drawOwn() {
  const w = current(), G = w && Object.hasOwn(S.permissions, w.id) ? S.permissions[w.id] : null;
  const props = Object.entries(w?.props || {}).filter(([, p]) => p && (p.type !== 'dropdown' || Array.isArray(p.items)));
  const asks = G ? Object.keys(GRANTS).filter(k => G.asks[k]) : [], key = JSON.stringify([w?.id, props, asks]);
  if (key !== owned) {
    owned = key;
    $('own').replaceChildren(...props.map(([k, p], n) => control(w, k, p, 'own' + n)).filter(Boolean));
    $('grants').replaceChildren(...asks.map(k => {
      const input = el('input', {type: 'checkbox', className: 'sw', id: 'grant-' + k});
      on(input, 'change', () => send({cmd: 'grant', id: w.id, key: k, value: input.checked}));
      return el('label', {className: 'row'}, el('span', {}, GRANTS[k][0], el('small', {textContent: GRANTS[k][1]})), input);
    }));
  }
  props.forEach(([k, p], n) => { const input = $('own' + n), v = S.values[w.id]?.[k] ?? p.value; if (input && v !== undefined) put(input, v); });
  for (const k of asks) put($('grant-' + k), G.has[k]);
  say($('ownTitle'), w ? w.title : 'No wallpaper');
  $('reset').hidden = !$('own').childElementCount;
  say($('plain'), !w ? 'Choose a wallpaper to see its settings.' : $('own').childElementCount ? '' : `This ${KINDS[w.kind].toLowerCase()} has no settings of its own.`);
  $('permissions').hidden = !asks.length;
  $('unsaved').hidden = !w || !S.unsaved.includes(w.id);
}

// One of a wallpaper's own settings, described by its LivelyProperties.json.
function control(w, key, p, id) {
  const name = String(p.text ?? key), change = (value, once) => send({cmd: 'prop', id: w.id, key, value, once});
  const make = (tag, props, read) => { const n = el(tag, {id, ...props}); on(n, 'change', () => change(read(n))); return n; };
  const row = input => el('label', {className: 'row'}, el('span', {textContent: name}), input);
  const field = (...inputs) => el('div', {className: 'field'}, el('label', {htmlFor: id, textContent: name}), ...inputs);
  switch (p.type) {
    case 'slider': return field(el('output', {id: id + '_v'}), make('input', {type: 'range', min: p.min, max: p.max, step: p.step || 1}, n => +n.value));
    case 'checkbox': return row(make('input', {type: 'checkbox', className: 'sw'}, n => n.checked));
    case 'color': return row(make('input', {type: 'color'}, n => n.value));
    case 'textbox': return field(make('input', {type: 'text'}, n => n.value));
    case 'dropdown': {
      const select = make('select', {}, n => +n.value);
      select.append(...p.items.map((t, i) => el('option', {value: i, textContent: t})));
      return field(select);
    }
    case 'button': {
      const b = el('button', {textContent: p.value || name});
      on(b, 'click', () => change(true, true));
      return el('div', {className: 'row'}, b);
    }
    case 'label': return el('p', {className: 'hint', textContent: p.value});
  }
}
on($('reset'), 'click', () => send({cmd: 'reset', id: current().id}));

const tabs = [...$('tabs').children];
function openTab(id, focus) {
  for (const t of tabs) {
    const it = t.id === 'tab-' + id;
    t.ariaSelected = it;
    t.tabIndex = it ? 0 : -1;
    $(t.id.slice(4)).hidden = !it;
    if (it && focus) t.focus();
  }
  if (id === 'power') sample();
}
const tabNow = () => tabs.find(t => t.ariaSelected === 'true');
on($('tabs'), 'click', e => { const t = e.target.closest('button'); if (t) openTab(t.id.slice(4)); });
on($('tabs'), 'keydown', e => {
  const by = {ArrowRight: 1, ArrowLeft: -1}[e.key];
  if (by) openTab(tabs.at((tabs.indexOf(tabNow()) + by) % tabs.length).id.slice(4), true);
});
openTab('wallpaper');

on($('minimize'), 'click', () => send({cmd: 'minimize'}));
on($('close'), 'click', () => send({cmd: 'close'}));
on($('quit'), 'click', () => send({cmd: 'quit'}));
on($('folder'), 'click', () => send({cmd: 'folder'}));
const shortcut = () => { send({cmd: 'desktopShortcut'}); $('desktopShortcut').textContent = 'Created'; };
on($('desktopShortcut'), 'click', shortcut);
on($('legal'), 'click', e => { if (e.target.dataset.doc) send({cmd: 'legal', doc: e.target.dataset.doc}); });

// Uninstalling takes a hold of a second, by mouse, touch, Enter or Space.
{
  const b = $('remove');
  let timer = 0;
  const stop = () => { clearTimeout(timer); timer = 0; b.classList.remove('holding'); };
  const start = e => {
    if (timer || (e.type === 'keydown' ? e.repeat || (e.key !== 'Enter' && e.key !== ' ') : e.button)) return;
    b.classList.add('holding');
    timer = setTimeout(() => { stop(); send({cmd: 'remove'}); }, 1000);
  };
  on(b, 'pointerdown', start); on(b, 'keydown', start);
  for (const type of ['pointerup', 'pointerleave', 'pointercancel', 'keyup', 'blur']) on(b, type, stop);
}

/* Messages and documents */

function notify(text) {
  $('noticeText').textContent = text;
  $('notice').hidden = false;
}
on($('retry'), 'click', () => send({cmd: 'save'}));
on($('dismiss'), 'click', () => { $('notice').hidden = true; });

// A document gitwall carries inside the exe, sent when asked for: the large ones stay out of the
// state. The ones in Markdown are set as headings, lists and paragraphs.
function showDoc(title, text) {
  $('docTitle').textContent = title;
  $('docText').replaceChildren(...(text.startsWith('# ') ? prose(text) : [el('pre', {textContent: text})]));
  $('doc').showModal();
  $('docText').scrollTop = 0;
}
function prose(text) {
  const blocks = text.split(/\r?\n\r?\n|\r?\n(?=- )/).slice(1);
  return blocks.map(block => {
    const [, mark, words] = block.trim().match(/^(#+ |- )?([^]*)$/);
    const parts = words.replace(/\[([^\]]+)\]\([^)]+\)/g, '$1').split(/(\*\*.+?\*\*|`.+?`)/).map(part =>
      part.startsWith('**') ? el('b', {textContent: part.replace(/\*\*|`/g, '')}) : part.startsWith('`') ? el('code', {textContent: part.slice(1, -1)}) : part);
    if (mark === '- ') parts.unshift('•  ');
    return el(mark?.startsWith('#') ? 'h3' : 'p', {className: mark === '- ' ? 'item' : ''}, ...parts);
  });
}
on($('docClose'), 'click', () => $('doc').close());

/* Search (Ctrl K): every wallpaper, setting and action, from the keyboard */
{
  let list = [], shown = [], at = 0;
  const flip = (key, off, onn) => [S[key] ? off : onn, 'Settings', () => opt(key, !S[key])];
  const commands = () => {
    const w = current(), many = S.displays.length > 1, show = display => () => send({cmd: 'show', display, id: w.id});
    return [
      ...S.wallpapers.map(w => [w.title, 'Wallpaper', () => play(w.id, sel, $('search').getBoundingClientRect()), w]),
      [S.paused ? 'Resume wallpapers' : 'Pause wallpapers', 'Playback', () => opt('paused', !S.paused)],
      ...(many && w ? [[`Show ${w.title} on all displays`, 'Displays', show('*')], ...S.displays.map(d => [`Show ${w.title} only on ${d.label}`, 'Displays', show(d.name)])] : []),
      ['Add wallpaper', 'Library', () => send({cmd: 'add'})],
      ['Open wallpapers folder', 'Library', () => send({cmd: 'folder'})],
      ['Increase brightness', 'Settings', () => opt('brightness', Math.min(1, +(S.brightness + 0.1).toFixed(2)))],
      ['Decrease brightness', 'Settings', () => opt('brightness', Math.max(0.1, +(S.brightness - 0.1).toFixed(2)))],
      ...MARKS.map(f => [`Frame rate: ${UNITS.fps(f)}`, 'Settings', () => opt('fps', f === MAX_FPS ? 0 : f)]),
      ...[...$('rotate').children].map(b => [`Rotate wallpapers: ${b.textContent.toLowerCase()}`, 'Settings', () => b.click()]),
      flip('icons', 'Hide desktop icons', 'Show desktop icons'), flip('clock', 'Hide clock', 'Show clock'), flip('calendar', 'Hide calendar', 'Show calendar'),
      flip('mouse', 'Turn off mouse interaction', 'Turn on mouse interaction'),
      flip('pauseOnCover', 'Keep playing when covered', 'Pause when covered'), flip('pauseOnBattery', 'Keep playing on battery', 'Pause on battery'),
      flip('autostart', 'Don\'t start with Windows', 'Start with Windows'),
      ...[...$('theme').children].map(b => [`Theme: ${b.textContent.toLowerCase()}`, 'Settings', () => b.click()]),
      ...tabs.map(t => [`Go to ${t.textContent} settings`, 'Go to', () => openTab(t.id.slice(4), true)]),
      ['Start the guided tour', 'Help', startTour],
      ['Create desktop shortcut', 'App', shortcut],
      ['Quit gitwall', 'App', () => send({cmd: 'quit'})],
    ];
  };
  const drawList = () => {
    const words = $('q').value.toLowerCase().split(/\s+/).filter(Boolean);
    shown = list.filter(([text, group]) => words.every(word => (text + ' ' + group).toLowerCase().includes(word)));
    $('cmds').replaceChildren(...shown.map(([text, group, , w], i) => el('li', {role: 'option', id: 'cmd' + i},
      ...(w ? [el('span', {className: 'pic'}, art(w))] : []), el('span', {className: 'name', textContent: text}), el('small', {textContent: group}))));
    mark(0);
  };
  const mark = to => {
    at = to;
    [...$('cmds').children].forEach((li, i) => { li.ariaSelected = i === at; });
    $('q').setAttribute('aria-activedescendant', shown.length ? 'cmd' + at : '');
    $('cmds').children[at]?.scrollIntoView({block: 'nearest'});
  };
  const run = i => { if (shown[i]) { $('palette').close(); shown[i][2](); } };
  const toggle = () => {
    if ($('palette').open) return $('palette').close();
    if (!S || $('doc').open) return;
    list = commands();
    $('q').value = '';
    $('palette').showModal();
    drawList();
  };
  on($('search'), 'click', toggle);
  on($('q'), 'input', drawList);
  on($('cmds'), 'click', e => { const li = e.target.closest('li'); if (li) run([...$('cmds').children].indexOf(li)); });
  on(document, 'keydown', e => { if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') { e.preventDefault(); toggle(); } });
  on($('palette'), 'keydown', e => {
    const by = {ArrowDown: 1, ArrowUp: -1}[e.key];
    if (by && shown.length) mark((at + by + shown.length) % shown.length);
    else if (e.key === 'Enter') run(at);
    else if (e.key !== 'Tab') return;
    e.preventDefault();
  });
}

/* The tour: the first time gitwall starts, and from the App tab. It never changes a setting. */

let step = -1, before = null;
function tourSteps() {
  const many = S.displays.length > 1, w = current();
  return [
    ['desk', null, 'Your desktop is alive', `This is a model of your ${many ? 'displays' : 'display'}, lit by the wallpaper that's playing. Whatever you change in this panel shows up here, and on your real desktop, right away.`],
    ...(many ? [['desk', null, 'Choose a display', 'Click a display to give it a wallpaper of its own. All displays, below, selects every one, so your next wallpaper plays on them all.']] : []),
    ['shelf', null, 'Choose a wallpaper', `Click one to play it${many ? ', or drag it onto a display' : ''}. To add your own, drop in a video, picture, web page, shader or Lively zip.`],
    ['paused', null, 'Take a break', 'One press pauses every wallpaper, and another brings them back.'],
    ['settings', 'wallpaper', 'Make it yours', `${w ? w.title : 'Each wallpaper'} has its own settings here. Web wallpapers you add start offline, and only get what you allow under Permissions.`],
    ['settings', 'power', 'Easy on your PC', 'Set how smooth the motion is, and let gitwall rest behind full-screen apps or on battery.'],
    ['search', null, 'Find anything', 'Press Ctrl K and type a few letters to reach any wallpaper, setting or action. To see this tour again, open the App tab.'],
  ];
}
function showStep(to) {
  const steps = tourSteps();
  if (to >= steps.length) return endTour();
  step = to;
  const [, tab, title, text] = steps[step];
  if (tab) openTab(tab);
  $('tour').hidden = $('spot').hidden = false;
  $('tourTitle').textContent = title;
  $('tourText').textContent = text;
  $('tourCount').textContent = `${step + 1} of ${steps.length}`;
  $('tourBack').hidden = !step;
  $('tourNext').textContent = step === steps.length - 1 ? 'Done' : 'Next';
  $('tourNext').focus();
  $(steps[step][0]).scrollIntoView({block: 'nearest'});
  aim();
}
// Point the spotlight at the step's part of the panel, with the words beside it or above it.
function aim() {
  if (step < 0) return;
  const r = $(tourSteps()[step][0]).getBoundingClientRect(), t = $('tour'), w = t.offsetWidth, h = t.offsetHeight;
  Object.assign($('spot').style, {left: r.x - 12 + 'px', top: r.y - 12 + 'px', width: r.width + 24 + 'px', height: r.height + 24 + 'px'});
  const side = r.right + 32 + w < innerWidth ? r.right + 32 : r.x - 32 - w;
  const [x, y] = side > 0 ? [side, r.y] : [r.x, r.y > h + 48 ? r.y - h - 32 : r.bottom + 32];
  const keep = (at, room) => Math.max(16, Math.min(at, room - 16)) + 'px';
  Object.assign(t.style, {left: keep(x, innerWidth - w), top: keep(y, innerHeight - h)});
}
function startTour() {
  before = {tab: tabNow().id.slice(4), focus: document.activeElement};
  showStep(0);
}
function endTour() {
  step = -1;
  $('tour').hidden = $('spot').hidden = true;
  openTab(before.tab);
  before.focus?.focus();
  if (!S.tourSeen) opt('tourSeen', true);
}
on($('startTour'), 'click', startTour);
on($('tourSkip'), 'click', endTour);
on($('tourNext'), 'click', () => showStep(step + 1));
on($('tourBack'), 'click', () => showStep(step - 1));
on(document, 'keydown', e => { if (e.key === 'Escape' && step >= 0 && !document.querySelector('dialog[open]')) endTour(); });
on(document, 'scroll', aim, true);

send({cmd: 'ready'});
