(() => {
'use strict';

// A record player seen from above. The record spins while music plays anywhere on the PC, and
// its label shows the song. gitwall (or Lively) calls livelyCurrentTrack because LivelyInfo.json
// asks for --system-nowplaying.

// ---------- Settings (gitwall / Lively properties) ----------
const S = { rpm: 0, caption: true, tint: true, wood: 0 };
const RPM = [100 / 3, 45];
const WOODS = [['#6b4026', '#3e2414'], ['#2a2420', '#14110f'], ['#c9b59a', '#8d7a62']]; // walnut, ebony, oak

const canvas = document.getElementById('c'), ctx = canvas.getContext('2d', { alpha: false });
const TAU = Math.PI * 2;
let W = 0, H = 0, DPR = 1;

// ---------- Volume ----------
// gitwall tells the page the PC's volume (0 to 1) if the user allowed it, and the knob on the
// turntable then sets it: drag it up or down.
let volume = null;
const knob = { x: 0, y: 0, r: 0 };
window.gitwallVolume = level => { volume = level; wake(); };
const KNOB_SWEEP = TAU * 0.75;

// ---------- Song ----------
let song = null;          // { title, artist, album, art: Image|null, playing }
let tint = [120, 80, 50]; // average colour of the cover, for the room light
const record = document.createElement('canvas'); // the record with its label, redrawn per song
const back = document.createElement('canvas');   // room, turntable and caption: redrawn only when they change
const deck = document.createElement('canvas');   // the turntable's wood and platter, slow to draw
const sheen = document.createElement('canvas');  // the light on the vinyl, which stays put
let backDirty = true, deckDirty = true;

window.livelyCurrentTrack = json => {
  const d = typeof json === 'string' ? JSON.parse(json) : json;
  if (!d || !d.Title) { song = null; drawRecord(); wake(); return; }
  const artist = d.Artist || '', album = d.AlbumTitle || '';
  const same = song && song.title === d.Title && song.artist === artist && song.album === album;
  // Lively leaves out IsPlaying; there a reported song counts as playing.
  if (!same) song = { title: d.Title, artist, album, art: null };
  song.playing = d.IsPlaying !== false;
  const next = song;
  if (!song.art && d.Thumbnail && d.Thumbnail !== song.cover) {
    next.cover = d.Thumbnail;
    const img = new Image();
    img.onload = () => { if (song === next) { next.art = img; tint = averageColour(img); drawRecord(); wake(); } };
    img.src = 'data:image/png;base64,' + d.Thumbnail;
  }
  if (!same) { progress = 0; drawRecord(); }
  wake();
};

function averageColour(img) {
  const c = document.createElement('canvas'); c.width = c.height = 8;
  const g = c.getContext('2d', { willReadFrequently: true }); g.drawImage(img, 0, 0, 8, 8);
  const px = g.getImageData(0, 0, 8, 8).data; let r = 0, gr = 0, b = 0;
  for (let i = 0; i < px.length; i += 4) { r += px[i]; gr += px[i + 1]; b += px[i + 2]; }
  return [r / 64, gr / 64, b / 64].map(Math.round);
}

// ---------- Layout ----------
let R = 0, cx = 0, cy = 0, plinth = null, arm = null;
function layout() {
  // The turntable fills most of the height and sits left of centre so the caption has room.
  const size = Math.min(H * 0.78, W * (S.caption ? 0.45 : 0.6));
  plinth = { w: size * 1.25, h: size, x: 0, y: (H - size) / 2 };
  plinth.x = S.caption ? Math.max(W * 0.05, W * 0.38 - plinth.w / 2) : (W - plinth.w) / 2;
  R = size * 0.42; cx = plinth.x + size * 0.5; cy = plinth.y + size * 0.5;
  arm = { x: plinth.x + plinth.w - size * 0.14, y: plinth.y + size * 0.16, len: size * 0.78 };
  // Angles at which the needle sits on the outermost and innermost groove.
  arm.outer = armAngle(R * 0.93); arm.inner = armAngle(R * 0.55);
}
// Angle of the arm, turned from pointing straight down, that puts the needle `dist` from the spindle.
function armAngle(dist) {
  let lo = 0, hi = 1.5;
  for (let i = 0; i < 30; i++) {
    const a = (lo + hi) / 2, t = Math.PI / 2 + a;
    const d = Math.hypot(arm.x + Math.cos(t) * arm.len - cx, arm.y + Math.sin(t) * arm.len - cy);
    if (d > dist) lo = a; else hi = a;
  }
  return lo;
}

// ---------- Drawing ----------
// Draw a picture of w by h into `canvas`, once. The page draws it itself and then hands it to the
// graphics card: every other wallpaper and the control panel would have to wait while the graphics
// card drew it.
function prepare(canvas, w, h, draw) {
  const own = document.createElement('canvas'), c = own.getContext('2d', { willReadFrequently: true });
  own.width = canvas.width = Math.ceil(w * DPR); own.height = canvas.height = Math.ceil(h * DPR);
  c.scale(DPR, DPR); draw(c);
  if (own.width) canvas.getContext('2d').drawImage(own, 0, 0);
  own.width = 0; // its memory would stay taken for as long as the page stands still
}

function drawRecord() { prepare(record, R * 2, R * 2, drawDisc); }
function drawDisc(c) {
  c.translate(R, R);
  // Grooves vary in pitch and reflectivity between cuts.
  c.fillStyle = '#0c0c0d'; c.beginPath(); c.arc(0, 0, R, 0, TAU); c.fill();
  for (let r = R * 0.36; r < R * 0.97; r += 1.15 + .21 * Math.sin(r * 2.7)) {
    c.strokeStyle = `rgba(255,255,255,${0.035 + 0.085 * Math.abs(Math.sin(r * 0.9) * Math.cos(r * .057))})`;
    c.lineWidth = 0.7; c.beginPath(); c.arc(0, 0, r, 0, TAU); c.stroke();
  }
  // Fine scuffs and flecks stay fixed to the disc as it spins.
  for (let i = 0; i < 360; i++) {
    const a = i * 2.39996, r = R * (.37 + .59 * (.5 + .5 * Math.sin(i * 194.3)));
    c.strokeStyle = i % 9 ? '#e2ecef24' : '#ffffff42'; c.lineWidth = .6;
    c.beginPath(); c.arc(0, 0, r, a, a + (i % 11 ? .004 : .044)); c.stroke();
  }
  // gaps between tracks
  for (const f of [0.52, 0.66, 0.79, 0.9]) { c.strokeStyle = 'rgba(0,0,0,.9)'; c.lineWidth = 2.5; c.beginPath(); c.arc(0, 0, R * f, 0, TAU); c.stroke(); }
  c.strokeStyle = 'rgba(255,255,255,.08)'; c.lineWidth = 2; c.beginPath(); c.arc(0, 0, R - 1, 0, TAU); c.stroke();

  // label: the cover if there is one, a plain paper label otherwise
  const L = R * 0.33;
  c.save(); c.beginPath(); c.arc(0, 0, L, 0, TAU); c.clip();
  if (song && song.art) {
    const a = song.art, s = Math.max(2 * L / a.width, 2 * L / a.height);
    c.drawImage(a, -a.width * s / 2, -a.height * s / 2, a.width * s, a.height * s);
    const shade = c.createRadialGradient(0, 0, L * 0.3, 0, 0, L);
    shade.addColorStop(0, 'rgba(0,0,0,0)'); shade.addColorStop(1, 'rgba(0,0,0,.55)');
    c.fillStyle = shade; c.fillRect(-L, -L, 2 * L, 2 * L);
  } else {
    const g = c.createRadialGradient(0, 0, 0, 0, 0, L);
    g.addColorStop(0, '#e7d3a8'); g.addColorStop(1, '#c4a46c');
    c.fillStyle = g; c.fillRect(-L, -L, 2 * L, 2 * L);
  }
  c.restore();
  c.strokeStyle = 'rgba(0,0,0,.5)'; c.lineWidth = 1; c.beginPath(); c.arc(0, 0, L, 0, TAU); c.stroke();

  // song title and artist curved along the label's edge
  const light = song && song.art ? '#fff' : '#3a2a14';
  if (song) {
    arcText(c, song.title, L * 0.8, 0, L * 0.15, '600', light);
    arcText(c, song.artist, L * 0.8, 0, L * 0.12, '400', light, true);
  } else {
    arcText(c, 'gitwall records', L * 0.78, 0, L * 0.13, '600', light);
    arcText(c, 'play some music', L * 0.78, 0, L * 0.11, '400', light, true);
  }
  for (const radius of [.54, .56, .94]) {
    c.strokeStyle = '#39271750'; c.lineWidth = .85;
    c.beginPath(); c.arc(0, 0, L * radius, 0, TAU); c.stroke();
  }
}

// Text centred on angle `mid` (clockwise from the top) along a circle of radius r. `under` runs it
// along the bottom of the circle, still upright and left to right.
function arcText(c, s, r, mid, size, weight, color, under = false) {
  if (!s) return;
  c.save();
  c.font = `${weight} ${size}px "Segoe UI", system-ui, sans-serif`;
  c.fillStyle = color; c.textAlign = 'center'; c.textBaseline = 'middle';
  c.shadowColor = 'rgba(0,0,0,.6)'; c.shadowBlur = color === '#fff' ? 6 : 0;
  // Keep long titles on the label: at most about 150° of arc.
  let text = s;
  while (text.length > 1 && c.measureText(text).width > r * 2.6) text = text.slice(0, -2) + '…';
  const total = c.measureText(text).width / r, dir = under ? -1 : 1;
  let a = mid - dir * total / 2;
  for (const ch of text) {
    const w = c.measureText(ch).width / r;
    c.save();
    c.rotate(a + dir * w / 2);
    c.translate(0, under ? r : -r);
    c.fillText(ch, 0, 0); c.restore();
    a += dir * w;
  }
  c.restore();
}

// A turned metal face with a polished chamfer and a dark gasket.
function dial(c, x, y, r) {
  const metal = c.createConicGradient(-.6, x, y);
  ['#64686b', '#f5f3e8', '#979da1', '#454b50', '#c9ced1', '#fff9ef', '#64686b']
    .forEach((color, i) => metal.addColorStop(i / 6, color));
  const disk = (dx, dy, radius, color) => {
    c.fillStyle = color; c.beginPath(); c.arc(x + dx, y + dy, radius, 0, TAU); c.fill();
  };
  disk(r * .11, r * .18, r * 1.09, '#0007');
  disk(0, 0, r * 1.08, '#171717'); disk(0, 0, r, metal);
  disk(0, 0, r * .92, '#353434'); disk(0, 0, r * .89, metal);
  c.lineWidth = .55; c.strokeStyle = '#1a212536';
  for (let i = 3; i < r * .9; i += 2) { c.beginPath(); c.arc(x, y, i, 0, TAU); c.stroke(); }
}

function drawPlinth(c) {
  const p = plinth, [light, dark] = WOODS[S.wood] || WOODS[0];
  c.save(); c.shadowBlur = 28 * DPR; c.shadowColor = '#000b';
  c.fillStyle = '#120d0a'; c.beginPath(); c.roundRect(p.x + 5, p.y + 10, p.w, p.h, 26); c.fill();
  c.restore();
  const g = c.createLinearGradient(p.x, p.y, p.x + p.w, p.y + p.h);
  g.addColorStop(0, light); g.addColorStop(1, dark);
  c.fillStyle = g; c.beginPath(); c.roundRect(p.x, p.y, p.w, p.h, 26); c.fill();
  // Fibres follow a common grain, bending around the same knots.
  c.save(); c.clip();
  for (let i = 0; i < (p.h + 48) * 1.75; i++) {
    const y = i / 1.75 - 24, jitter = Math.sin(i * 47.21);
    c.strokeStyle = jitter > .3 ? '#ffdaa344' : '#1d0a0370';
    c.globalAlpha = .08 + .19 * Math.abs(jitter); c.lineWidth = .42 + .48 * jitter ** 2;
    c.beginPath();
    for (let x = 0; x <= p.w + 10; x += 10) {
      const bend = 16 * Math.sin(y / 38 + x / 210) + 3 * Math.sin(x / 56 + y / 20);
      const knot = (y - p.h * .76) * .6 * Math.exp(-(((x - p.w * .84) / 95) ** 2 + ((y - p.h * .76) / 44) ** 2));
      c.lineTo(p.x + x, p.y + y + bend + knot + jitter * Math.sin(x * .093 + i));
    }
    c.stroke();
  }
  c.restore();
  c.strokeStyle = 'rgba(255,255,255,.12)'; c.lineWidth = 2; c.beginPath(); c.roundRect(p.x, p.y, p.w, p.h, 26); c.stroke();
  const edge = c.createLinearGradient(0, p.y, 0, p.y + p.h);
  edge.addColorStop(0, '#ffdfbc66'); edge.addColorStop(.012, '#ffdfbc00');
  edge.addColorStop(.976, '#00000000'); edge.addColorStop(1, '#100501a0');
  c.fillStyle = edge; c.fill();
  // platter
  c.fillStyle = 'rgba(0,0,0,.5)'; c.beginPath(); c.arc(cx + 6, cy + 10, R * 1.04, 0, TAU); c.fill();
  const m = c.createLinearGradient(cx - R, cy - R, cx + R, cy + R);
  m.addColorStop(0, '#9aa0a6'); m.addColorStop(0.5, '#e4e7ea'); m.addColorStop(1, '#7d838a');
  c.fillStyle = m; c.beginPath(); c.arc(cx, cy, R * 1.04, 0, TAU); c.fill();
  c.save(); c.translate(cx, cy);
  for (let i = 0; i < 180; i++) {
    c.rotate(TAU / 180); c.fillStyle = '#25292f';
    c.fillRect(R * 1.009, -R * .008, R * .022, R * .016);
    c.fillStyle = '#ffffffab'; c.fillRect(R * 1.009, R * .008, R * .022, .7);
  }
  c.restore();
}

// The speed knob, the power light and the volume knob.
function drawControls(c) {
  const kx = plinth.x + plinth.h * 0.1, ky = plinth.y + plinth.h * 0.9;
  dial(c, kx, ky, R * .07);
  c.fillStyle = song && song.playing ? '#ff4d3a' : '#5a1d18';
  c.shadowColor = '#ff4d3a'; c.shadowBlur = song && song.playing ? 14 : 0;
  c.beginPath(); c.arc(kx + R * 0.18, ky, R * 0.018, 0, TAU); c.fill(); c.shadowBlur = 0;
  c.font = `${R * 0.045}px "Segoe UI", system-ui, sans-serif`; c.fillStyle = 'rgba(255,255,255,.55)'; c.textAlign = 'center';
  c.fillText(S.rpm ? '45' : '33', kx, ky + R * 0.13);
  drawKnob(c);
}

// The volume knob in the top left corner of the turntable, its pointer turned by the volume.
function drawKnob(c) {
  if (volume === null) return;
  knob.r = R * 0.1; knob.x = plinth.x + plinth.h * 0.1 + knob.r * 0.4; knob.y = plinth.y + plinth.h * 0.1 + knob.r * 0.4;
  const at = -KNOB_SWEEP / 2 - Math.PI / 2 + volume * KNOB_SWEEP;
  dial(c, knob.x, knob.y, knob.r);
  c.strokeStyle = '#3b3f44'; c.lineWidth = knob.r * 0.14; c.lineCap = 'round';
  c.beginPath(); c.moveTo(knob.x + Math.cos(at) * knob.r * 0.3, knob.y + Math.sin(at) * knob.r * 0.3);
  c.lineTo(knob.x + Math.cos(at) * knob.r * 0.85, knob.y + Math.sin(at) * knob.r * 0.85); c.stroke();
  c.font = `${R * 0.045}px "Segoe UI", system-ui, sans-serif`; c.fillStyle = 'rgba(255,255,255,.55)'; c.textAlign = 'center';
  c.fillText(Math.round(volume * 100) + '%', knob.x, knob.y + knob.r + R * 0.06);
}

// The tonearm rests beside the record and swings onto it while a song plays.
function drawArm(t) {
  const { x, y, len } = arm;
  const rest = 0.02, play = arm.outer + (arm.inner - arm.outer) * Math.min(1, progress); // creeps inwards over the song
  const a = rest + (play - rest) * t;
  const angle = Math.PI / 2 + a; // pointing down, turned towards the record
  // The tip of the cartridge rides the groove.
  const tube = len - R * .095;
  const hx = x + Math.cos(angle) * tube, hy = y + Math.sin(angle) * tube;
  ctx.save();
  ctx.lineCap = 'round';
  ctx.strokeStyle = 'rgba(0,0,0,.35)'; ctx.lineWidth = R * 0.05; ctx.beginPath(); ctx.moveTo(x + 8, y + 12); ctx.lineTo(hx + 8, hy + 12); ctx.stroke();
  const dx = Math.sin(angle) * R * .015, dy = -Math.cos(angle) * R * .015;
  const g = ctx.createLinearGradient(x - dx, y - dy, x + dx, y + dy);
  ['#272a30', '#949b9f', '#fffef4', '#bfc6cc', '#53575a', '#1c1d20'].forEach((v, i) => g.addColorStop(i / 5, v));
  ctx.strokeStyle = g; ctx.lineWidth = R * 0.03; ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(hx, hy); ctx.stroke();
  // head shell
  ctx.translate(hx, hy); ctx.rotate(angle);
  ctx.fillStyle = '#2b2b2b'; ctx.fillRect(-R * 0.02, -R * 0.05, R * 0.12, R * 0.1);
  ctx.fillStyle = '#aa3520'; ctx.fillRect(R * .08, -R * .035, R * .032, R * .07);
  ctx.fillStyle = '#c5c7ca';
  for (const side of [-1, 1]) ctx.fillRect(R * .024, side * R * .028, R * .012, R * .009);
  ctx.restore();
  // The counterweight turns with the arm around the pivot.
  ctx.save(); ctx.translate(x, y); ctx.rotate(angle);
  ctx.fillStyle = '#1a1917'; ctx.fillRect(-R * .285, -R * .023, R * .22, R * .046);
  const weight = ctx.createLinearGradient(0, -R * .065, 0, R * .065);
  ['#141414', '#888986', '#333434', '#121212'].forEach((v, i) => weight.addColorStop(i / 3, v));
  ctx.fillStyle = weight; ctx.fillRect(-R * .26, -R * .065, R * .14, R * .13);
  ctx.fillStyle = '#c1bfb6'; ctx.fillRect(-R * .15, -R * .065, R * .006, R * .13);
  ctx.restore();
  // pivot
  dial(ctx, x, y, R * .095);
  ctx.fillStyle = '#1e1e1e'; ctx.beginPath(); ctx.arc(x, y, R * 0.05, 0, TAU); ctx.fill();
}

function drawCaption(c) {
  if (!S.caption) return;
  const x = plinth.x + plinth.w + W * 0.04, maxW = W - x - W * 0.04;
  if (maxW < 160) return;
  c.save(); c.textAlign = 'left'; c.shadowColor = 'rgba(0,0,0,.5)'; c.shadowBlur = 8;
  const fit = (s, size, weight) => {
    c.font = `${weight} ${size}px "Segoe UI", system-ui, sans-serif`;
    let t = s; while (t.length > 1 && c.measureText(t).width > maxW) t = t.slice(0, -2) + '…';
    return t;
  };
  // The title takes up to two lines, broken between words.
  const lines = (s, size) => {
    c.font = `600 ${size}px "Segoe UI", system-ui, sans-serif`;
    const words = s.split(' ');
    let first = '';
    while (words.length && c.measureText((first + ' ' + words[0]).trim()).width <= maxW) first = (first + ' ' + words.shift()).trim();
    if (!first) return [fit(s, size, '600')];
    return words.length ? [first, fit(words.join(' '), size, '600')] : [first];
  };
  const base = Math.min(H * 0.055, maxW * 0.12);
  const title = lines(song ? song.title : 'Play a song in any app', base);
  let y = cy - (title.length - 1) * base * 0.6;
  c.fillStyle = 'rgba(255,240,220,.55)';
  c.fillText(fit(song ? (song.playing ? 'NOW PLAYING' : 'PAUSED') : 'NOTHING PLAYING', base * 0.32, '600'), x, y - base * 1.3);
  c.fillStyle = '#fff4e6';
  for (const line of title) { c.font = `600 ${base}px "Segoe UI", system-ui, sans-serif`; c.fillText(line, x, y); y += base * 1.15; }
  c.fillStyle = 'rgba(255,240,220,.8)';
  c.fillText(fit(song ? [song.artist, song.album].filter(Boolean).join(' · ') : 'It shows up here.', base * 0.48, '400'), x, y - base * 0.3);
  c.restore();
}

function drawBack() {
  backDirty = false;
  back.width = canvas.width; back.height = canvas.height;
  const c = back.getContext('2d');
  c.setTransform(DPR, 0, 0, DPR, 0, 0);
  // room: warm light, tinted by the cover
  const bg = c.createRadialGradient(cx, cy, R * 0.2, cx, cy, Math.max(W, H));
  bg.addColorStop(0, `rgb(${glow.map(v => Math.round(v * 0.55)).join(',')})`);
  bg.addColorStop(1, `rgb(${glow.map(v => Math.round(v * 0.12)).join(',')})`);
  c.fillStyle = bg; c.fillRect(0, 0, W, H);
  if (deckDirty) {
    prepare(deck, plinth.w + 96, plinth.h + 96, c => { c.translate(40 - plinth.x, 40 - plinth.y); drawPlinth(c); });
    deckDirty = false;
  }
  c.drawImage(deck, plinth.x - 40, plinth.y - 40, deck.width / DPR, deck.height / DPR);
  drawControls(c);
  drawCaption(c);
}

// Light on the vinyl stays put while the record turns, which is what makes it look like spinning.
function drawSheen(c) {
  c.translate(R, R);
  const g = c.createConicGradient(-0.6, 0, 0);
  g.addColorStop(0, 'rgba(255,255,255,0)'); g.addColorStop(0.08, 'rgba(255,255,255,.13)');
  g.addColorStop(0.16, 'rgba(255,255,255,0)'); g.addColorStop(0.5, 'rgba(255,255,255,0)');
  g.addColorStop(0.58, 'rgba(255,255,255,.1)'); g.addColorStop(0.66, 'rgba(255,255,255,0)'); g.addColorStop(1, 'rgba(255,255,255,0)');
  c.beginPath(); c.arc(0, 0, R, 0, TAU); c.arc(0, 0, R * 0.34, 0, TAU, true); c.clip();
  c.fillStyle = g; c.fillRect(-R, -R, R * 2, R * 2);
  const rays = c.createConicGradient(-.63, 0, 0);
  for (const start of [0, .5]) {
    for (const [offset, color] of [[0,'#00000000'], [.056,'#e3f0ff08'], [.074,'#cfe5ff41'],
      [.078,'#fff4e735'], [.085,'#ffa5610b'], [.11,'#00000000']]) rays.addColorStop(start + offset, color);
  }
  c.fillStyle = rays; c.fillRect(-R, -R, R * 2, R * 2);
}

// ---------- Animation ----------
// Spinning, the arm and the light all ease, and drawing stops once everything is still.
let spin = 0, speed = 0, armT = 0, progress = 0, last = 0, awake = false;
const glow = [...tint];
function wake() { backDirty = true; if (!awake) { awake = true; last = performance.now(); requestAnimationFrame(frame); } }

function frame(now) {
  if (window.innerWidth !== W || window.innerHeight !== H) resize();
  if (!W || !H) { awake = false; return; }
  const dt = Math.max(0, Math.min(0.1, (now - last) / 1000)); last = now;
  const playing = !!(song && song.playing);
  const goal = playing ? RPM[S.rpm] / 60 * TAU : 0;
  speed += (goal - speed) * Math.min(1, dt * (playing ? 1.6 : 0.9)); // spin up, then coast to a stop
  if (Math.abs(goal - speed) < 0.002) speed = goal;
  spin = (spin + speed * dt) % TAU;
  const armGoal = song ? 1 : 0;
  armT += Math.sign(armGoal - armT) * Math.min(Math.abs(armGoal - armT), dt * 0.8);
  progress = playing ? progress + dt / 240 : song ? progress : 0;
  const want = S.tint && song && song.art ? tint : [120, 80, 50];
  for (let i = 0; i < 3; i++) glow[i] += (want[i] - glow[i]) * Math.min(1, dt * 2);

  if (backDirty || glow.some((v, i) => Math.abs(v - want[i]) > 0.5)) drawBack();
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.drawImage(back, 0, 0);
  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.save(); ctx.translate(cx, cy); ctx.rotate(spin);
  ctx.drawImage(record, -R, -R, R * 2, R * 2);
  ctx.restore();
  ctx.drawImage(sheen, cx - R, cy - R, R * 2, R * 2);
  dial(ctx, cx, cy, R * .024);
  drawArm(armT);

  const moving = speed !== goal || speed > 0 || armT !== armGoal || glow.some((v, i) => Math.abs(v - want[i]) > 0.5);
  if (moving) requestAnimationFrame(frame); else awake = false;
}

// ---------- Setup ----------
function resize() {
  W = window.innerWidth; H = window.innerHeight;
  DPR = Math.min(window.devicePixelRatio || 1, 2, 8192 / Math.max(W, H, 1));
  canvas.width = Math.ceil(W * DPR); canvas.height = Math.ceil(H * DPR);
  layout(); drawRecord(); prepare(sheen, R * 2, R * 2, drawSheen); backDirty = deckDirty = true;
}

window.livelyPropertyListener = (name, val) => {
  switch (name) {
    case 'rpm': S.rpm = +val; break;
    case 'caption': S.caption = !!val; layout(); drawRecord(); prepare(sheen, R * 2, R * 2, drawSheen); break;
    case 'tint': S.tint = !!val; break;
    case 'wood': S.wood = +val; break;
  }
  deckDirty = true; wake();
};

// Dragging the knob up raises the volume; a full sweep takes about a third of the screen's height.
let grab = null;
document.addEventListener('mousedown', e => {
  if (volume !== null && !e.button && Math.hypot(e.clientX - knob.x, e.clientY - knob.y) < knob.r * 1.4) grab = { y: e.clientY, from: volume };
});
document.addEventListener('mousemove', e => {
  if (!grab) return;
  const next = Math.round(Math.min(1, Math.max(0, grab.from + (grab.y - e.clientY) / (H * 0.33))) * 100) / 100;
  if (next === volume) return;
  volume = next; wake();
  if (window.__gw) window.__gw.setVolume(volume);
});
document.addEventListener('mouseup', () => { grab = null; });

// The pictures are gone once the graphics driver restarts, and Windows may free them while paused.
const redraw = () => { W = 0; wake(); };
for (const c of [canvas, record, back, deck, sheen]) c.addEventListener('contextrestored', redraw);
document.addEventListener('visibilitychange', () => { if (!document.hidden) redraw(); });
window.addEventListener('resize', wake);
resize();
wake();
})();
