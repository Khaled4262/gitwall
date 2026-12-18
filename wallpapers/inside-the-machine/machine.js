(() => {
'use strict';

// ---------- Settings (gitwall / Lively properties) ----------
const S = { rgb: true, rainbow: true, hue: 186, labels: true };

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
function metal(c, x, y, w, h, light = 1) {
  const g = c.createLinearGradient(x, y, x + w, y + h);
  g.addColorStop(0, `hsl(210,6%,${58 * light}%)`); g.addColorStop(0.35, `hsl(210,8%,${82 * light}%)`);
  g.addColorStop(0.6, `hsl(210,6%,${55 * light}%)`); g.addColorStop(1, `hsl(210,8%,${72 * light}%)`);
  return g;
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
  c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, x + 4, y + 6, w, h, 6); c.fill();
  c.fillStyle = metal(c, x, y, w, h, 0.62); rect(c, x, y, w, h, 6); c.fill();
  c.strokeStyle = 'rgba(0,0,0,.35)'; c.lineWidth = 2;
  c.beginPath();
  if (vertical) for (let yy = y + 8; yy < y + h - 4; yy += 9) { c.moveTo(x + 6, yy); c.lineTo(x + w - 6, yy); }
  else for (let xx = x + 8; xx < x + w - 4; xx += 9) { c.moveTo(xx, y + 6); c.lineTo(xx, y + h - 6); }
  c.stroke();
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
  }
  // mounting holes
  for (const [x, y] of [[90, 80], [1180, 80], [90, 690], [1180, 690], [1580, 80], [1580, 1000]]) {
    c.fillStyle = '#c9a85a'; c.beginPath(); c.arc(x, y, 14, 0, TAU); c.fill();
    c.fillStyle = '#05100b'; c.beginPath(); c.arc(x, y, 8, 0, TAU); c.fill();
  }

  // rear I/O shroud
  const io = part('io');
  c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, io.x + 6, io.y + 8, io.w, io.h, 10); c.fill();
  c.fillStyle = metal(c, io.x, io.y, io.w, io.h, 0.38); rect(c, io.x, io.y, io.w, io.h, 10); c.fill();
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
  c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, cp.x + 5, cp.y + 7, cp.w, cp.h, 14); c.fill();
  c.fillStyle = metal(c, cp.x, cp.y, cp.w, cp.h, 1.02); rect(c, cp.x, cp.y, cp.w, cp.h, 14); c.fill();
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
  c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, sd.x + 4, sd.y + 5, sd.w, sd.h, 4); c.fill();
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
  c.fillStyle = 'rgba(0,0,0,.55)'; rect(c, gp.x + 8, gp.y + 12, gp.w, gp.h, 18); c.fill();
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
  // fan rings (blades animate)
  for (const f of FANS) {
    c.fillStyle = 'rgba(0,0,0,.55)'; c.beginPath(); c.arc(f.x + 4, f.y + 6, f.r + 10, 0, TAU); c.fill();
    c.fillStyle = '#16181b'; c.beginPath(); c.arc(f.x, f.y, f.r + 8, 0, TAU); c.fill();
    c.strokeStyle = 'rgba(255,255,255,.12)'; c.lineWidth = 2; c.stroke();
    c.fillStyle = '#0a0b0c'; c.beginPath(); c.arc(f.x, f.y, f.r, 0, TAU); c.fill();
  }
  // case fan frames
  for (const id of ['fan', 'fan2']) {
    const p = part(id);
    c.fillStyle = 'rgba(0,0,0,.5)'; rect(c, p.x + 6, p.y + 8, p.w, p.h, 20); c.fill();
    c.fillStyle = '#1b1d20'; rect(c, p.x, p.y, p.w, p.h, 20); c.fill();
    c.fillStyle = '#9aa0a6'; for (const [dx, dy] of [[18, 18], [p.w - 18, 18], [18, p.h - 18], [p.w - 18, p.h - 18]]) { c.beginPath(); c.arc(p.x + dx, p.y + dy, 6, 0, TAU); c.fill(); }
  }

  // small SMD parts scattered on empty board
  for (let i = 0; i < 260; i++) {
    const x = rr(0, BW), y = rr(0, BH);
    if (PARTS.some(p => x > p.x - 30 && x < p.x + p.w + 30 && y > p.y - 30 && y < p.y + p.h + 30)) continue;
    if (rnd() < 0.5) { c.fillStyle = '#1d1a17'; c.fillRect(x, y, 10, 5); c.fillStyle = 'rgba(200,195,185,.6)'; c.fillRect(x, y, 2, 5); c.fillRect(x + 8, y, 2, 5); }
    else chip(c, x, y, rr(14, 30), rr(10, 22));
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
  live = d;
  target.cpu = d.CurrentCpu / 100;
  target.gpu = d.CurrentGpu3D / 100;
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
  ctx.shadowColor = '#4ef2ff'; ctx.shadowBlur = 12; ctx.fillStyle = '#bff8ff';
  ctx.textAlign = 'center';
  ctx.font = '600 54px "Segoe UI", system-ui, sans-serif';
  ctx.fillText(pct(live.CurrentCpu), cp.x + cp.w / 2, cp.y + cp.h / 2 + 18);
  ctx.font = '13px Consolas, "Cascadia Mono", monospace';
  ctx.fillText('CPU', cp.x + cp.w / 2, cp.y + cp.h / 2 - 34);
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
    g.addColorStop(0, '#3a3f46'); g.addColorStop(1, '#5d646d');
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
  ctx.fillStyle = '#202328'; ctx.beginPath(); ctx.arc(f.x, f.y, r * 0.26, 0, TAU); ctx.fill();
  ctx.fillStyle = 'rgba(255,255,255,.08)'; ctx.beginPath(); ctx.arc(f.x - r * 0.05, f.y - r * 0.05, r * 0.18, 0, TAU); ctx.fill();
  if (S.rgb) {
    ctx.strokeStyle = rgbColor(f.x * 0.2, time); ctx.lineWidth = 3; ctx.globalAlpha = 0.85;
    ctx.beginPath(); ctx.arc(f.x, f.y, f.r + 4, 0, TAU); ctx.stroke(); ctx.globalAlpha = 1;
  }
}

let hover = null, last = performance.now(), time = 0;
const spawnAcc = Object.fromEntries(KINDS.map(k => [k, 0]));
function frame(now) {
  requestAnimationFrame(frame);
  if (window.innerWidth !== W || window.innerHeight !== H) resize();
  if (!W || !H) return;
  const dt = Math.min(0.1, (now - last) / 1000); last = now; time += dt;

  ctx.setTransform(DPR, 0, 0, DPR, 0, 0);
  ctx.fillStyle = '#06120d'; ctx.fillRect(0, 0, W, H);
  ctx.drawImage(board, ox, oy, BW * scale, BH * scale);
  ctx.setTransform(scale * DPR, 0, 0, scale * DPR, ox * DPR, oy * DPR);

  // CPU warmth: a slow glow under the heat spreader edges
  if (!live) { // idle demo: a slow, made-up load
    const sim = 0.5 + 0.5 * Math.sin(time * 0.4) * Math.sin(time * 0.13);
    Object.assign(target, { cpu: sim, gpu: sim * 0.7, mem: sim * 0.8, net: 0.2, power: sim * 0.85 });
  }
  for (const k of KINDS) level[k] += (target[k] - level[k]) * Math.min(1, dt * 3);
  const cp = part('cpu'), load = level.cpu;
  ctx.globalCompositeOperation = 'lighter';
  const hg = ctx.createRadialGradient(cp.x + cp.w / 2, cp.y + cp.h / 2, cp.w * 0.45, cp.x + cp.w / 2, cp.y + cp.h / 2, cp.w * 0.85);
  hg.addColorStop(0, `rgba(255,120,40,${0.12 + load * 0.18})`); hg.addColorStop(1, 'rgba(255,120,40,0)');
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
    }
    const gp = part('gpu');
    for (let i = 0; i < 20; i++) {
      ctx.fillStyle = rgbColor(i * 12, time); ctx.globalAlpha = 0.8;
      ctx.fillRect(gp.x + 30 + i * 62, gp.y + gp.h - 12, 56, 5);
    }
    ctx.globalAlpha = 1;
  }
  ctx.globalCompositeOperation = 'source-over';

  // fans
  for (const f of FANS) { f.a += dt * f.speed * 9 * (0.3 + 1.4 * level[f.kind]); drawFan(f, time); }

  readouts();

  // highlight the part under the mouse
  if (hover && S.labels) {
    ctx.strokeStyle = 'rgba(78,242,255,.9)'; ctx.lineWidth = 2; ctx.shadowColor = '#4ef2ff'; ctx.shadowBlur = 16;
    ctx.beginPath(); ctx.roundRect(hover.x - 8, hover.y - 8, hover.w + 16, hover.h + 16, 10); ctx.stroke();
    ctx.shadowBlur = 0;
  }
}

// ---------- Mouse: hover a part for its name, click to send a burst of data ----------
function partAt(e) {
  const x = (e.clientX - ox) / scale, y = (e.clientY - oy) / scale;
  return PARTS.find(p => x >= p.x && x <= p.x + p.w && y >= p.y && y <= p.y + p.h) || null;
}
window.addEventListener('pointermove', e => {
  hover = partAt(e);
  if (hover && S.labels) {
    tipName.textContent = hover.name;
    tipInfo.textContent = info(hover);
    tip.style.left = Math.min(e.clientX + 18, W - 300) + 'px'; tip.style.top = Math.min(e.clientY + 18, H - 80) + 'px';
    tip.style.opacity = 1;
  } else tip.style.opacity = 0;
});
window.addEventListener('pointerdown', e => {
  const x = (e.clientX - ox) / scale, y = (e.clientY - oy) / scale;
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
  scale = Math.max(W / BW, H / BH); ox = (W - BW * scale) / 2; oy = (H - BH * scale) / 2;
  drawBoard();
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
    case 'labels': S.labels = !!val; if (!val) tip.style.opacity = 0; break;
  }
};

// While paused, Windows may free the GPU memory behind the canvases. Redraw everything on return.
const redraw = () => { W = 0; };
document.addEventListener('visibilitychange', () => { if (!document.hidden) redraw(); });
canvas.addEventListener('contextrestored', redraw);
resize();
requestAnimationFrame(frame);
})();
