(() => {
'use strict';

// ---------- Settings (gitwall / Lively properties) ----------
const S = { rgb: true, rainbow: true, hue: 186, labels: true, cinema: true };

const canvas = document.getElementById('c');
const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, failIfMajorPerformanceCaveat: true });
const tip = document.getElementById('tip');
// The part's name over its details, one per line. Names of the PC's parts come from Windows and
// drivers, so they are shown as text, never read as markup.
const [tipName, tipInfo] = tip.children;
const TAU = Math.PI * 2;
// The board is laid out on a 1920×1080 grid and scaled to cover the screen: k is how many of the
// screen's pixels one unit of the grid takes.
const BW = 1920, BH = 1080;
let W = 0, H = 0, DPR = 1, scale = 1, ox = 0, oy = 0, k = 1;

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

function drawBoard(c) {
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
let live = null, printed = false;
const level = { cpu: 0.3, gpu: 0.2, mem: 0.3, net: 0.1, power: 0.25 }, target = { ...level };
window.livelySystemInformation = json => {
  const d = typeof json === 'string' ? JSON.parse(json) : json;
  if (!d || !(d.TotalRam > 0) || ![d.CurrentCpu, d.CurrentGpu3D, d.CurrentRamAvail,
    d.CurrentNetDown, d.CurrentNetUp].every(Number.isFinite)) return;
  live = d; printed = false;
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
function readouts(c) {
  const cp = part('cpu'), ram = part('ram'), gp = part('gpu'), io = part('io');
  c.textAlign = 'center';
  // on the bright heat spreader the CPU's figure is dark ink with a cyan edge
  c.shadowColor = 'rgba(78,242,255,.8)'; c.shadowBlur = 8; c.fillStyle = '#062a35';
  c.font = '600 54px "Segoe UI", system-ui, sans-serif';
  c.fillText(pct(live.CurrentCpu), cp.x + cp.w / 2, cp.y + cp.h / 2 + 18);
  c.font = '13px Consolas, "Cascadia Mono", monospace';
  c.fillText('CPU', cp.x + cp.w / 2, cp.y + cp.h / 2 - 34);
  c.shadowColor = '#4ef2ff'; c.shadowBlur = 12; c.fillStyle = '#bff8ff';
  c.fillText(`${gb(live.TotalRam - live.CurrentRamAvail)} / ${gb(live.TotalRam)} GB`, ram.x + 85, ram.y - 44);
  c.fillText(`↓ ${rate(live.CurrentNetDown)}`, io.x + io.w / 2, io.y + io.h - 64);
  c.fillText(`↑ ${rate(live.CurrentNetUp)}`, io.x + io.w / 2, io.y + io.h - 46);
  c.textAlign = 'left'; c.font = '600 22px "Segoe UI", system-ui, sans-serif';
  c.fillText(`GPU ${pct(live.CurrentGpu3D)}`, gp.x + 30, gp.y + 66);
}

// ---------- The sheet ----------
// Every picture the scene is made of, drawn once per size on one sheet that the graphics card keeps:
// the board, and in a strip below it a speck of dust, the readouts and the fans' parts.
const STRIP = 256;
let sheet, art; // the sheet's size and the pictures on it, in board units
// Something for the graphics card to keep. The page draws it itself: every other wallpaper and the
// control panel would have to wait while the graphics card drew it.
function own(w, h) {
  const cv = document.createElement('canvas');
  cv.width = Math.ceil(w); cv.height = Math.ceil(h);
  return cv.getContext('2d', { willReadFrequently: true });
}

function drawSheet() {
  const c = own(BW * k, (BH + STRIP) * k), whole = v => Math.ceil(v * k) / k;
  sheet = [c.canvas.width / k, c.canvas.height / k];
  c.scale(k, k);
  drawBoard(c);
  c.clearRect(0, BH, BW + 1, STRIP);
  // Give a picture its place: x and y are its top left corner, seen from the point it is drawn at. It
  // starts on a whole pixel, which keeps it as sharp as it is drawn.
  const top = whole(BH + 2);
  let left = 0;
  const place = (x, y, w, h, draw) => {
    const at = [left, top, w, h];
    c.save(); c.translate(left - x, top - y); draw?.(c); c.restore();
    left = whole(left + w + 2);
    return { x, y, at };
  };
  art = {
    board: { x: 0, y: 0, at: [0, 0, BW, BH] },
    dust: place(-32, -32, 64, 64, drawSpeck),
    readouts: [[615, 350, 180, 106], [958, 78, 154, 48], [200, 438, 130, 68], [160, 788, 146, 58]].map(area => place(...area)),
    cpu: fanArt(FANS[0], place), gpu: fanArt(FANS[2], place),
  };
  return c.canvas;
}

// Print the latest readings on the sheet.
function print() {
  gl.activeTexture(gl.TEXTURE0 + images.sheet.unit);
  for (const { x, y, at } of art.readouts) {
    const [left, top, w, h] = at.map(v => v * k), c = own(w, h);
    c.scale(k, k); c.translate(-x, -y); readouts(c);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, Math.round(left), Math.round(top), gl.RGBA, gl.UNSIGNED_BYTE, c.canvas);
  }
  printed = true;
}

// A speck of dust, out of focus.
function drawSpeck(c) {
  const g = c.createRadialGradient(0, 0, 0, 0, 0, 32);
  g.addColorStop(0, 'rgba(255,240,215,.55)'); g.addColorStop(0.8, 'rgba(255,240,215,.7)'); g.addColorStop(1, 'rgba(255,240,215,0)');
  c.fillStyle = g; c.fillRect(-32, -32, 64, 64);
}

// A fan's blades in the dark, the light that one blade can catch, and the hub.
function fanArt(f, place) {
  const r = f.r - 6;
  // swept blades: narrow at the hub, wide at the rim
  const r0 = r * 0.27, sweep = 0.55, root = TAU / f.blades * 0.45, tip = TAU / f.blades * 0.8;
  const P = (rad, a) => [Math.cos(a) * rad, Math.sin(a) * rad];
  const blade = (c, colors, edge) => {
    const metal = c.createLinearGradient(r0, 0, ...P(r, sweep));
    [0, 0.45, 0.76, 1].forEach((at, i) => metal.addColorStop(at, colors[i]));
    c.fillStyle = metal; c.beginPath(); c.moveTo(r0, 0);
    c.quadraticCurveTo(...P(r * 0.7, sweep * 0.25), ...P(r, sweep));
    c.arc(0, 0, r, sweep, sweep + tip);
    c.quadraticCurveTo(...P(r * 0.62, root + sweep * 0.55), ...P(r0, root));
    c.fill();
    c.strokeStyle = edge; c.lineWidth = 1.2;
    c.beginPath(); c.moveTo(r0, 0); c.quadraticCurveTo(...P(r * 0.7, sweep * 0.25), ...P(r, sweep)); c.stroke();
  };
  return {
    blades: place(-r - 1, -r - 1, r * 2 + 2, r * 2 + 2, c => {
      for (let i = 0; i < f.blades; i++) { blade(c, ['#14171c', '#353d46', 'hsl(212,10%,25%)', '#24292f'], 'rgba(255,255,255,.12)'); c.rotate(TAU / f.blades); }
    }),
    // added on top, so black leaves the blade as it is
    light: place(-1, -1, r + 2, r + 2, c => blade(c, ['#000', '#000', 'hsl(212,10%,23%)', '#000'], 'rgba(0,0,0,.12)')),
    hub: place(-r * 0.3, -r * 0.3, r * 0.6, r * 0.6, c => {
      c.fillStyle = metal(c, -r * .26, -r * .26, r * .52, r * .52, .46); c.beginPath(); c.arc(0, 0, r * 0.28, 0, TAU); c.fill();
      c.fillStyle = 'rgba(255,255,255,.08)'; c.beginPath(); c.arc(-r * 0.05, -r * 0.05, r * 0.18, 0, TAU); c.fill();
    }),
  };
}

// ---------- The graphics card's part ----------
// A frame is one list of pictures from the sheet and of simple shapes, all drawn in one go, and then
// the finish. Drawn one by one on a 2D canvas, they kept the graphics process, which every wallpaper
// and the control panel share, busy for most of each frame.
const PICTURE = 0, LIGHT = 1, GLOW = 2, BAR = 3, RING = 4, PULSE = 5, OUTLINE = 6;
let list = []; // 16 numbers each: a box, eight that depend on the kind, the color and its strength
// A picture at (px, py), turned around that point. As LIGHT, it is added to what is below it.
function picture({ x, y, at }, px, py, alpha = 1, kind = PICTURE, turn = 0, size = 1) {
  list.push(px + x * size, py + y * size, at[2] * size, at[3] * size, ...at, px, py, turn, kind, 0, 0, 0, alpha);
}
// Light around a point, full up to r0 and gone at r1.
function glow(x, y, r0, r1, color, alpha, falloff = 1) {
  list.push(x - r1, y - r1, r1 * 2, r1 * 2, x, y, r0, r1, falloff, 0, 0, GLOW, ...color, alpha);
}
function bar(x, y, w, h, color, alpha) {
  list.push(x - 1, y - 1, w + 2, h + 2, x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, 0, BAR, ...color, alpha);
}

const QUAD = `
layout(location = 0) in vec4 box; layout(location = 1) in vec4 a; layout(location = 2) in vec4 b; layout(location = 3) in vec4 tint;
uniform vec4 view; uniform vec2 size;
out vec2 at, uv; flat out vec4 A, B, color;
void main() {
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1);
  uv = (a.xy + corner * a.zw) / size;
  at = b.xy + mat2(cos(b.z), sin(b.z), -sin(b.z), cos(b.z)) * (box.xy + corner * box.zw - b.xy);
  gl_Position = vec4(at * view.xy + view.zw, 0, 1);
  A = a; B = b; color = vec4(tint.rgb / 255., tint.a);
}`;
const SHAPE = `
uniform sampler2D sheet; uniform float pixels;
in vec2 at, uv; flat in vec4 A, B, color; out vec4 o;
// How much of a pixel lies within an edge that is d away.
float within(float d) { return clamp(.5 - d * pixels, 0., 1.); }
float segment(vec2 p, vec2 q) { q -= p; return distance(at, p + q * clamp(dot(at - p, q) / max(dot(q, q), 1e-6), 0., 1.)); }
void main() {
  int kind = int(B.w);
  float light, over = 0.; // shapes are light, which adds up, unless they lie over what is below
  if (kind <= ${LIGHT}) {
    o = textureLod(sheet, uv, 0.) * color.a * vec4(1, 1, 1, kind == ${PICTURE});
    return;
  } else if (kind == ${GLOW}) {
    light = pow(clamp((A.w - distance(at, A.xy)) / (A.w - A.z), 0., 1.), B.x);
  } else if (kind == ${BAR}) {
    vec2 d = abs(at - A.xy) - A.zw;
    light = within(d.x) * within(d.y);
  } else if (kind == ${RING}) {
    light = within(abs(distance(at, A.xy) - A.z) - A.w); over = 1.;
  } else if (kind == ${PULSE}) { // from its tail A.xy around the bend A.zw to its head B.xy, brighter toward the head
    vec2 way = B.xy - A.xy;
    light = .9 * clamp(dot(at - A.xy, way) / max(dot(way, way), 1e-6), 0., 1.) * within(min(segment(A.xy, A.zw), segment(A.zw, B.xy)) - 1.25)
      + .35 * within(distance(at, B.xy) - 5.);
  } else { // an outline with round corners, and its glow
    vec2 q = abs(at - A.xy) - A.zw + 10.;
    float d = length(max(q, 0.)) + min(max(q.x, q.y), 0.) - 10.;
    light = 1. - (1. - .9 * within(abs(d) - 1.)) * (1. - .09 * pixels * exp(-d * d * pixels * pixels / 128.)); over = 1.;
  }
  o = vec4(color.rgb, over) * light * color.a;
}`;
const ALL = 'void main() { gl_Position = vec4(vec2(gl_VertexID & 1, gl_VertexID >> 1) * 4. - 1., 0, 1); }';
// One way of a blur: across, then down. Beyond the edge there is nothing.
const BLUR = `
uniform sampler2D from; uniform vec2 cell, way; uniform float sigma; out vec4 o;
void main() {
  float all = 0., far = ceil(3. * sigma); o = vec4(0);
  for (float i = -far; i <= far; i++) {
    float w = exp(-i * i / (2. * sigma * sigma));
    vec2 uv = (gl_FragCoord.xy + i * way) * cell;
    all += w; if (uv == clamp(uv, 0., 1.)) o += w * texture(from, uv);
  }
  o /= all;
}`;
// The cinematic finish over the scene. Glow and soft focus come from small blurred copies of it, so
// they cost little.
const FINISH = `
uniform sampler2D scene, soft, glow, dust, grade, grain; uniform vec2 page, shift; uniform float glint; out vec4 o;
void main() {
  vec2 uv = gl_FragCoord.xy / vec2(textureSize(scene, 0)), down = vec2(uv.x, 1. - uv.y), p = down * page;
  // soft focus grows from nothing at the centre to full at the corners
  vec4 s = texture(soft, uv) * .95 * clamp((distance(p, page / 2.) / length(page / 2.) - .35) / .65, 0., 1.);
  vec3 c = texture(scene, uv).rgb * (1. - s.a) + s.rgb;
  // a glow around only what is bright
  vec4 g = texture(glow, uv);
  c += .5 * clamp(1.54 * g.rgb - .9 * g.a, 0., g.a);
  // haze from the key light at the top left, falling off across the board
  c += vec3(1, .882, .706) * .16 * max(0., 1. - distance(p, page * vec2(.1, -.1)) / (.8 * page.x));
  // a slow glint of light sweeping across the metal
  vec2 way = page * vec2(.24, .35);
  c += vec3(1, .941, .863) * .07 * max(0., 1. - abs(2. * dot(p - vec2(glint * page.x, 0), way) / dot(way, way) - 1.));
  c = min(c + texture(dust, uv).rgb, 1.);
  // the grade, in soft light: warm from the top left, cool shadows to the bottom right, then the vignette
  float t = 2. * dot(p, page) / dot(page, page);
  vec4 tint = mix(mix(vec4(1, .667, .353, .9), vec4(.471, .588, .667, .2), min(t, 1.)), vec4(.118, .471, .667, .9), max(t - 1., 0.));
  vec3 lit = mix(((16. * c - 12.) * c + 4.) * c, sqrt(c), step(.25, c));
  c = mix(c, c + (2. * tint.rgb - 1.) * mix(c * (1. - c), lit - c, step(.5, tint.rgb)), .55 * tint.a);
  c *= 1. - texture(grade, down).a;
  // film grain, as an overlay
  vec3 n = texture(grain, (p + shift) / 192.).rgb;
  o = vec4(mix(c, mix(2. * c * n, 1. - 2. * (1. - c) * (1. - n), step(.5, c)), .045), 1);
}`;

// What the graphics card keeps, each on a texture unit of its own: pictures the page draws, and those
// that a pass draws for the next one.
const IMAGES = ['sheet', 'grain', 'grade', 'scene', 'small', 'across', 'soft', 'glow', 'dust'];
let images = {}, shapes, blur, look, building = []; // the programs, and those not ready yet
function setup() {
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, true);
  gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
  IMAGES.forEach((name, unit) => {
    const texture = gl.createTexture(), buffer = gl.createFramebuffer();
    images[name] = { unit, buffer, w: 0, h: 0 };
    gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, texture);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
    if (name !== 'grain') for (const way of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, way, gl.CLAMP_TO_EDGE);
    gl.bindFramebuffer(gl.FRAMEBUFFER, buffer);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
  });
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  for (let i = 0; i < 4; i++) { gl.enableVertexAttribArray(i); gl.vertexAttribPointer(i, 4, gl.FLOAT, false, 64, i * 16); gl.vertexAttribDivisor(i, 1); }
  building = [shapes, blur, look] = [[QUAD, SHAPE], [ALL, BLUR], [ALL, FINISH]].map(sources => {
    const p = gl.createProgram();
    sources.forEach((source, i) => {
      const s = gl.createShader(i ? gl.FRAGMENT_SHADER : gl.VERTEX_SHADER);
      gl.shaderSource(s, '#version 300 es\nprecision highp float;' + source); gl.compileShader(s); gl.attachShader(p, s);
    });
    gl.linkProgram(p);
    return p;
  });
}

// Whether the programs are ready. Using one before that would make every other page wait for it.
function ready() {
  const done = building.length && gl.getExtension('KHR_parallel_shader_compile');
  if (done && !building.every(p => gl.getProgramParameter(p, done.COMPLETION_STATUS_KHR))) return false;
  for (const p of building) use(p, Object.fromEntries(IMAGES.map(name => [name, images[name].unit])));
  building = [];
  return true;
}

// Fill an image from a canvas, or give it a size to be drawn into.
function fill(name, w, h, from = null) {
  Object.assign(images[name], { w, h });
  gl.activeTexture(gl.TEXTURE0 + images[name].unit);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, from);
}

// Draw into an image from now on, or onto the screen.
function into(name) {
  const { buffer, w, h } = images[name] || { buffer: null, w: canvas.width, h: canvas.height };
  gl.bindFramebuffer(gl.FRAMEBUFFER, buffer); gl.viewport(0, 0, w, h);
}

// Use a program with these values: lists of numbers, or the unit of an image.
function use(program, values) {
  gl.useProgram(program);
  for (const [name, v] of Object.entries(values)) {
    const at = gl.getUniformLocation(program, name);
    if (v.length) gl[`uniform${v.length}fv`](at, v); else gl.uniform1i(at, v);
  }
}

// Draw the list. view turns its units into the screen's: two scales, and where the top left corner is.
function drawList(view) {
  gl.enable(gl.BLEND);
  use(shapes, { view, size: sheet, pixels: [k] });
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(list), gl.STREAM_DRAW);
  gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, list.length / 16);
  list = [];
}

// Fill all of an image, or of the screen, with what a program makes of the others.
function pass(name, program, values) {
  into(name);
  gl.disable(gl.BLEND);
  use(program, values);
  gl.drawArrays(gl.TRIANGLES, 0, 3);
}

// ---------- Animation ----------
const pulses = [];
function spawnPulse(t, fast) {
  pulses.push({ t, d: 0, v: rr(260, 520) * (fast ? 1.8 : 1), trail: rr(40, 90) });
}

// The red, green and blue of the lighting, each up to 255.
function rgbColor(offset, light = 0.6) {
  const h = (S.rainbow ? time * 40 + offset : S.hue) / 30, a = Math.min(light, 1 - light);
  return [0, 8, 4].map(n => 255 * (light - a * Math.max(-1, Math.min((n + h) % 12 - 3, 9 - (n + h) % 12, 1))));
}

function drawFan({ x, y, r, a, blades, kind }) {
  picture(art[kind].blades, x, y, 1, PICTURE, a);
  // each blade shines as it turns through the light from the top left
  for (let i = 0; i < blades; i++) {
    const turn = a + i * TAU / blades;
    picture(art[kind].light, x, y, 0.5 + 0.5 * Math.cos(turn + 2.2), LIGHT, turn);
  }
  picture(art[kind].hub, x, y);
  if (S.rgb) list.push(x - r - 8, y - r - 8, r * 2 + 16, r * 2 + 16, x, y, r + 4, 1.5, 0, 0, 0, RING, ...rgbColor(x * 0.2), 0.85);
}

const motes = Array.from({ length: 34 }, () => ({
  x: Math.random(), y: Math.random(), r: 3 + Math.random() ** 2 * 16, vx: (Math.random() - 0.3) * 0.006, vy: -0.002 - Math.random() * 0.006,
  a: 0.03 + Math.random() * 0.08, tw: Math.random() * TAU,
}));
let cam = { x: 0, y: 0 };

// The vignette, darkest in the bottom right, away from the light.
function drawGrade(w, h) {
  const c = own(w, h), cx = w / 2, cy = h / 2, far = Math.hypot(cx, cy);
  const g = c.createRadialGradient(cx * 0.9, cy * 0.85, far * 0.3, cx, cy, far * 1.05);
  g.addColorStop(0, 'rgba(0,0,0,0)'); g.addColorStop(0.65, 'rgba(0,0,0,.28)'); g.addColorStop(1, 'rgba(0,0,0,.78)');
  c.fillStyle = g; c.fillRect(0, 0, w, h);
  return c.canvas;
}

function finish(dt) {
  // dust and out-of-focus specks drifting through the light
  for (const m of motes) {
    m.x = (m.x + m.vx * dt + 1) % 1; m.y = (m.y + m.vy * dt + 1) % 1;
    picture(art.dust, m.x * W, m.y * H, m.a * (0.6 + 0.4 * Math.sin(time * 0.7 + m.tw)) * (1.25 - m.y * 0.6), LIGHT, 0, m.r * Math.max(W, H) / 32000);
  }
  into('dust'); gl.clear(gl.COLOR_BUFFER_BIT);
  drawList([2 / W, -2 / H, -1, 1]);
  const cell = [1 / images.small.w, 1 / images.small.h];
  pass('small', blur, { from: images.scene.unit, cell, way: [0, 0], sigma: [0.1] }); // as it is, only small
  for (const [name, sigma] of [['soft', 1.4], ['glow', 3]]) {
    pass('across', blur, { from: images.small.unit, cell, way: [1, 0], sigma: [sigma] });
    pass(name, blur, { from: images.across.unit, cell, way: [0, 1], sigma: [sigma] });
  }
  pass('screen', look, { page: [W, H], glint: [time % 16 / 10 - 0.42], shift: [Math.floor(Math.random() * 192), Math.floor(Math.random() * 192)] });
}

let pointer = null, hover = null, last = performance.now(), time = 0;
const spawnAcc = Object.fromEntries(KINDS.map(k => [k, 0]));
function frame(now) {
  requestAnimationFrame(frame);
  if (window.innerWidth !== W || window.innerHeight !== H) resize();
  if (!W || !H || !gl || !ready()) return;
  const dt = Math.min(0.1, (now - last) / 1000); last = now; time += dt;

  // The camera drifts a few pixels, so the board is drawn a little larger than it needs to be.
  cam = S.cinema ? { x: Math.sin(time * 0.11) * W * 0.008, y: Math.cos(time * 0.083) * H * 0.008 } : { x: 0, y: 0 };
  const view = [2 * scale / W, -2 * scale / H, 2 * (ox + cam.x) / W - 1, 1 - 2 * (oy + cam.y) / H];
  picture(art.board, 0, 0);

  // CPU warmth: a slow glow under the heat spreader edges
  if (!live) { // idle demo: a slow, made-up load
    const sim = 0.5 + 0.5 * Math.sin(time * 0.4) * Math.sin(time * 0.13);
    Object.assign(target, { cpu: sim, gpu: sim * 0.7, mem: sim * 0.8, net: 0.2, power: sim * 0.85 });
  }
  for (const k of KINDS) level[k] += (target[k] - level[k]) * Math.min(1, dt * 3);
  const cp = part('cpu');
  glow(cp.x + cp.w / 2, cp.y + cp.h / 2, cp.w * 0.45, cp.w * 0.85, [255, 120, 40], 0.05 + level.cpu * 0.14);

  // data pulses
  for (const k of KINDS) {
    spawnAcc[k] += dt * (0.5 + 14 * level[k]);
    while (spawnAcc[k] > 1) { spawnAcc[k]--; spawnPulse(byKind[k][(rnd() * byKind[k].length) | 0]); }
  }
  for (let i = pulses.length - 1; i >= 0; i--) {
    const p = pulses[i];
    p.d += p.v * dt;
    if (p.d - p.trail > p.t.len) { pulses.splice(i, 1); continue; }
    // from its tail around the bend, if it is on one, to its head
    const [tail, bend, head = bend] = span(p.t, Math.max(0, p.d - p.trail), Math.min(p.d, p.t.len));
    const xs = [tail[0], bend[0], head[0]], ys = [tail[1], bend[1], head[1]], x = Math.min(...xs) - 6, y = Math.min(...ys) - 6;
    list.push(x, y, Math.max(...xs) + 6 - x, Math.max(...ys) + 6 - y, ...tail, ...bend, ...head, 0, PULSE, ...p.t.color, 1);
  }

  // RGB on the RAM and the graphics card
  if (S.rgb) {
    const ram = part('ram');
    for (let i = 0; i < 4; i++) {
      const x = ram.x + i * 48, y = ram.y, color = rgbColor(i * 30);
      bar(x + 2, y + 2, 26, 22, color, 0.85);
      bar(x - 6, y - 6, 42, 38, color, 0.25);
      // the light spills onto the board around the sticks
      glow(x + 15, y + 40, 4, 150, rgbColor(i * 30, 0.55), 0.22, 2);
    }
    const gp = part('gpu'), below = gp.y + gp.h;
    for (let i = 0; i < 20; i++) bar(gp.x + 30 + i * 62, below - 12, 56, 5, rgbColor(i * 12), 0.8);
    for (let i = 0; i < 7; i++) glow(gp.x + 110 + i * 190, below + 6, 4, 130, rgbColor(i * 50, 0.55), 0.2, 2);
  }

  // fans
  for (const f of FANS) { f.a += dt * f.speed * 9 * (0.3 + 1.4 * level[f.kind]); drawFan(f); }

  if (live) {
    if (!printed) print();
    for (const p of art.readouts) picture(p, 0, 0);
  }
  into(S.cinema ? 'scene' : 'screen');
  drawList(view);
  if (S.cinema) finish(dt);

  // highlight the part under the mouse
  updateHover();
  if (hover) {
    const { x, y, w, h } = hover, far = 30 / k;
    list.push(x - far, y - far, w + far * 2, h + far * 2, x + w / 2, y + h / 2, w / 2, h / 2, 0, 0, 0, OUTLINE, 78, 242, 255, 1);
    drawList(view);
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
  scale = Math.max(W / BW, H / BH) * 1.04; ox = (W - BW * scale) / 2; oy = (H - BH * scale) / 2; k = scale * DPR;
  const pictures = drawSheet();
  if (!gl) return still(pictures);
  const w = Math.min(480, Math.ceil(W / 4)), h = Math.max(1, Math.round(w * H / W));
  fill('sheet', pictures.width, pictures.height, pictures); printed = false;
  fill('grain', 192, 192, grain);
  fill('grade', w, h, drawGrade(w, h));
  for (const name of ['small', 'across', 'soft', 'glow']) fill(name, w, h);
  fill('scene', canvas.width, canvas.height);
  fill('dust', Math.ceil(canvas.width / 2), Math.ceil(canvas.height / 2));
}

// Without a graphics card that can draw it, the machine stands still.
function still(pictures) {
  const c = canvas.getContext('2d');
  c.setTransform(k, 0, 0, k, ox * DPR, oy * DPR);
  const put = ({ x, y, at }, px, py) => c.drawImage(pictures, ...at.map(v => v * k), px + x, py + y, at[2], at[3]);
  put(art.board, 0, 0);
  for (const f of FANS) { put(art[f.kind].blades, f.x, f.y); put(art[f.kind].hub, f.x, f.y); }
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

// When the graphics driver restarts, everything the graphics card kept is gone.
canvas.addEventListener('webglcontextlost', e => e.preventDefault());
canvas.addEventListener('webglcontextrestored', () => { setup(); W = 0; });
if (gl) setup();
resize();
requestAnimationFrame(frame);
})();
