(() => {
'use strict';

// ---------- Settings (gitwall / Lively properties) ----------
const S = { rgb: true, rainbow: true, hue: 186, labels: true, cinema: true };

const canvas = document.getElementById('c'), ctx = canvas.getContext('2d');
const tip = document.getElementById('tip');
// The part's name over its details, one per line. Names of the PC's parts come from Windows and
// drivers, so they are shown as text, never read as markup.
const [tipName, tipInfo] = tip.children;
const TAU = Math.PI * 2;
// The board is laid out on a 1920×1080 grid and scaled to cover the screen.
const BW = 1920, BH = 1080;
let W = 0, H = 0, DPR = 1, scale = 1, ox = 0, oy = 0;

// Deterministic randomness so the board looks the same every time.
let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) - 1) / 2147483646;
const rr = (a, b) => a + rnd() * (b - a);

// ---------- Parts ----------
const PARTS = [
  { id: 'io', name: 'Rear I/O', info: 'USB, network and audio ports', x: 150, y: 110, w: 230, h: 420 },
  { id: 'vrm', name: 'Power stages (VRM)', info: 'Turn 12 V into the ~1.2 V the CPU needs', x: 430, y: 150, w: 470, h: 90 },
  { id: 'vrm2', name: 'Power stages (VRM)', info: 'Turn 12 V into the ~1.2 V the CPU needs', x: 430, y: 260, w: 90, h: 330 },
  { id: 'cpu', name: 'CPU', info: 'Flagship · 24 cores · 48 threads · 6.0 GHz boost · 128 MB cache', x: 570, y: 280, w: 270, h: 270 },
  { id: 'ram', name: 'Memory (DDR5)', info: '4 × 48 GB · 192 GB · DDR5-8400 · CL36', x: 950, y: 150, w: 190, h: 470 },
  { id: 'power', name: '24-pin power', info: 'Main power from a 1600 W Titanium power supply', x: 1200, y: 200, w: 70, h: 300 },
  { id: 'ssd', name: 'NVMe SSD', info: '4 TB · PCIe 5.0 · 14 GB/s · finned heatsink', x: 560, y: 630, w: 420, h: 70 },
  { id: 'chipset', name: 'Chipset', info: 'Routes PCIe 5.0, USB4, SATA and Wi-Fi 7', x: 1220, y: 560, w: 190, h: 170 },
  { id: 'gpu', name: 'Graphics card', info: '32 GB GDDR7 · 21,000+ shader cores · vapor chamber · 3 fans · 575 W', x: 150, y: 760, w: 1300, h: 260 },
  { id: 'sata', name: 'SATA ports', info: 'Connect hard drives and older SSDs', x: 1490, y: 780, w: 90, h: 210 },
  { id: 'cmos', name: 'CMOS battery', info: 'Keeps the clock and BIOS settings alive', x: 1480, y: 600, w: 76, h: 76 },
  { id: 'fan', name: 'Case fan', info: '140 mm · pulls cool air through the case', x: 1620, y: 180, w: 280, h: 280 },
  { id: 'fan2', name: 'Case fan', info: '140 mm · pushes warm air out', x: 1620, y: 520, w: 280, h: 280 },
];
const part = id => PARTS.find(p => p.id === id);
const FANS = [
  { x: 1760, y: 320, r: 130, blades: 9, a: 0, speed: 1.0, kind: 'cpu' },
  { x: 1760, y: 660, r: 130, blades: 9, a: 1, speed: 0.9, kind: 'cpu' },
  { x: 430, y: 890, r: 105, blades: 11, a: 2, speed: 1.3, kind: 'gpu' },
  { x: 800, y: 890, r: 105, blades: 11, a: 3, speed: 1.25, kind: 'gpu' },
  { x: 1170, y: 890, r: 105, blades: 11, a: 4, speed: 1.35, kind: 'gpu' },
];

// ---------- Traces (copper buses between parts) ----------
// A bus is n parallel lines from (x1,y1) to (x2,y2) with one 45° bend.
const traces = [];
function bus(kind, x1, y1, x2, y2, n, gap, color, vertFirst = false) {
  for (let i = 0; i < n; i++) {
    const o = (i - (n - 1) / 2) * gap;
    const a = vertFirst ? [x1 + o, y1] : [x1, y1 + o], b = vertFirst ? [x2 + o, y2] : [x2, y2 + o];
    const pts = [a];
    if (vertFirst) {
      const d = Math.abs(b[0] - a[0]), my = b[1] - Math.sign(b[1] - a[1]) * d;
      pts.push([a[0], my], b);
    } else {
      const d = Math.abs(b[1] - a[1]), mx = b[0] - Math.sign(b[0] - a[0]) * d;
      pts.push([mx, a[1]], b);
    }
    let len = 0;
    for (let k = 1; k < pts.length; k++) len += Math.hypot(pts[k][0] - pts[k - 1][0], pts[k][1] - pts[k - 1][1]);
    traces.push({ pts, len, color, kind });
  }
}
const CYAN = [78, 242, 255], AMBER = [255, 190, 80], VIOLET = [190, 140, 255];
// Each bus carries one kind of traffic; how busy it looks follows the live readings.
bus('mem', 840, 330, 950, 300, 8, 9, CYAN);              // CPU -> RAM
bus('mem', 840, 480, 950, 520, 8, 9, CYAN);
bus('cpu', 700, 550, 700, 630, 6, 10, VIOLET, true);     // CPU -> SSD
bus('gpu', 640, 550, 470, 760, 10, 9, VIOLET, true);     // CPU -> GPU (PCIe x16)
bus('cpu', 980, 665, 1220, 640, 5, 9, VIOLET);           // SSD -> chipset
bus('cpu', 1410, 700, 1490, 850, 4, 10, AMBER, true);    // chipset -> SATA
bus('power', 1270, 350, 900, 200, 6, 9, AMBER);          // 24-pin -> VRM
bus('net', 380, 300, 570, 360, 6, 9, CYAN);              // I/O -> CPU
bus('power', 1300, 560, 1300, 500, 3, 10, AMBER, true);  // chipset -> power
bus('net', 1315, 730, 1180, 760, 6, 9, VIOLET, true);    // chipset -> GPU slot area
const KINDS = ['mem', 'cpu', 'gpu', 'net', 'power'];
const byKind = Object.fromEntries(KINDS.map(k => [k, traces.filter(t => t.kind === k)]));

// Points of trace t between distances d0 and d1 (follows the bends).
function span(t, d0, d1) {
  const out = [pointAt(t, d0)];
  let acc = 0;
  for (let k = 1; k < t.pts.length; k++) {
    acc += Math.hypot(t.pts[k][0] - t.pts[k - 1][0], t.pts[k][1] - t.pts[k - 1][1]);
    if (acc > d0 && acc < d1) out.push(t.pts[k]);
  }
  out.push(pointAt(t, d1));
  return out;
}
function pointAt(t, d) {
  for (let k = 1; k < t.pts.length; k++) {
    const [x0, y0] = t.pts[k - 1], [x1, y1] = t.pts[k], L = Math.hypot(x1 - x0, y1 - y0);
    if (d <= L) return [x0 + (x1 - x0) * d / L, y0 + (y1 - y0) * d / L];
    d -= L;
  }
  return t.pts[t.pts.length - 1];
}

// ---------- Static board (drawn once per resize) ----------
const board = document.createElement('canvas');

function rect(c, x, y, w, h, r) { c.beginPath(); c.roundRect(x, y, w, h, r); }
// Metal lit from the top left: a dull base with a bright, narrow highlight where the light glances off.
function metal(c, x, y, w, h, light = 1) {
  const g = c.createLinearGradient(x, y, x + w, y + h);
  g.addColorStop(0, `hsl(210,6%,${58 * light}%)`); g.addColorStop(0.3, `hsl(210,8%,${80 * light}%)`);
  g.addColorStop(0.4, `hsl(210,10%,${97 * light}%)`); g.addColorStop(0.5, `hsl(210,7%,${66 * light}%)`);
  g.addColorStop(0.7, `hsl(210,6%,${50 * light}%)`); g.addColorStop(1, `hsl(210,8%,${68 * light}%)`);
  return g;
}
// A soft shadow under a raised part, thrown away from the light at the top left. Shadow offsets
// and blur are in canvas pixels, so they are scaled by hand.
function drop(c, x, y, w, h, r, depth = 10) {
  const k = scale * DPR;
  c.save();
  c.shadowColor = 'rgba(0,0,0,.7)'; c.shadowBlur = depth * 2.2 * k; c.shadowOffsetX = depth * 0.7 * k; c.shadowOffsetY = depth * k;
  c.fillStyle = '#000'; rect(c, x, y, w, h, r); c.fill();
  c.restore();
}
// Fine lines along brushed metal.
function brushed(c, x, y, w, h, r) {
  c.save(); rect(c, x, y, w, h, r); c.clip();
  c.strokeStyle = 'rgba(255,255,255,.05)'; c.lineWidth = 0.6; c.beginPath();
  for (let yy = y + 1; yy < y + h; yy += 2.2) { c.moveTo(x, yy); c.lineTo(x + w, yy + rr(-0.4, 0.4)); }
  c.stroke(); c.restore();
}
// Random grey grain, tiled for the circuit board's texture and the film grain.
const grain = document.createElement('canvas');
grain.width = grain.height = 192;
{
  const g = grain.getContext('2d'), img = g.createImageData(192, 192);
  for (let i = 0; i < img.data.length; i += 4) { img.data[i] = img.data[i + 1] = img.data[i + 2] = Math.random() * 255; img.data[i + 3] = 255; }
  g.putImageData(img, 0, 0);
}
function text(c, s, x, y, size = 12, color = 'rgba(225,235,230,.55)', align = 'left') {
  c.font = `${size}px Consolas, "Cascadia Mono", monospace`; c.fillStyle = color; c.textAlign = align; c.fillText(s, x, y);
}
function chip(c, x, y, w, h, label) {
  c.fillStyle = 'rgba(0,0,0,.45)'; rect(c, x + 2, y + 3, w, h, 3); c.fill();
  const g = c.createLinearGradient(x, y, x, y + h); g.addColorStop(0, '#2a2d31'); g.addColorStop(1, '#141618');
  c.fillStyle = g; rect(c, x, y, w, h, 3); c.fill();
  c.strokeStyle = 'rgba(255,255,255,.08)'; c.lineWidth = 1; c.stroke();
  if (label) text(c, label, x + w / 2, y + h / 2 + 4, Math.min(11, h * 0.4), 'rgba(200,205,210,.5)', 'center');
}
function capacitor(c, x, y, r) {
  c.fillStyle = 'rgba(0,0,0,.4)'; c.beginPath(); c.arc(x + 2, y + 3, r, 0, TAU); c.fill();
  const g = c.createRadialGradient(x - r * 0.3, y - r * 0.3, r * 0.1, x, y, r);
  g.addColorStop(0, '#e9edf0'); g.addColorStop(1, '#7d868d');
  c.fillStyle = g; c.beginPath(); c.arc(x, y, r, 0, TAU); c.fill();
  c.strokeStyle = 'rgba(40,45,50,.6)'; c.lineWidth = 1.2;
  c.beginPath(); c.moveTo(x - r * 0.5, y); c.lineTo(x + r * 0.5, y); c.moveTo(x, y - r * 0.5); c.lineTo(x, y + r * 0.5); c.stroke();
}
function heatsink(c, x, y, w, h, vertical) {
  drop(c, x, y, w, h, 6, 7);
  c.fillStyle = metal(c, x, y, w, h, 0.62); rect(c, x, y, w, h, 6); c.fill();
  brushed(c, x, y, w, h, 6);
  // Deep channels between machined fins, with a narrow reflection on the lit edge.
  for (let i = 7; i < (vertical ? h : w) - 6; i += 9) {
    for (const [offset, width, color] of [[0, 5, '#0a0e13c9'], [0, 1.5, '#0009'], [5, 1, '#f3f4ff9e']]) {
      c.fillStyle = color;
      if (vertical) c.fillRect(x + 5, y + i + offset, w - 10, width);
      else c.fillRect(x + i + offset, y + 5, width, h - 10);
    }
  }
  c.strokeStyle = 'rgba(255,255,255,.12)'; c.lineWidth = 1; rect(c, x, y, w, h, 6); c.stroke();
}

function drawBoard() {
  board.width = Math.ceil(BW * scale * DPR); board.height = Math.ceil(BH * scale * DPR);
  const c = board.getContext('2d');
  c.setTransform(scale * DPR, 0, 0, scale * DPR, 0, 0);
  seed = 7;

  // PCB
  const g = c.createRadialGradient(BW * 0.45, BH * 0.45, 100, BW * 0.5, BH * 0.5, BW * 0.75);
  g.addColorStop(0, '#0f2a1f'); g.addColorStop(1, '#06140e');
  c.fillStyle = g; c.fillRect(0, 0, BW, BH);
  // glossy solder mask: fine texture, and a sheen from the light at the top left
  c.save(); c.globalAlpha = 0.05; c.globalCompositeOperation = 'overlay'; c.fillStyle = c.createPattern(grain, 'repeat'); c.fillRect(0, 0, BW, BH); c.restore();
  const sheen = c.createLinearGradient(0, 0, BW, BH);
  sheen.addColorStop(0, 'rgba(190,255,225,.10)'); sheen.addColorStop(0.4, 'rgba(190,255,225,0)'); sheen.addColorStop(1, 'rgba(0,0,0,.22)');
  c.fillStyle = sheen; c.fillRect(0, 0, BW, BH);
  c.fillStyle = 'rgba(120,255,190,.035)';
  for (let x = 0; x < BW; x += 12) for (let y = 0; y < BH; y += 12) c.fillRect(x, y, 1, 1);
  // faint background routing
  c.strokeStyle = 'rgba(90,200,150,.08)'; c.lineWidth = 1.5;
  for (let i = 0; i < 140; i++) {
    let x = rr(0, BW), y = rr(0, BH);
    c.beginPath(); c.moveTo(x, y);
    for (let s = 0; s < 3; s++) {
      const d = rr(40, 220);
      if (rnd() < 0.5) x += (rnd() < 0.5 ? -1 : 1) * d; else y += (rnd() < 0.5 ? -1 : 1) * d;
      c.lineTo(x, y);
    }
    c.stroke();
    c.fillStyle = 'rgba(200,170,90,.25)'; c.beginPath(); c.arc(x, y, 2.2, 0, TAU); c.fill();
  }
  // copper buses
  c.lineCap = 'round'; c.lineJoin = 'round';
  for (const t of traces) {
    c.strokeStyle = 'rgba(190,150,80,.35)'; c.lineWidth = 2;
    c.beginPath(); t.pts.forEach(([x, y], i) => i ? c.lineTo(x, y) : c.moveTo(x, y)); c.stroke();
    // a bright edge on the side facing the light makes the copper look raised
    c.save(); c.translate(-0.8, -0.8); c.strokeStyle = 'rgba(255,225,160,.3)'; c.lineWidth = 0.9; c.stroke(); c.restore();
  }
  // mounting holes
  for (const [x, y] of [[90, 80], [1180, 80], [90, 690], [1180, 690], [1580, 80], [1580, 1000]]) {
    c.fillStyle = '#c9a85a'; c.beginPath(); c.arc(x, y, 14, 0, TAU); c.fill();
    c.fillStyle = '#05100b'; c.beginPath(); c.arc(x, y, 8, 0, TAU); c.fill();
  }

  // rear I/O shroud
  const io = part('io');
  drop(c, io.x, io.y, io.w, io.h, 10, 9);
  c.fillStyle = metal(c, io.x, io.y, io.w, io.h, 0.38); rect(c, io.x, io.y, io.w, io.h, 10); c.fill();
  brushed(c, io.x, io.y, io.w, io.h, 10);
  c.strokeStyle = 'rgba(255,255,255,.1)'; c.stroke();
  for (let i = 0; i < 9; i++) { c.strokeStyle = 'rgba(0,0,0,.35)'; c.lineWidth = 3; c.beginPath(); c.moveTo(io.x + 30, io.y + 60 + i * 34); c.lineTo(io.x + io.w - 30, io.y + 30 + i * 34); c.stroke(); }
  text(c, 'gitwall', io.x + io.w / 2, io.y + io.h - 24, 18, 'rgba(255,255,255,.35)', 'center');

  // VRM heatsinks + chokes
  const v1 = part('vrm'), v2 = part('vrm2');
  heatsink(c, v1.x, v1.y, v1.w, v1.h, false);
  heatsink(c, v2.x, v2.y, v2.w, v2.h, true);
  for (let i = 0; i < 9; i++) chip(c, 590 + i * 30, 250, 22, 18);

  // CPU socket and heat spreader
  const cp = part('cpu');
  c.fillStyle = '#1a1c1f'; rect(c, cp.x - 22, cp.y - 22, cp.w + 44, cp.h + 44, 8); c.fill();
  c.strokeStyle = 'rgba(200,205,210,.35)'; c.lineWidth = 3; rect(c, cp.x - 22, cp.y - 22, cp.w + 44, cp.h + 44, 8); c.stroke();
  c.fillStyle = '#1b5e3a'; rect(c, cp.x - 8, cp.y - 8, cp.w + 16, cp.h + 16, 4); c.fill();
  drop(c, cp.x, cp.y, cp.w, cp.h, 14, 8);
  c.fillStyle = metal(c, cp.x, cp.y, cp.w, cp.h, 0.8); rect(c, cp.x, cp.y, cp.w, cp.h, 14); c.fill();
  brushed(c, cp.x, cp.y, cp.w, cp.h, 14);
  c.strokeStyle = 'rgba(255,255,255,.4)'; c.lineWidth = 1.5; c.stroke();
  text(c, 'GW-9990X', cp.x + 24, cp.y + 46, 20, 'rgba(40,45,50,.75)');
  text(c, '24-CORE  6.0 GHz', cp.x + 24, cp.y + 70, 12, 'rgba(40,45,50,.6)');
  text(c, 'DIFFUSED IN 2026', cp.x + 24, cp.y + cp.h - 46, 11, 'rgba(40,45,50,.5)');
  text(c, '9X4-2B71  ▲', cp.x + 24, cp.y + cp.h - 28, 11, 'rgba(40,45,50,.5)');
  for (let i = 0; i < 7; i++) capacitor(c, cp.x - 40 + i * 52, cp.y + cp.h + 46, 9);
  for (let i = 0; i < 5; i++) capacitor(c, cp.x + cp.w + 46, cp.y + 20 + i * 52, 9);

  // RAM: four sticks
  const ram = part('ram');
  for (let i = 0; i < 4; i++) {
    const x = ram.x + i * 48;
    c.fillStyle = '#121416'; rect(c, x - 4, ram.y - 10, 38, ram.h + 20, 3); c.fill(); // slot
    c.fillStyle = '#d7dbe0'; c.fillRect(x - 4, ram.y - 10, 38, 6); c.fillRect(x - 4, ram.y + ram.h + 4, 38, 6);
    c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, x + 4, ram.y + 6, 30, ram.h - 20, 3); c.fill();
    const rg = c.createLinearGradient(x, 0, x + 30, 0);
    rg.addColorStop(0, '#59616b'); rg.addColorStop(0.5, '#a9b2bc'); rg.addColorStop(1, '#4b535d');
    c.fillStyle = rg; rect(c, x, ram.y + 30, 30, ram.h - 50, 3); c.fill();
    c.fillStyle = '#d9b45a'; c.fillRect(x, ram.y + 30, 30, 3); c.fillRect(x, ram.y + ram.h - 23, 30, 3);
    c.strokeStyle = 'rgba(0,0,0,.3)'; c.lineWidth = 1;
    for (let y = ram.y + 60; y < ram.y + ram.h - 30; y += 14) { c.beginPath(); c.moveTo(x + 4, y); c.lineTo(x + 26, y + 6); c.stroke(); }
    text(c, 'DDR5', x + 15, ram.y + ram.h - 34, 9, 'rgba(20,24,28,.7)', 'center');
    text(c, `A${i + 1}`, x + 15, ram.y + ram.h + 28, 10, undefined, 'center');
  }

  // 24-pin power
  const pw = part('power');
  c.fillStyle = '#e8e8e2'; rect(c, pw.x, pw.y, pw.w, pw.h, 4); c.fill();
  c.fillStyle = '#1a1a1a';
  for (let i = 0; i < 24; i++) rect(c, pw.x + 8 + (i % 2) * 30, pw.y + 10 + (i >> 1) * 24, 24, 18, 3), c.fill();
  text(c, 'ATX_PWR', pw.x + pw.w / 2, pw.y + pw.h + 20, 11, undefined, 'center');

  // M.2 SSD
  const sd = part('ssd');
  drop(c, sd.x, sd.y, sd.w, sd.h, 4, 5);
  c.fillStyle = '#123828'; rect(c, sd.x, sd.y, sd.w, sd.h, 4); c.fill();
  chip(c, sd.x + 30, sd.y + 12, 90, 46, 'NAND');
  chip(c, sd.x + 140, sd.y + 12, 90, 46, 'NAND');
  chip(c, sd.x + 250, sd.y + 14, 60, 42, 'CTRL');
  c.fillStyle = '#d4b25c'; for (let i = 0; i < 16; i++) c.fillRect(sd.x + sd.w - 4, sd.y + 6 + i * 3.6, 8, 2);
  heatsink(c, sd.x + 14, sd.y - 6, 330, sd.h + 4, false);
  c.fillStyle = 'rgba(10,12,14,.8)'; rect(c, sd.x + 120, sd.y + 18, 120, 30, 4); c.fill();
  text(c, 'GEN5  14 GB/s', sd.x + 180, sd.y + 38, 12, 'rgba(78,242,255,.75)', 'center');
  text(c, 'M.2_1  NVMe 4TB', sd.x, sd.y - 14, 11);

  // Chipset heatsink
  const cs = part('chipset');
  heatsink(c, cs.x, cs.y, cs.w, cs.h, false);
  c.fillStyle = 'rgba(10,12,14,.75)'; rect(c, cs.x + 35, cs.y + 50, cs.w - 70, cs.h - 100, 6); c.fill();
  text(c, 'GW X990', cs.x + cs.w / 2, cs.y + cs.h / 2 + 7, 20, 'rgba(78,242,255,.6)', 'center');

  // SATA ports
  const st = part('sata');
  for (let i = 0; i < 4; i++) {
    c.fillStyle = '#121416'; rect(c, st.x, st.y + i * 54, st.w, 42, 4); c.fill();
    c.fillStyle = '#2a2d31'; rect(c, st.x + 12, st.y + i * 54 + 12, st.w - 24, 18, 3); c.fill();
  }
  text(c, 'SATA6G', st.x + st.w / 2, st.y - 10, 11, undefined, 'center');

  // CMOS battery
  const cm = part('cmos'), cx = cm.x + cm.w / 2, cy = cm.y + cm.h / 2;
  const bg = c.createRadialGradient(cx - 12, cy - 12, 4, cx, cy, 38);
  bg.addColorStop(0, '#f2f4f6'); bg.addColorStop(1, '#8d969e');
  c.fillStyle = bg; c.beginPath(); c.arc(cx, cy, 36, 0, TAU); c.fill();
  text(c, 'CR2032', cx, cy + 4, 11, 'rgba(40,45,50,.7)', 'center');

  // GPU: shroud, backplate edge, PCIe fingers
  const gp = part('gpu');
  drop(c, gp.x, gp.y, gp.w, gp.h, 18, 18);
  const sg = c.createLinearGradient(0, gp.y, 0, gp.y + gp.h);
  sg.addColorStop(0, '#30343b'); sg.addColorStop(0.5, '#1d2025'); sg.addColorStop(1, '#2a2e34');
  c.fillStyle = sg; rect(c, gp.x, gp.y, gp.w, gp.h, 18); c.fill();
  c.strokeStyle = 'rgba(255,255,255,.12)'; c.lineWidth = 2; c.stroke();
  c.strokeStyle = 'rgba(255,255,255,.05)'; c.lineWidth = 1;
  for (let i = 0; i < 26; i++) { c.beginPath(); c.moveTo(gp.x + 20 + i * 50, gp.y + 8); c.lineTo(gp.x + i * 50 - 40, gp.y + gp.h - 8); c.stroke(); }
  text(c, 'GW GRAPHICS  32G', gp.x + 30, gp.y + 34, 15, 'rgba(255,255,255,.45)');
  // a small status screen and the 16-pin power connector of a flagship card
  const lcd = c.createLinearGradient(0, gp.y + 60, 0, gp.y + 170);
  lcd.addColorStop(0, '#0a1a22'); lcd.addColorStop(1, '#04090c');
  c.fillStyle = lcd; rect(c, gp.x + gp.w - 158, gp.y + 70, 128, 100, 8); c.fill();
  c.strokeStyle = 'rgba(78,242,255,.35)'; c.lineWidth = 2; c.stroke();
  text(c, '575 W', gp.x + gp.w - 94, gp.y + 112, 24, 'rgba(255,190,80,.85)', 'center');
  text(c, 'VAPOR CHAMBER', gp.x + gp.w - 94, gp.y + 142, 10, 'rgba(200,215,225,.55)', 'center');
  c.fillStyle = '#0b0c0e'; rect(c, gp.x + gp.w - 250, gp.y - 22, 110, 30, 4); c.fill();
  c.fillStyle = '#c9a85a'; for (let i = 0; i < 12; i++) c.fillRect(gp.x + gp.w - 242 + i * 8.5, gp.y - 14, 5, 12);
  c.fillStyle = 'rgba(255,180,60,.9)'; c.fillRect(gp.x + gp.w - 250, gp.y + 2, 110, 3);
  text(c, '12V-2x6', gp.x + gp.w - 195, gp.y - 30, 11, undefined, 'center');
  c.fillStyle = '#d4b25c'; for (let i = 0; i < 60; i++) c.fillRect(gp.x + 340 + i * 9, gp.y - 10, 5, 10);
  text(c, 'PCIE_X16', gp.x + 340, gp.y - 18, 11);
  // case fan frames
  for (const id of ['fan', 'fan2']) {
    const p = part(id);
    drop(c, p.x, p.y, p.w, p.h, 20, 10);
    c.fillStyle = '#1b1d20'; rect(c, p.x, p.y, p.w, p.h, 20); c.fill();
    c.fillStyle = '#9aa0a6'; for (const [dx, dy] of [[18, 18], [p.w - 18, 18], [18, p.h - 18], [p.w - 18, p.h - 18]]) { c.beginPath(); c.arc(p.x + dx, p.y + dy, 6, 0, TAU); c.fill(); }
  }
  // fan rings (blades animate)
  for (const f of FANS) {
    c.fillStyle = 'rgba(0,0,0,.55)'; c.beginPath(); c.arc(f.x + 4, f.y + 6, f.r + 10, 0, TAU); c.fill();
    c.fillStyle = '#16181b'; c.beginPath(); c.arc(f.x, f.y, f.r + 8, 0, TAU); c.fill();
    c.strokeStyle = 'rgba(255,255,255,.12)'; c.lineWidth = 2; c.stroke();
    c.fillStyle = '#0a0b0c'; c.beginPath(); c.arc(f.x, f.y, f.r, 0, TAU); c.fill();
  }

  // Fins inside the shroud show through the gaps between the blades.
  for (const f of FANS) {
    c.save(); c.beginPath(); c.arc(f.x, f.y, f.r - 2, 0, TAU); c.clip();
    for (let i = -f.r; i < f.r; i += 5) {
      c.fillStyle = f.kind === 'gpu' ? '#35383b' : '#191e21';
      c.fillRect(f.x + i, f.y - f.r, 1.6, f.r * 2);
    }
    c.restore();
  }
  for (const p of [gp, io, part('fan'), part('fan2')]) {
    for (const x of [p.x + 17, p.x + p.w - 17]) for (const y of [p.y + 17, p.y + p.h - 17]) {
      c.fillStyle = '#090b0d'; c.beginPath(); c.arc(x + 1, y + 2, 8, 0, TAU); c.fill();
      c.fillStyle = metal(c, x - 6, y - 6, 12, 12); c.beginPath(); c.arc(x, y, 6, 0, TAU); c.fill();
      c.fillStyle = '#202328'; c.fillRect(x - 4, y - 1, 8, 2); c.fillRect(x - 1, y - 4, 2, 8);
    }
  }
  // small SMD parts scattered on empty board
  for (let i = 0; i < 260; i++) {
    const x = rr(0, BW), y = rr(0, BH);
    if (PARTS.some(p => x > p.x - 30 && x < p.x + p.w + 30 && y > p.y - 30 && y < p.y + p.h + 30)) continue;
    if (rnd() < 0.5) { c.fillStyle = '#1d1a17'; c.fillRect(x, y, 10, 5); c.fillStyle = 'rgba(200,195,185,.6)'; c.fillRect(x, y, 2, 5); c.fillRect(x + 8, y, 2, 5); }
    else chip(c, x, y, rr(14, 30), rr(10, 22));
  }
  // Plated vias and soldered resistor banks along the free edges of the board.
  for (const [x, y, rows, cols] of [[470, 55, 4, 22], [1340, 220, 14, 7], [1650, 870, 6, 10], [160, 615, 5, 12]]) {
    for (let row = 0; row < rows; row++) for (let col = 0; col < cols; col++) {
      const u = x + col * 20, v = y + row * 16;
      if (col % 4 === 0 || row === 0) {
        c.strokeStyle = '#be985a99'; c.lineWidth = 1.2;
        c.beginPath(); c.arc(u, v, 2.6, 0, TAU); c.stroke();
        c.fillStyle = '#04110e'; c.fill();
      } else {
        c.fillStyle = metal(c, u, v, 12, 6, .88); c.fillRect(u, v, 12, 6);
        c.fillStyle = row % 3 ? '#25252b' : '#81633d'; c.fillRect(u + 2, v, 8, 6);
        c.fillStyle = '#0006'; c.fillRect(u, v + 6, 13, 2);
      }
    }
  }
  // silkscreen
  text(c, 'GW-X990 EXTREME MOTHERBOARD  REV 2.0', 1050, 1060, 13);
  text(c, 'CPU_FAN', 860, 150, 11); text(c, 'DIMM_A1-A4', 950, 135, 11); text(c, 'CHA_FAN1', 1600, 165, 11); text(c, 'CHA_FAN2', 1600, 505, 11);
}

// ---------- Live readings ----------
// gitwall (or Lively) calls livelySystemInformation every second because LivelyInfo.json asks for
// --system-information. Until the first reading, or in a plain browser, the board idles on its own.
let live = null;
const level = { cpu: 0.3, gpu: 0.2, mem: 0.3, net: 0.1, power: 0.25 }, target = { ...level };
window.livelySystemInformation = json => {
  const d = typeof json === 'string' ? JSON.parse(json) : json;
  if (!d || !(d.TotalRam > 0) || ![d.CurrentCpu, d.CurrentGpu3D, d.CurrentRamAvail,
    d.CurrentNetDown, d.CurrentNetUp].every(Number.isFinite)) return;
  live = d;
  if (hover) tipInfo.textContent = info(hover);
  target.cpu = Math.max(0, Math.min(1, d.CurrentCpu / 100));
  target.gpu = Math.max(0, Math.min(1, d.CurrentGpu3D / 100));
  target.mem = Math.min(1, target.cpu * 0.7 + (1 - d.CurrentRamAvail / d.TotalRam) * 0.3);
  // 10 MB/s or more is a full bus.
  target.net = Math.min(1, Math.log10(1 + (d.CurrentNetDown + d.CurrentNetUp) / 1024) / 4);
  target.power = (target.cpu + target.gpu) / 2;
};
const pct = v => `${Math.round(v)}%`;
const gb = mb => (mb / 1024).toFixed(1);
function rate(bytes) {
  return bytes >= 1048576 ? `${(bytes / 1048576).toFixed(1)} MB/s` : `${Math.round(bytes / 1024)} KB/s`;
}
// Hover text for a part: the real hardware and how busy it is, once readings arrive.
function info(p) {
  if (!live) return p.info;
  const threads = navigator.hardwareConcurrency;
  switch (p.id) {
    case 'cpu': return `${live.NameCpu}\n${threads} threads · ${pct(live.CurrentCpu)} busy`;
    case 'ram': return `${gb(live.TotalRam - live.CurrentRamAvail)} of ${gb(live.TotalRam)} GB in use`;
    case 'gpu': return `${live.NameGpu}\n${pct(live.CurrentGpu3D)} busy`;
    case 'io': return `${live.NameNetCard || 'Network'}\n↓ ${rate(live.CurrentNetDown)} · ↑ ${rate(live.CurrentNetUp)}`;
    default: return p.info;
  }
}
// Small glowing readouts printed on the parts.
function readouts() {
  if (!live) return;
  const cp = part('cpu'), ram = part('ram'), gp = part('gpu'), io = part('io');
  ctx.save();
  ctx.textAlign = 'center';
  // on the bright heat spreader the CPU's figure is dark ink with a cyan edge
  ctx.shadowColor = 'rgba(78,242,255,.8)'; ctx.shadowBlur = 8; ctx.fillStyle = '#062a35';
  ctx.font = '600 54px "Segoe UI", system-ui, sans-serif';
  ctx.fillText(pct(live.CurrentCpu), cp.x + cp.w / 2, cp.y + cp.h / 2 + 18);
  ctx.font = '13px Consolas, "Cascadia Mono", monospace';
  ctx.fillText('CPU', cp.x + cp.w / 2, cp.y + cp.h / 2 - 34);
  ctx.shadowColor = '#4ef2ff'; ctx.shadowBlur = 12; ctx.fillStyle = '#bff8ff';
  ctx.fillText(`${gb(live.TotalRam - live.CurrentRamAvail)} / ${gb(live.TotalRam)} GB`, ram.x + 85, ram.y - 44);
  ctx.fillText(`↓ ${rate(live.CurrentNetDown)}`, io.x + io.w / 2, io.y + io.h - 64);
  ctx.fillText(`↑ ${rate(live.CurrentNetUp)}`, io.x + io.w / 2, io.y + io.h - 46);
  ctx.textAlign = 'left'; ctx.font = '600 22px "Segoe UI", system-ui, sans-serif';
  ctx.fillText(`GPU ${pct(live.CurrentGpu3D)}`, gp.x + 30, gp.y + 66);
  ctx.restore();
}

// ---------- Animation ----------
const pulses = [];
function spawnPulse(t, fast) {
  pulses.push({ t, d: 0, v: rr(260, 520) * (fast ? 1.8 : 1), trail: rr(40, 90) });
}

function rgbColor(offset, time, light = 60) {
  const h = S.rainbow ? (time * 40 + offset) % 360 : S.hue;
  return `hsl(${h},100%,${light}%)`;
}

function drawFan(f, time) {
  const r = f.r - 6;
  ctx.save(); ctx.translate(f.x, f.y); ctx.rotate(f.a);
  // swept blades: narrow at the hub, wide at the rim
  const r0 = r * 0.27, sweep = 0.55, root = TAU / f.blades * 0.45, tip = TAU / f.blades * 0.8;
  const P = (rad, a) => [Math.cos(a) * rad, Math.sin(a) * rad];
  for (let i = 0; i < f.blades; i++) {
    const a = i * TAU / f.blades;
    const g = ctx.createLinearGradient(...P(r0, a), ...P(r, a + sweep));
    const shine = 0.5 + 0.5 * Math.cos(a + f.a + 2.2);
    g.addColorStop(0, '#14171c'); g.addColorStop(0.45, '#353d46');
    g.addColorStop(0.76, 'hsl(212,10%,' + (25 + shine * 23) + '%)');
    g.addColorStop(1, '#24292f');
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.moveTo(...P(r0, a));
    ctx.quadraticCurveTo(...P(r * 0.7, a + sweep * 0.25), ...P(r, a + sweep));
    ctx.arc(0, 0, r, a + sweep, a + sweep + tip);
    ctx.quadraticCurveTo(...P(r * 0.62, a + root + sweep * 0.55), ...P(r0, a + root));
    ctx.closePath(); ctx.fill();
    ctx.strokeStyle = 'rgba(255,255,255,.12)'; ctx.lineWidth = 1.2;
    ctx.beginPath(); ctx.moveTo(...P(r0, a)); ctx.quadraticCurveTo(...P(r * 0.7, a + sweep * 0.25), ...P(r, a + sweep)); ctx.stroke();
  }
  ctx.restore();
  // hub
  ctx.fillStyle = metal(ctx, f.x - r * .26, f.y - r * .26, r * .52, r * .52, .46); ctx.beginPath(); ctx.arc(f.x, f.y, r * 0.28, 0, TAU); ctx.fill();
  ctx.fillStyle = 'rgba(255,255,255,.08)'; ctx.beginPath(); ctx.arc(f.x - r * 0.05, f.y - r * 0.05, r * 0.18, 0, TAU); ctx.fill();
  if (S.rgb) {
    ctx.strokeStyle = rgbColor(f.x * 0.2, time); ctx.lineWidth = 3; ctx.globalAlpha = 0.85;
    ctx.beginPath(); ctx.arc(f.x, f.y, f.r + 4, 0, TAU); ctx.stroke(); ctx.globalAlpha = 1;
  }
}

// ---------- Cinematic finish ----------
// Drawn over the board each frame: a slow camera drift, glow around what shines, soft focus toward
// the edges, a warm and cool grade, a vignette, drifting dust and film grain. Glow and focus come
// from a small copy of the frame, so they cost little.
const post = {
  small: document.createElement('canvas'), soft: document.createElement('canvas'), glow: document.createElement('canvas'),
  mask: document.createElement('canvas'), grade: document.createElement('canvas'), sw: 0, sh: 0,
};
const bokeh = document.createElement('canvas');
bokeh.width = bokeh.height = 64;
{
  const g = bokeh.getContext('2d'), r = g.createRadialGradient(32, 32, 0, 32, 32, 32);
  r.addColorStop(0, 'rgba(255,240,215,.55)'); r.addColorStop(0.8, 'rgba(255,240,215,.7)'); r.addColorStop(1, 'rgba(255,240,215,0)');
  g.fillStyle = r; g.fillRect(0, 0, 64, 64);
}
const motes = Array.from({ length: 34 }, () => ({
  x: Math.random(), y: Math.random(), r: 3 + Math.random() ** 2 * 16, vx: (Math.random() - 0.3) * 0.006, vy: -0.002 - Math.random() * 0.006,
  a: 0.03 + Math.random() * 0.08, tw: Math.random() * TAU,
}));
let cam = { x: 0, y: 0 };

function sizePost() {
  const p = post;
  p.sw = Math.min(480, Math.ceil(W / 4)); p.sh = Math.max(1, Math.round(p.sw * H / W));
  for (const c of [p.small, p.soft, p.glow, p.mask, p.grade]) { c.width = p.sw; c.height = p.sh; }
  const cx = p.sw / 2, cy = p.sh / 2, far = Math.hypot(cx, cy);
  // Soft focus grows from nothing at the centre to full at the corners.
  let g = p.mask.getContext('2d'), r = g.createRadialGradient(cx, cy, far * 0.35, cx, cy, far);
  r.addColorStop(0, 'rgba(0,0,0,0)'); r.addColorStop(1, 'rgba(0,0,0,.95)');
  g.fillStyle = r; g.fillRect(0, 0, p.sw, p.sh);
  // Vignette, darkest in the bottom right, away from the light.
  g = p.grade.getContext('2d');
  r = g.createRadialGradient(cx * 0.9, cy * 0.85, far * 0.3, cx, cy, far * 1.05);
  r.addColorStop(0, 'rgba(0,0,0,0)'); r.addColorStop(0.65, 'rgba(0,0,0,.28)'); r.addColorStop(1, 'rgba(0,0,0,.78)');
  g.fillStyle = r; g.fillRect(0, 0, p.sw, p.sh);
}

function finish(dt) {
  const p = post, sc = p.small.getContext('2d'), so = p.soft.getContext('2d'), gl = p.glow.getContext('2d');
  sc.drawImage(canvas, 0, 0, p.sw, p.sh);
  // glow: only what is bright, blurred, added back
  gl.clearRect(0, 0, p.sw, p.sh);
  gl.filter = 'blur(3px) brightness(0.55) contrast(2.8)'; gl.drawImage(p.small, 0, 0); gl.filter = 'none';
  // soft focus: a blurred copy that shows only toward the edges
  so.globalCompositeOperation = 'source-over'; so.clearRect(0, 0, p.sw, p.sh);
  so.filter = 'blur(1.4px)'; so.drawImage(p.small, 0, 0); so.filter = 'none';
  so.globalCompositeOperation = 'destination-in'; so.drawImage(p.mask, 0, 0); // the mask is clear at the centre, so only the edges stay
  so.globalCompositeOperation = 'source-over';
  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.globalAlpha = 1; ctx.drawImage(p.soft, 0, 0, W, H);
  ctx.globalCompositeOperation = 'lighter'; ctx.globalAlpha = 0.5; ctx.drawImage(p.glow, 0, 0, W, H);
  // haze from the key light at the top left, falling off across the board
  const haze = ctx.createRadialGradient(W * 0.1, -H * 0.1, 0, W * 0.1, -H * 0.1, W * 0.8);
  haze.addColorStop(0, 'rgba(255,225,180,.16)'); haze.addColorStop(1, 'rgba(255,225,180,0)');
  ctx.globalAlpha = 1; ctx.fillStyle = haze; ctx.fillRect(0, 0, W, H);
  // a slow glint of light sweeping across the metal
  const t = (time % 16) / 16, sx = (t * 1.6 - 0.3) * W, band = W * 0.12;
  const sweep = ctx.createLinearGradient(sx - band, 0, sx + band, H * 0.35);
  sweep.addColorStop(0, 'rgba(255,240,220,0)'); sweep.addColorStop(0.5, 'rgba(255,240,220,.07)'); sweep.addColorStop(1, 'rgba(255,240,220,0)');
  ctx.globalAlpha = 1; ctx.fillStyle = sweep; ctx.fillRect(0, 0, W, H);
  // dust and out-of-focus specks drifting through the light
  for (const m of motes) {
    m.x = (m.x + m.vx * dt + 1) % 1; m.y = (m.y + m.vy * dt + 1) % 1;
    ctx.globalAlpha = m.a * (0.6 + 0.4 * Math.sin(time * 0.7 + m.tw)) * (1.25 - m.y * 0.6);
    const d = m.r * Math.max(W, H) / 1000;
    ctx.drawImage(bokeh, m.x * W - d, m.y * H - d, d * 2, d * 2);
  }
  // grade: warm light from the top left, cool shadows to the bottom right, then the vignette
  ctx.globalCompositeOperation = 'soft-light'; ctx.globalAlpha = 0.55;
  const tint = ctx.createLinearGradient(0, 0, W, H);
  tint.addColorStop(0, 'rgba(255,170,90,.9)'); tint.addColorStop(0.5, 'rgba(120,150,170,.2)'); tint.addColorStop(1, 'rgba(30,120,170,.9)');
  ctx.fillStyle = tint; ctx.fillRect(0, 0, W, H);
  ctx.globalCompositeOperation = 'source-over'; ctx.globalAlpha = 1; ctx.drawImage(p.grade, 0, 0, W, H);
  // film grain
  const gx = Math.floor(Math.random() * 192), gy = Math.floor(Math.random() * 192);
  ctx.save(); ctx.globalCompositeOperation = 'overlay'; ctx.globalAlpha = 0.045; ctx.translate(-gx, -gy);
  ctx.fillStyle = ctx.createPattern(grain, 'repeat'); ctx.fillRect(gx, gy, W, H); ctx.restore();
}

let pointer = null, hover = null, last = performance.now(), time = 0;
const spawnAcc = Object.fromEntries(KINDS.map(k => [k, 0]));
function frame(now) {
  requestAnimationFrame(frame);
  if (window.innerWidth !== W || window.innerHeight !== H) resize();
  if (!W || !H) return;
  const dt = Math.min(0.1, (now - last) / 1000); last = now; time += dt;

  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.fillStyle = '#06120d'; ctx.fillRect(0, 0, W, H);
  // The camera drifts a few pixels, so the board is drawn a little larger than it needs to be.
  cam = S.cinema ? { x: Math.sin(time * 0.11) * W * 0.008, y: Math.cos(time * 0.083) * H * 0.008 } : { x: 0, y: 0 };
  ctx.drawImage(board, ox + cam.x, oy + cam.y, BW * scale, BH * scale);
  ctx.setTransform(scale * DPR, 0, 0, scale * DPR, (ox + cam.x) * DPR, (oy + cam.y) * DPR);

  // CPU warmth: a slow glow under the heat spreader edges
  if (!live) { // idle demo: a slow, made-up load
    const sim = 0.5 + 0.5 * Math.sin(time * 0.4) * Math.sin(time * 0.13);
    Object.assign(target, { cpu: sim, gpu: sim * 0.7, mem: sim * 0.8, net: 0.2, power: sim * 0.85 });
  }
  for (const k of KINDS) level[k] += (target[k] - level[k]) * Math.min(1, dt * 3);
  const cp = part('cpu'), load = level.cpu;
  ctx.globalCompositeOperation = 'lighter';
  const hg = ctx.createRadialGradient(cp.x + cp.w / 2, cp.y + cp.h / 2, cp.w * 0.45, cp.x + cp.w / 2, cp.y + cp.h / 2, cp.w * 0.85);
  hg.addColorStop(0, `rgba(255,120,40,${0.05 + load * 0.14})`); hg.addColorStop(1, 'rgba(255,120,40,0)');
  ctx.fillStyle = hg; ctx.fillRect(cp.x - cp.w * 0.4, cp.y - cp.h * 0.4, cp.w * 1.8, cp.h * 1.8);

  // data pulses
  for (const k of KINDS) {
    spawnAcc[k] += dt * (0.5 + 14 * level[k]);
    while (spawnAcc[k] > 1) { spawnAcc[k]--; spawnPulse(byKind[k][(rnd() * byKind[k].length) | 0]); }
  }
  ctx.lineCap = 'round';
  for (let i = pulses.length - 1; i >= 0; i--) {
    const p = pulses[i];
    p.d += p.v * dt;
    if (p.d - p.trail > p.t.len) { pulses.splice(i, 1); continue; }
    const [r, g, b] = p.t.color;
    const pts = span(p.t, Math.max(0, p.d - p.trail), Math.min(p.d, p.t.len));
    const tail = pts[0], head = pts[pts.length - 1];
    const lg = ctx.createLinearGradient(tail[0], tail[1], head[0], head[1]);
    lg.addColorStop(0, `rgba(${r},${g},${b},0)`); lg.addColorStop(1, `rgba(${r},${g},${b},.9)`);
    ctx.strokeStyle = lg; ctx.lineWidth = 2.5;
    ctx.beginPath(); pts.forEach(([x, y], i) => i ? ctx.lineTo(x, y) : ctx.moveTo(x, y)); ctx.stroke();
    ctx.fillStyle = `rgba(${r},${g},${b},.35)`; ctx.beginPath(); ctx.arc(head[0], head[1], 5, 0, TAU); ctx.fill();
  }

  // RGB on the RAM and the graphics card
  if (S.rgb) {
    const ram = part('ram');
    for (let i = 0; i < 4; i++) {
      ctx.fillStyle = rgbColor(i * 30, time); ctx.globalAlpha = 0.85;
      ctx.fillRect(ram.x + i * 48 + 2, ram.y + 2, 26, 22);
      ctx.globalAlpha = 0.25; ctx.fillRect(ram.x + i * 48 - 6, ram.y - 6, 42, 38);
      // the light spills onto the board around the sticks
      const sp = ctx.createRadialGradient(ram.x + i * 48 + 15, ram.y + 40, 4, ram.x + i * 48 + 15, ram.y + 40, 150);
      sp.addColorStop(0, rgbColor(i * 30, time, 55).replace('hsl', 'hsla').replace(')', ',.22)')); sp.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.globalAlpha = 1; ctx.fillStyle = sp; ctx.fillRect(ram.x + i * 48 - 135, ram.y - 110, 300, 300);
    }
    const gp = part('gpu');
    for (let i = 0; i < 20; i++) {
      ctx.fillStyle = rgbColor(i * 12, time); ctx.globalAlpha = 0.8;
      ctx.fillRect(gp.x + 30 + i * 62, gp.y + gp.h - 12, 56, 5);
    }
    for (let i = 0; i < 7; i++) {
      const sx = gp.x + 110 + i * 190, sp = ctx.createRadialGradient(sx, gp.y + gp.h + 6, 4, sx, gp.y + gp.h + 6, 130);
      sp.addColorStop(0, rgbColor(i * 50, time, 55).replace('hsl', 'hsla').replace(')', ',.2)')); sp.addColorStop(1, 'rgba(0,0,0,0)');
      ctx.globalAlpha = 1; ctx.fillStyle = sp; ctx.fillRect(sx - 130, gp.y + gp.h - 120, 260, 260);
    }
    ctx.globalAlpha = 1;
  }
  ctx.globalCompositeOperation = 'source-over';

  // fans
  for (const f of FANS) { f.a += dt * f.speed * 9 * (0.3 + 1.4 * level[f.kind]); drawFan(f, time); }

  readouts();
  ctx.globalAlpha = 1;
  if (S.cinema) finish(dt);

  // highlight the part under the mouse
  ctx.setTransform(scale * DPR, 0, 0, scale * DPR, (ox + cam.x) * DPR, (oy + cam.y) * DPR);
  updateHover();
  if (hover) {
    ctx.strokeStyle = 'rgba(78,242,255,.9)'; ctx.lineWidth = 2; ctx.shadowColor = '#4ef2ff'; ctx.shadowBlur = 16;
    ctx.beginPath(); ctx.roundRect(hover.x, hover.y, hover.w, hover.h, 10); ctx.stroke();
    ctx.shadowBlur = 0;
  }
}

// ---------- Mouse: hover a part for its name, click to send a burst of data ----------
// Invert the same camera translation and scale used to draw this frame. A stationary
// pointer can cross a part's edge as the camera moves underneath it.
function boardPoint(e) {
  return { x: (e.clientX - ox - cam.x) / scale, y: (e.clientY - oy - cam.y) / scale };
}
function updateHover() {
  let next = null;
  if (pointer && S.labels) {
    const { x, y } = boardPoint(pointer);
    next = PARTS.find(p => x >= p.x && x < p.x + p.w && y >= p.y && y < p.y + p.h) || null;
  }
  if (next === hover) return;
  hover = next;
  tip.style.opacity = hover ? 1 : 0;
  if (hover) {
    tipName.textContent = hover.name;
    tipInfo.textContent = info(hover);
  }
}
window.addEventListener('pointermove', e => {
  pointer = e;
  tip.style.left = Math.max(0, Math.min(e.clientX + 18, W - 300)) + 'px';
  tip.style.top = Math.max(0, Math.min(e.clientY + 18, H - 90)) + 'px';
});
function leave() { pointer = null; updateHover(); }
document.addEventListener('pointerleave', leave);
window.addEventListener('blur', leave);
window.addEventListener('pointerdown', e => {
  const { x, y } = boardPoint(e);
  const near = traces.filter(t => t.pts.some(([px, py]) => Math.hypot(px - x, py - y) < 260));
  for (const t of near.length ? near : traces) if (rnd() < 0.6) spawnPulse(t, true);
});

// ---------- Setup ----------
function resize() {
  W = window.innerWidth; H = window.innerHeight;
  // Sharp on high-DPI screens, but never larger than the GPU can hold.
  DPR = Math.min(window.devicePixelRatio || 1, 2, 8192 / Math.max(W, H, 1));
  if (!W || !H) return;
  canvas.width = Math.ceil(W * DPR); canvas.height = Math.ceil(H * DPR);
  scale = Math.max(W / BW, H / BH) * 1.04; ox = (W - BW * scale) / 2; oy = (H - BH * scale) / 2;
  drawBoard(); sizePost();
}

// The hue, in degrees, of a color such as "#4ef2ff".
function hueOf(hex) {
  const [r, g, b] = [1, 3, 5].map(i => parseInt(String(hex).slice(i, i + 2), 16) / 255);
  const max = Math.max(r, g, b), d = max - Math.min(r, g, b);
  if (!d || Number.isNaN(d)) return 186;
  const h = max === r ? ((g - b) / d) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4;
  return (h * 60 + 360) % 360;
}

window.livelyPropertyListener = (name, val) => {
  switch (name) {
    case 'rgb': S.rgb = !!val; break;
    case 'rainbow': S.rainbow = !!val; break;
    case 'rgbColor': S.hue = hueOf(val); break;
    case 'cinema': S.cinema = !!val; break;
    case 'labels': S.labels = !!val; updateHover(); break;
  }
};

// While paused, Windows may free the GPU memory behind the canvases. Redraw everything on return.
const redraw = () => { W = 0; };
document.addEventListener('visibilitychange', () => { if (!document.hidden) redraw(); });
canvas.addEventListener('contextrestored', redraw);
resize();
requestAnimationFrame(frame);
})();
