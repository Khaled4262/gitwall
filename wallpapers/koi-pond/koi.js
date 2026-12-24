// Koi Pond: koi in clear jade water, with lily pads, petals, ripples and light, on one canvas.
// gitwall (or Lively) passes the settings in LivelyProperties.json to livelyPropertyListener.
'use strict';
(() => {
  const TAU = Math.PI * 2;
  const clamp = (v, lo, hi) => Math.min(hi, Math.max(lo, v));
  const rand = (a, b) => a + Math.random() * (b - a);
  const pick = list => list[(Math.random() * list.length) | 0];
  // The shortest turn from angle `from` to angle `to`, in [-π, π].
  const turn = (to, from) => {
    const d = (to - from) % TAU;
    return d > Math.PI ? d - TAU : d < -Math.PI ? d + TAU : d;
  };
  // A repeatable random sequence (mulberry32), so a redrawn picture comes out the same.
  const seeded = seed => () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let x = Math.imul(seed ^ (seed >>> 15), seed | 1);
    x ^= x + Math.imul(x ^ (x >>> 7), x | 61);
    return ((x ^ (x >>> 14)) >>> 0) / 4294967296;
  };

  // ---------- Settings ----------
  const S = { koiCount: 9, speed: 1, lilyPads: true, petals: true, rain: true, caustics: true, flee: true, message: 2 };
  const SET = {
    koiCount: v => { S.koiCount = clamp(Math.round(v) || 1, 1, 24); if (W) syncFish(); },
    speed: v => { S.speed = clamp(+v || 1, 0.3, 2.5); },
    message: v => { S.message = clamp(Math.round(v) || 0, 0, 2); },
  };
  for (const key of ['lilyPads', 'petals', 'rain', 'caustics', 'flee']) SET[key] = v => { S[key] = v === true || v === 'true'; };
  window.livelyPropertyListener = (name, value) => { if (Object.hasOwn(SET, name)) SET[name](value); };

  // ---------- Canvases ----------
  const canvas = document.getElementById('pond');
  const ctx = canvas.getContext('2d', { alpha: false });
  const shade = document.createElement('canvas'); // shadows at 1/6 size: scaling them up softens them
  const sctx = shade.getContext('2d');
  const soft = document.createElement('canvas'); // the softened shadows, at half size
  const fctx = soft.getContext('2d');
  const SHADE = 1 / 6;
  let W = 0, H = 0, DPR = 1, base = 0; // size in CSS pixels; base is the shorter side
  let bed = null, caustic = null, surface = null, scaleTile = null;
  let stale = true; // the pictures drawn ahead of time need drawing again

  // A picture of w by h pixels, drawn once by `draw`. The page draws it itself and then hands it to
  // the graphics card: every other wallpaper and the control panel would have to wait while the
  // graphics card drew it.
  function picture(w, h, draw) {
    const own = document.createElement('canvas'), cv = document.createElement('canvas');
    own.width = cv.width = Math.ceil(w); own.height = cv.height = Math.ceil(h);
    const c = own.getContext('2d', { willReadFrequently: true });
    draw(c);
    cv.getContext('2d').drawImage(own, 0, 0);
    own.width = 0; // gives its memory back at once
    return cv;
  }

  // ---------- Pond floor ----------
  function drawBed(b) {
    const r = seeded(7);
    const g = b.createLinearGradient(0, 0, W, H);
    g.addColorStop(0, '#a2c6ae'); g.addColorStop(0.5, '#739e8d'); g.addColorStop(1, '#315f62');
    b.fillStyle = g; b.fillRect(0, 0, W, H);
    // A mottled sand bed, with gravel gathered along the banks.
    for (let i = 0; i < 160; i++) {
      const x = W * r(), y = H * r(), size = base * (.04 + .23 * r());
      const sand = b.createRadialGradient(x, y, 0, x, y, size);
      sand.addColorStop(0, r() > .45 ? '#052d28a0' : '#d3ae7140');
      sand.addColorStop(1, '#17433400');
      b.fillStyle = sand; b.fillRect(x - size, y - size, size * 2, size * 2);
    }
    const tones = [[210, 200, 178], [188, 180, 164], [160, 168, 170], [225, 218, 200], [140, 150, 156], [176, 160, 140]];
    for (let i = Math.min(6500, W * H / 430); i > 0; i--) {
      const rad = r() ** 3 * 12 + 1.2, [cr, cg, cb] = tones[(r() * tones.length) | 0], k = 0.6 + r() * 0.45;
      const x = r() * W, bank = .18 + Math.sin(x / W * 8) * .12;
      const y = H * (r() < .4 ? r() : r() < .5 ? r() ** 2 * bank : 1 - r() ** 2 * (.38 - bank));
      b.setTransform(1, 0, 0, 1, x, y);
      const shadow = b.createRadialGradient(rad * .3, rad * .45, 0, rad * .3, rad * .45, rad * 1.32);
      shadow.addColorStop(0, '#001c21ac'); shadow.addColorStop(1, '#001c2100');
      b.fillStyle = shadow; b.fillRect(-rad * 1.1, -rad, rad * 3, rad * 3);
      const tilt = r() * TAU;
      b.rotate(tilt); b.scale(1, 0.55 + r() * 0.42);
      b.fillStyle = 'rgba(0,40,90,0.12)';
      b.beginPath(); b.arc(0, 0, rad, 0, TAU); b.fill();
      const pg = b.createRadialGradient(-rad * .4 * Math.cos(.8 - tilt), -rad * .4 * Math.sin(.8 - tilt), rad * 0.1, 0, 0, rad);
      pg.addColorStop(0, `rgb(${cr * k + 30},${cg * k + 30},${cb * k + 30})`);
      pg.addColorStop(1, `rgb(${cr * k * 0.7},${cg * k * 0.7},${cb * k * 0.7})`);
      b.fillStyle = pg;
      b.beginPath(); b.arc(-rad * 0.08, -rad * 0.08, rad * 0.92, 0, TAU); b.fill();
    }
    b.setTransform(1, 0, 0, 1, 0, 0);
    // fine sand grain from one small repeating tile
    const tile = document.createElement('canvas'); tile.width = tile.height = 96;
    const t = tile.getContext('2d');
    for (let i = 0; i < 2400; i++) {
      t.fillStyle = r() < 0.5 ? 'rgba(255,255,255,0.10)' : 'rgba(0,40,80,0.08)';
      t.fillRect(r() * 96, r() * 96, 1.2, 1.2);
    }
    b.fillStyle = b.createPattern(tile, 'repeat'); b.fillRect(0, 0, W, H);
    // clear jade water over the floor, deeper in places
    b.fillStyle = 'rgba(0,74,85,0.48)'; b.fillRect(0, 0, W, H);
    for (let i = 0; i < 18; i++) {
      const x = r() * W, y = r() * H, rad = 80 + r() * 180;
      const ag = b.createRadialGradient(x, y, 0, x, y, rad);
      ag.addColorStop(0, 'rgba(0,51,57,0.14)'); ag.addColorStop(1, 'rgba(0,51,57,0)');
      b.fillStyle = ag; b.fillRect(x - rad, y - rad, rad * 2, rad * 2);
    }
  }

  // Light focused by the waves: a repeating tile, drawn twice drifting different ways.
  const CAUSTIC_TILE = 256;
  // scale of the tile, drift in pixels per second, strength
  const CAUSTIC_LAYERS = [[2.2, 9, 5, 0.145], [1.7, -7, 8, 0.085]];
  function causticPattern() {
    const n = CAUSTIC_TILE, tile = document.createElement('canvas');
    tile.width = tile.height = n;
    const t = tile.getContext('2d'), img = t.createImageData(n, n), d = img.data;
    for (let y = 0, i = 0; y < n; y++) {
      const v = (y / n) * TAU;
      for (let x = 0; x < n; x++, i += 4) {
        const u = (x / n) * TAU;
        // Distance to the two nearest wave centres. Wrap them at the tile boundary.
        const px = u * 6 / TAU + .19 * Math.sin(v * 4 + Math.sin(u * 3)) + .06 * Math.cos(7 * u + 3 * v);
        const py = v * 6 / TAU + .23 * Math.sin(u * 3 - Math.cos(2 * v)) + .08 * Math.cos(6 * v - u);
        let first = Infinity, second = Infinity;
        for (let a = Math.floor(px) - 1; a <= Math.floor(px) + 1; a++) {
          for (let b = Math.floor(py) - 1; b <= Math.floor(py) + 1; b++) {
            const cellX = (a + 6) % 6, cellY = (b + 6) % 6;
            const dx = px - a - .5 - .34 * Math.sin(cellX * 17 + cellY * 31);
            const dy = py - b - .5 - .34 * Math.cos(cellX * 13 - cellY * 7);
            const d = dx * dx + dy * dy;
            if (d < first) { second = first; first = d; }
            else if (d < second) second = d;
          }
        }
        const l = 1 / (1 + 150 * (second - first) ** 2);
        d[i] = 235; d[i + 1] = 250; d[i + 2] = 255; d[i + 3] = l * 218;
      }
    }
    t.putImageData(img, 0, 0);
    return ctx.createPattern(tile, 'repeat');
  }

  // ---------- Koi ----------
  const VARIETIES = [
    { base: '#f3ede2', fin: 'rgba(250,245,238,0.55)', spots: [['#d9381e', 4, 6]] }, // kohaku
    { base: '#f2ece0', fin: 'rgba(250,245,238,0.55)', spots: [['#d33a1f', 3, 5], ['#15151a', 4, 2]] }, // sanke
    { base: '#18181c', fin: 'rgba(40,40,46,0.6)', spots: [['#d13b20', 3, 5], ['#efe8dc', 2, 4]] }, // showa
    { base: '#e9b23c', fin: 'rgba(250,215,120,0.5)', spots: [], sheen: true }, // ogon
    { base: '#f5f0e7', fin: 'rgba(250,245,238,0.55)', spots: [], tancho: true }, // tancho
    { base: '#ef7f22', fin: 'rgba(255,170,90,0.5)', spots: [['#f7e6c8', 2, 3]], sheen: true }, // orenji
    { base: '#dfe1e4', fin: 'rgba(240,242,245,0.5)', spots: [], sheen: true }, // platinum
    { base: '#b06d38', fin: 'rgba(200,140,90,0.5)', spots: [] }, // chagoi
    { base: '#f3ede2', fin: 'rgba(250,245,238,0.55)', spots: [['#e0461f', 3, 7]] }, // kohaku
  ];
  const NSEG = 16;
  // Half-width along the body, nose to tail: round head, full shoulders, slim tail stem.
  const PROFILE = Float64Array.from({ length: NSEG }, (_, k) => {
    const t = k / (NSEG - 1);
    return t < 0.3 ? 0.55 + 0.45 * Math.sin((t / 0.3) * (Math.PI / 2)) : Math.max(0.13, Math.cos(((t - 0.3) / 0.7) * (Math.PI / 2)) ** 1.15);
  });

  // Fine scales, as a small repeating tile.
  function drawScaleTile() {
    const c = document.createElement('canvas'); c.width = 12; c.height = 10;
    const g = c.getContext('2d');
    for (const [x, y] of [[0, 0], [6, 5], [12, 0], [0, 10], [12, 10]]) {
      g.beginPath(); g.arc(x, y, 5.5, 0.15 * Math.PI, 0.85 * Math.PI);
      g.strokeStyle = 'rgba(0,0,0,0.13)'; g.lineWidth = 0.9; g.stroke();
      g.beginPath(); g.arc(x, y - 1, 5, 0.3 * Math.PI, 0.7 * Math.PI);
      g.strokeStyle = 'rgba(255,255,255,0.10)'; g.lineWidth = 0.7; g.stroke();
    }
    return c;
  }

  // Each koi is drawn once, lying straight, into a small canvas of its own: body, tail and fins on
  // the top row, their silhouettes for the shadow below. Every frame bends it along its spine by
  // drawing the body in slices. Only plain image draws reach the graphics card then: drawing the
  // fish as paths with clipping every frame made WebView2's graphics process lose its context
  // every few minutes, after which it stops using the graphics card at all.
  const PAD = 2; // room around each picture for the soft edge
  // The most the body bends from one joint to the next, so a koi curls but never folds, and how
  // far, in joints, body slices overlap their neighbours, so that bend leaves no gaps.
  const BEND = 0.25, COS_BEND = Math.cos(BEND), SIN_BEND = Math.sin(BEND);
  const OVERLAP = 0.35;
  const TAIL_SPREAD = 0.55; // half the angle between the tail's two tips
  // pectoral and pelvic fins: joint, angle from the body, how much they beat, length and width as a
  // share of the koi's length, distance out from the spine as a share of the body's half-width
  const FINS = [[4, 1, 1, 0.2, 0.11, 0.75], [9, 0.7, 0.5, 0.08, 0.035, 0.7]];

  class Koi {
    constructor(v) {
      this.v = v;
      this.size = rand(0.13, 0.19); // length, as a share of the screen's shorter side
      this.depth = Math.random(); // 0 at the surface, 1 deeper
      this.cruise = rand(0.55, 0.9);
      this.seed = rand(0, 1000);
      this.phase = rand(0, TAU);
      this.a = rand(-Math.PI, Math.PI);
      this.steer = 0;
      this.dart = 0; // how far it still has to turn away after a fright
      this.boost = 0;
      this.x = rand(0.1, 0.9) * W;
      this.y = rand(0.1, 0.9) * H;
      this.len = this.size * base;
      // Spine joints, head first, then the swimming centre line and its forward direction.
      this.jx = new Float64Array(NSEG); this.jy = new Float64Array(NSEG);
      this.px = new Float64Array(NSEG); this.py = new Float64Array(NSEG);
      this.ux = new Float64Array(NSEG); this.uy = new Float64Array(NSEG);
      const sp = this.len / NSEG;
      for (let k = 0; k < NSEG; k++) {
        this.jx[k] = this.x - Math.cos(this.a) * sp * k;
        this.jy[k] = this.y - Math.sin(this.a) * sp * k;
      }
      // Patches of colour: clusters of round blobs at a joint, offset across the body.
      this.spots = [];
      for (const [color, count, size] of v.spots) {
        for (let c = 0; c < count; c++) {
          const t0 = rand(0.06, 0.78), o0 = rand(-0.7, 0.7), blobs = [];
          for (let j = 4 + ((Math.random() * (size > 3 ? 6 : 3)) | 0); j > 0; j--) {
            blobs.push([Math.round(clamp(t0 + rand(-0.08, 0.08), 0, 1) * (NSEG - 1)), o0 + rand(-0.5, 0.5), (size / 100) * rand(0.45, 1.15)]);
          }
          this.spots.push({ color, blobs });
        }
      }
      if (v.tancho) this.spots.push({ color: '#db2a1c', blobs: [[1, 0, 0.055]] });
      this.atlas = null;
      this.pose();
    }

    // The koi's picture, for its current length.
    dress() {
      const len = (this.len = this.size * base), w = len * 0.135, sp = len / NSEG, nose = w * PROFILE[0] * 1.25, tail = len * 0.3;
      // The pictures side by side, in CSS pixels: where each starts, its size, and its origin from
      // its left edge (the head joint for the body, the base for the tail and fins). Each is drawn
      // at the size it is shown, since scaling a picture down costs the graphics card far more.
      const pics = [];
      const place = (pw, ph, ox) => {
        const p = { x: pics.length ? pics[pics.length - 1].end : 0, w: pw + PAD * 2, h: ph + PAD * 2, ox: ox + PAD };
        p.end = p.x + p.w;
        pics.push(p);
        return p;
      };
      const body = place(nose + (NSEG - 1) * sp, w * 2.2, nose), tl = place(tail, tail * 1.1, 0);
      const fins = FINS.map(([, , , long, wide]) => place(len * long, len * wide * 2, 0));
      const row = Math.max(...pics.map(p => p.h));
      this.sheet = { body, tl, fins, row, nose, sp };
      this.atlas = picture(pics[pics.length - 1].end * DPR, row * 2 * DPR, c => this.paint(c));
    }

    paint(c) {
      const { len, v } = this, { body, tl, fins, row, nose, sp } = this.sheet, w = len * 0.135, hw = k => w * PROFILE[k], tail = len * 0.3;

      // body outline, nose at x = -nose, joints at x = k * sp
      const outline = new Path2D();
      outline.moveTo(-nose, 0);
      outline.quadraticCurveTo(-hw(0) * 0.9, -hw(0), 0, -hw(0));
      for (let k = 1; k < NSEG; k++) outline.quadraticCurveTo((k - 1) * sp, -hw(k - 1), (k - 0.5) * sp, -(hw(k - 1) + hw(k)) / 2);
      outline.lineTo((NSEG - 1) * sp, -hw(NSEG - 1));
      outline.lineTo((NSEG - 1) * sp, hw(NSEG - 1));
      for (let k = NSEG - 2; k >= 0; k--) outline.quadraticCurveTo((k + 1) * sp, hw(k + 1), (k + 0.5) * sp, (hw(k + 1) + hw(k)) / 2);
      outline.lineTo(0, hw(0));
      outline.quadraticCurveTo(-hw(0) * 0.9, hw(0), -nose, 0);
      outline.closePath();
      // forked tail from its base at the origin, pointing along +x
      const tip = (spread, s) => [Math.cos(spread) * tail * s, Math.sin(spread) * tail * s];
      const stem = hw(NSEG - 1) * 1.5, [t1x, t1y] = tip(TAIL_SPREAD, 1), notch = tail * 0.55;
      const tailPath = new Path2D();
      tailPath.moveTo(0, -stem);
      tailPath.quadraticCurveTo(tail * 0.4, -tail * 0.5, t1x, -t1y);
      tailPath.quadraticCurveTo(notch, -tail * 0.1, notch, 0);
      tailPath.quadraticCurveTo(notch, tail * 0.1, t1x, t1y);
      tailPath.quadraticCurveTo(tail * 0.4, tail * 0.5, 0, stem);
      tailPath.closePath();
      // fins from their base at the origin, pointing along +x
      const finPaths = FINS.map(([, , , long, wide]) => {
        const l = len * long, fw = len * wide, f = new Path2D();
        f.moveTo(0, 0);
        f.bezierCurveTo(l * 0.3, fw, l, fw * 0.6, l, 0);
        f.bezierCurveTo(l, -fw * 0.6, l * 0.3, -fw, 0, 0);
        return f;
      });
      const at = (p, y) => c.setTransform(DPR, 0, 0, DPR, (p.x + p.ox) * DPR, y * DPR);

      // silhouettes, for the shadow
      c.fillStyle = '#000';
      at(body, row * 1.5); c.fill(outline);
      at(tl, row * 1.5); c.fill(tailPath);
      fins.forEach((p, i) => { at(p, row * 1.5); c.fill(finPaths[i]); });

      // translucent tail with rays, and fins
      c.fillStyle = v.fin;
      at(tl, row / 2); c.fill(tailPath);
      c.strokeStyle = 'rgba(255,255,255,0.22)'; c.lineWidth = 0.7;
      c.beginPath();
      for (let i = -5; i <= 5; i++) { const [x, y] = tip((i / 5) * TAIL_SPREAD, 0.9); c.moveTo(0, 0); c.lineTo(x, y); }
      c.stroke();
      fins.forEach((p, i) => {
        at(p, row / 2); c.fill(finPaths[i]);
        c.save(); c.clip(finPaths[i]);
        c.strokeStyle = 'rgba(119,74,42,.33)'; c.lineWidth = .65;
        for (let ray = -6; ray <= 6; ray++) {
          c.beginPath(); c.moveTo(0, 0);
          c.quadraticCurveTo(p.w * .55, p.h * ray * .022, p.w, p.h * ray * .1); c.stroke();
        }
        c.restore();
      });

      // body: colour, patches, scales and shading inside the outline
      at(body, row / 2);
      c.fillStyle = v.base; c.fill(outline);
      c.save();
      c.clip(outline);
      for (const s of this.spots) {
        c.fillStyle = s.color;
        c.beginPath();
        for (const [k, o, r] of s.blobs) { const x = k * sp, y = -o * hw(k), rr = r * len; c.moveTo(x + rr, y); c.arc(x, y, rr, 0, TAU); }
        c.fill();
      }
      const scales = c.createPattern(scaleTile, 'repeat');
      scales.setTransform(new DOMMatrix([len / 190, 0, 0, len / 190, 0, 0]));
      c.fillStyle = scales; c.fillRect(2.5 * sp, -w, len, 2 * w);
      const flank = c.createLinearGradient(0, -w, 0, w);
      flank.addColorStop(0, '#052b3a99'); flank.addColorStop(.27, '#ffefcb20');
      flank.addColorStop(.39, '#fffbe743'); flank.addColorStop(.53, '#ffffff00');
      flank.addColorStop(.76, '#44271330'); flank.addColorStop(1, '#022a42bf');
      c.fillStyle = flank; c.fill(outline);
      const sparkle = seeded(Math.round(this.size * 10000));
      for (let i = 0; i < 120; i++) {
        const x = (3 + sparkle() * 10) * sp, y = (sparkle() - .68) * w;
        c.fillStyle = 'rgba(255,249,215,' + sparkle() * .46 + ')';
        c.beginPath(); c.ellipse(x, y, w * .055, w * .026, -.45, 0, TAU); c.fill();
      }
      c.lineCap = 'round';
      const spine = end => { c.beginPath(); c.moveTo(sp, 0); c.lineTo(end * sp, 0); };
      if (v.sheen) { spine(NSEG * 0.72); c.strokeStyle = 'rgba(255,255,235,0.3)'; c.lineWidth = w * 0.55; c.stroke(); }
      spine(NSEG * 0.8); c.strokeStyle = 'rgba(255,255,255,0.14)'; c.lineWidth = w * 0.8; c.stroke();
      c.strokeStyle = 'rgba(0,30,70,0.2)'; c.lineWidth = w * 0.9; c.stroke(outline);
      // gill covers
      const g = 3 * sp - hw(3) * 0.3;
      c.strokeStyle = 'rgba(0,0,0,0.16)'; c.lineWidth = Math.max(0.8, w * 0.06);
      c.beginPath(); c.arc(g, 0, hw(3) * 0.95, Math.PI + 0.9, Math.PI + 2); c.stroke();
      c.beginPath(); c.arc(g, 0, hw(3) * 0.95, Math.PI - 0.9, Math.PI - 2, true); c.stroke();
      // deeper koi look bluer
      c.fillStyle = `rgba(13,96,107,${(this.depth * 0.35).toFixed(3)})`; c.fill(outline);
      c.restore();
      // dorsal fin: a thin ridge along the back
      c.strokeStyle = v.fin; c.lineWidth = w * 0.2; c.lineCap = 'round';
      c.beginPath(); c.moveTo(5 * sp, 0); c.lineTo(NSEG * 0.62 * sp, 0); c.stroke();
      // barbels by the mouth, then eyes with a highlight
      const h = hw(0), er = Math.max(1.2, w * 0.14);
      c.strokeStyle = 'rgba(60,40,30,0.45)'; c.lineWidth = Math.max(0.6, w * 0.05);
      c.beginPath();
      for (const side of [1, -1]) {
        const mx = -h * 1.05, my = h * 0.3 * side;
        c.moveTo(mx, my);
        c.quadraticCurveTo(mx - h * 0.15, my + h * 0.35 * side, mx + h * 0.1, my + h * 0.55 * side);
      }
      c.stroke();
      for (const side of [1, -1]) {
        const x = sp - hw(1) * 0.55, y = hw(1) * 0.78 * side;
        c.fillStyle = '#c9b98a'; c.beginPath(); c.arc(x, y, er, 0, TAU); c.fill();
        c.fillStyle = '#0b0b0d'; c.beginPath(); c.arc(x, y, er * 0.65, 0, TAU); c.fill();
        c.fillStyle = 'rgba(255,255,255,0.8)'; c.beginPath(); c.arc(x - er * 0.25, y - er * 0.25, er * 0.22, 0, TAU); c.fill();
      }
    }

    swim(f, now) {
      const len = (this.len = this.size * base);
      this.steer = (this.steer + (Math.random() - 0.5) * 0.004 * f) * 0.97 ** f;
      let steer = this.steer;
      // keep inside the pond, softly
      const m = len * 1.1;
      const edge = Math.max(0, 1 - this.x / m, 1 - (W - this.x) / m, 1 - this.y / m, 1 - (H - this.y) / m);
      if (edge > 0) {
        const cx = W / 2 + Math.sin(this.seed + time * 0.05) * W * 0.2;
        steer += turn(Math.atan2(H / 2 - this.y, cx - this.x), this.a) * 0.04 * Math.min(1.5, edge * 1.5);
      }
      // swim away from the mouse
      if (S.flee && now < mouse.until) {
        const dx = this.x - mouse.x, dy = this.y - mouse.y, d = Math.hypot(dx, dy), r = len * 2.2;
        if (d < r) {
          steer += turn(Math.atan2(dy, dx), this.a) * 0.12 * (1 - d / r);
          this.boost = Math.max(this.boost, 1.6 * (1 - d / r));
        }
      }
      // keep apart from the others
      for (const o of fish) {
        if (o === this) continue;
        const dx = this.x - o.x, dy = this.y - o.y, d2 = dx * dx + dy * dy, r = (len + o.len) * 0.45;
        if (d2 < r * r && d2 > 0.01) steer += turn(Math.atan2(dy, dx), this.a) * 0.015 * (1 - Math.sqrt(d2) / r);
      }
      const dart = clamp(this.dart, -0.15 * f, 0.15 * f);
      this.dart -= dart;
      this.a = turn(this.a + clamp(steer, -0.05, 0.05) * f + dart, 0);
      this.boost *= 0.985 ** f;
      const speed = (this.cruise * (0.8 + 0.35 * Math.sin(time * 0.3 + this.seed)) + this.boost) * S.speed * (len / 120);
      this.x += Math.cos(this.a) * speed * f;
      this.y += Math.sin(this.a) * speed * f;
      // 20π is a whole number of turns for every multiple of the phase used below
      this.phase = (this.phase + (0.06 + speed * 0.05) * f) % (20 * Math.PI);
      // each joint follows the one ahead at a fixed distance, turned at most BEND from it
      const { jx, jy } = this, sp = len / NSEG;
      let ax = Math.cos(this.a), ay = Math.sin(this.a);
      jx[0] = this.x; jy[0] = this.y;
      for (let k = 1; k < NSEG; k++) {
        let dx = jx[k - 1] - jx[k], dy = jy[k - 1] - jy[k];
        const d = Math.hypot(dx, dy) || 1;
        dx /= d; dy /= d;
        if (ax * dx + ay * dy < COS_BEND) {
          const s = ax * dy - ay * dx < 0 ? -SIN_BEND : SIN_BEND;
          dx = ax * COS_BEND - ay * s; dy = ay * COS_BEND + ax * s;
        }
        jx[k] = jx[k - 1] - dx * sp; jy[k] = jy[k - 1] - dy * sp;
        ax = dx; ay = dy;
      }
      this.pose();
    }

    // The centre line with the swimming wave, and its forward direction at each joint.
    pose() {
      const { jx, jy, px, py, ux, uy } = this, w = this.len * 0.135, e = NSEG - 1;
      for (let k = 0; k < NSEG; k++) {
        const a = Math.max(0, k - 1), b = Math.min(e, k + 1);
        let dx = jx[a] - jx[b], dy = jy[a] - jy[b];
        const d = Math.hypot(dx, dy) || 1;
        dx /= d; dy /= d;
        const t = k / e, wave = Math.sin(this.phase - t * 5.5) * w * 0.55 * t * t;
        px[k] = jx[k] - dy * wave; py[k] = jy[k] + dx * wave;
      }
      for (let k = 0; k < NSEG; k++) {
        const a = Math.max(0, k - 1), b = Math.min(e, k + 1);
        const dx = px[a] - px[b], dy = py[a] - py[b], d = Math.hypot(dx, dy) || 1;
        ux[k] = dx / d; uy[k] = dy / d;
      }
    }

    // Draws the koi from its picture, or with `dark` its silhouette, scaled by `s` and moved
    // by (dx, dy): the shadow canvas is smaller and the shadow falls to one side.
    draw(c, dark, s = DPR, dx = 0, dy = 0) {
      const { px, py, ux, uy, atlas } = this, { body, tl, fins, row, nose, sp } = this.sheet, y0 = dark ? row : 0;
      // picture p from `from` to `to` (from its origin), shifted back by `shift`, turned to (cx, cy) at (x, y)
      const image = (p, from, to, shift, x, y, cx, cy) => {
        c.setTransform(cx * s, cy * s, -cy * s, cx * s, (x + dx) * s, (y + dy) * s);
        c.drawImage(atlas, (p.x + p.ox + from) * DPR, (y0 + (row - p.h) / 2) * DPR, (to - from) * DPR, p.h * DPR, from - shift, -p.h / 2, to - from, p.h);
      };
      // fins, beating slowly, each pointing back and out on its own side
      const flap = Math.sin(this.phase * 0.5) * 0.3, hw = this.len * 0.135;
      FINS.forEach(([k, spread, beat, , , out], i) => {
        for (const side of [1, -1]) {
          const ang = Math.atan2(-uy[k], -ux[k]) - side * (spread + flap * beat), o = hw * PROFILE[k] * out * side;
          image(fins[i], -PAD, fins[i].w - PAD, 0, px[k] - uy[k] * o, py[k] + ux[k] * o, Math.cos(ang), Math.sin(ang));
        }
      });
      // tail, swaying
      const e = NSEG - 1, sway = Math.sin(this.phase - 5.5) * 0.45, cs = Math.cos(sway), sn = Math.sin(sway);
      image(tl, -PAD, tl.w - PAD, 0, px[e], py[e], -ux[e] * cs + uy[e] * sn, -ux[e] * sn - uy[e] * cs);
      // body, tail end first, each slice turned to its own joint
      for (let k = NSEG - 1; k >= 0; k--) {
        const from = k === 0 ? -nose - PAD : (k - 0.5 - OVERLAP) * sp, to = k === NSEG - 1 ? k * sp + PAD : (k + 0.5 + OVERLAP) * sp;
        image(body, from, to, k * sp, px[k], py[k], -ux[k], -uy[k]);
      }
    }
  }

  // ---------- Lily pads ----------
  function makePad() {
    let x = rand(0, W), y = rand(0, H);
    // most gather near the edges, as in a real pond
    if (Math.random() < 0.75) {
      if (Math.random() < 0.5) x = Math.random() < 0.5 ? rand(-40, W * 0.22) : rand(W * 0.78, W + 40);
      else y = Math.random() < 0.5 ? rand(-40, H * 0.22) : rand(H * 0.78, H + 40);
    }
    return {
      x, y, size: rand(0.035, 0.075), rot: rand(0, TAU), vr: rand(-0.004, 0.004), vx: rand(-0.6, 0.6), vy: rand(-0.6, 0.6),
      bob: rand(0, TAU), flip: 0, flipTo: 0, notch: rand(0.18, 0.3), hue: rand(95, 125), flower: Math.random() < 0.3,
      seed: (Math.random() * 2 ** 32) >>> 0, r: 0, shape: null, sprite: null,
    };
  }

  // The pad's outline, and its top, drawn ahead of time.
  function drawPad(p) {
    const r = (p.r = p.size * base), rnd = seeded(p.seed), px = (r + 6) * 2 * DPR;
    const shape = (p.shape = new Path2D());
    shape.moveTo(0, 0); for (let n = 0; n <= 160; n++) {
      const a = p.notch / 2 + n * (TAU - p.notch) / 160;
      const edge = r * (1 + .032 * Math.sin(7 * a) + .017 * Math.cos(15 * a) + rnd() * .018);
      shape.lineTo(Math.cos(a) * edge, Math.sin(a) * edge);
    } shape.closePath();
    p.sprite = picture(px, px, c => drawPadTop(c, p, r, rnd));
  }

  function drawPadTop(c, p, r, rnd) {
    const shape = p.shape;
    c.setTransform(DPR, 0, 0, DPR, c.canvas.width / 2, c.canvas.height / 2);
    const g = c.createRadialGradient(-r * 0.2, -r * 0.2, r * 0.1, 0, 0, r);
    g.addColorStop(0, `hsl(${p.hue},45%,38%)`); g.addColorStop(1, `hsl(${p.hue},48%,24%)`);
    c.fillStyle = g; c.fill(shape);
    c.save(); c.clip(shape);
    c.strokeStyle = `hsla(${p.hue},40%,15%,0.35)`; c.lineWidth = 1;
    c.beginPath();
    for (let a = p.notch; a < TAU - p.notch / 2; a += 0.32) {
      c.moveTo(0, 0);
      c.quadraticCurveTo(Math.cos(a + 0.08) * r * 0.5, Math.sin(a + 0.08) * r * 0.5, Math.cos(a) * r, Math.sin(a) * r);
    }
    c.stroke();
    for (let i = 0; i < 6; i++) { // weathering
      const a = rnd() * TAU, d = (0.3 + rnd() * 0.65) * r, s = 1 + rnd() * (r * 0.08 - 1);
      c.fillStyle = `rgba(${120 + rnd() * 50 | 0},${110 + rnd() * 30 | 0},50,0.25)`;
      c.beginPath(); c.arc(Math.cos(a) * d, Math.sin(a) * d, s, 0, TAU); c.fill();
    }
    // Small droplets catch the sky on one side and focus light on the opposite rim.
    for (let i = 0; i < 10; i++) {
      const a = rnd() * TAU, d = rnd() * r * .84, x = Math.cos(a) * d, y = Math.sin(a) * d;
      const s = r * (.018 + .065 * rnd() ** 2);
      const drop = c.createLinearGradient(x, y - s, x, y + s);
      drop.addColorStop(0, '#08261fb0'); drop.addColorStop(.52, '#25463460'); drop.addColorStop(1, '#dbff9da8');
      c.fillStyle = drop; c.beginPath(); c.arc(x, y, s, 0, TAU); c.fill();
      c.fillStyle = '#fffde2ce'; c.beginPath(); c.arc(x - s * .3, y - s * .42, s * .22, 0, TAU); c.fill();
    }
    c.restore();
    c.strokeStyle = `hsla(${p.hue},45%,55%,0.55)`; c.lineWidth = 1.5; c.stroke(shape);
    if (p.flower) drawFlower(c, (rnd() - 0.5) * r * 0.4, (rnd() - 0.5) * r * 0.4, r * (0.55 + rnd() * 0.17), rnd);
  }

  function drawFlower(c, x, y, R, rnd) {
    const pink = rnd() < 0.6;
    for (let layer = 0; layer < 3; layer++) {
      const n = 8 - layer, rr = R * (1 - layer * 0.25), off = layer * 0.35 + rnd() * 0.3;
      for (let i = 0; i < n; i++) {
        const a = off + (i / n) * TAU, cs = Math.cos(a), sn = Math.sin(a);
        c.setTransform(DPR * cs, DPR * sn, -DPR * sn, DPR * cs, c.canvas.width / 2 + x * DPR, c.canvas.height / 2 + y * DPR);
        const g = c.createLinearGradient(0, 0, rr, 0);
        g.addColorStop(0, pink ? '#fff6f8' : '#fffdf4');
        g.addColorStop(1, pink ? (layer ? '#f7b9cd' : '#f08fb0') : (layer ? '#fbf8ee' : '#e9e2d0'));
        c.fillStyle = g;
        c.beginPath(); c.moveTo(0, 0);
        c.quadraticCurveTo(rr * 0.5, rr * 0.28, rr, 0);
        c.quadraticCurveTo(rr * 0.5, -rr * 0.28, 0, 0);
        c.fill();
        c.strokeStyle = 'rgba(160,60,90,0.18)'; c.lineWidth = 0.6; c.stroke();
      }
    }
    c.setTransform(DPR, 0, 0, DPR, c.canvas.width / 2 + x * DPR, c.canvas.height / 2 + y * DPR);
    c.fillStyle = '#f2c230';
    c.beginPath(); c.arc(0, 0, R * 0.16, 0, TAU); c.fill();
    c.fillStyle = '#d99a1c';
    c.beginPath();
    for (let i = 0; i < 10; i++) {
      const a = (i / 10) * TAU, sx = Math.cos(a) * R * 0.11, sy = Math.sin(a) * R * 0.11;
      c.moveTo(sx + R * 0.025, sy); c.arc(sx, sy, R * 0.025, 0, TAU);
    }
    c.fill();
  }

  // The pad's reddish underside, shown while it is flipped over. Drawn mirrored, in pad space.
  function drawUnderside(c, p) {
    const r = p.r, g = c.createRadialGradient(0, 0, r * 0.1, 0, 0, r);
    g.addColorStop(0, 'hsl(335,38%,42%)'); g.addColorStop(1, 'hsl(320,35%,28%)');
    c.fillStyle = g; c.fill(p.shape);
    c.strokeStyle = 'hsla(340,45%,70%,0.45)'; c.lineWidth = 1.6;
    c.beginPath();
    for (let a = p.notch; a < TAU - p.notch / 2; a += 0.32) { c.moveTo(0, 0); c.lineTo(Math.cos(a) * r * 0.95, Math.sin(a) * r * 0.95); }
    c.stroke();
  }

  // ---------- The pond ----------
  let fish = [], pads = [], petals = [];
  const ripples = [];
  const MAX_RIPPLES = 24;
  let time = 0, rainIn = 0;
  const mouse = { x: 0, y: 0, until: -1 };

  function syncFish() {
    while (fish.length < S.koiCount) {
      const k = new Koi(VARIETIES[fish.length % VARIETIES.length]);
      if (!stale) k.dress();
      fish.push(k);
    }
    fish.length = S.koiCount;
    fish.sort((a, b) => b.depth - a.depth); // deeper ones are drawn first
  }

  function ripple(x, y, strength) {
    if (ripples.length >= MAX_RIPPLES) ripples.shift();
    ripples.push({ x, y, age: 0, life: 2.8 + strength, s: strength });
  }

  // The window's size, for the first time or after a change. False while it has no size.
  let resized = true;
  function resize() {
    const w = innerWidth, h = innerHeight, dpr = Math.min(devicePixelRatio || 1, 2, 8192 / Math.max(w, h, 1));
    if (!w || !h) return false;
    resized = false;
    if (w === W && h === H && dpr === DPR) return true;
    const sx = W ? w / W : 0, sy = H ? h / H : 0;
    W = w; H = h; DPR = dpr; base = Math.min(w, h);
    canvas.width = Math.round(w * dpr); canvas.height = Math.round(h * dpr);
    if (sx) {
      // keep the pond as it is, stretched to the new size
      for (const k of fish) {
        k.x *= sx; k.y *= sy;
        for (let i = 0; i < NSEG; i++) { k.jx[i] *= sx; k.jy[i] *= sy; }
      }
      for (const o of [...pads, ...petals, ...ripples]) { o.x *= sx; o.y *= sy; }
    } else {
      pads = Array.from({ length: Math.max(4, Math.round((W * H) / 230000)) }, makePad);
      petals = Array.from({ length: Math.round((W * H) / 120000) }, () => ({
        x: rand(0, W), y: rand(0, H), a: rand(0, TAU), va: rand(-0.3, 0.3), s: rand(4, 8), vx: rand(4, 12), vy: rand(-3, 3),
        color: `hsla(${rand(335, 355) | 0},80%,88%,0.9)`,
      }));
      syncFish();
    }
    stale = true;
    return true;
  }
  addEventListener('resize', () => { resized = true; });

  // Pictures drawn ahead of time. The browser may drop canvas memory while the wallpaper is
  // hidden or the graphics driver resets, so they are drawn again then.
  function drawSprites() {
    bed = picture(W, H, drawBed);
    shade.width = Math.ceil(W * SHADE); shade.height = Math.ceil(H * SHADE);
    soft.width = Math.ceil(canvas.width / 2); soft.height = Math.ceil(canvas.height / 2);
    fctx.globalCompositeOperation = 'copy'; fctx.imageSmoothingQuality = 'high';
    caustic = causticPattern();
    for (const p of pads) drawPad(p);
    scaleTile = drawScaleTile();
    for (const k of fish) k.dress();
    // the water's jade tint, with a slightly darker rim: one pass over the whole pond
    surface = ctx.createRadialGradient(W / 2, H / 2, base * 0.5, W / 2, H / 2, Math.hypot(W, H) * 0.6);
    surface.addColorStop(0, 'rgba(128,217,205,0.035)'); surface.addColorStop(1, 'rgba(1,30,35,0.58)');
    stale = false;
  }
  canvas.addEventListener('contextrestored', () => { stale = true; });
  document.addEventListener('visibilitychange', () => { if (!document.hidden) stale = true; });

  function step(dt, now) {
    const f = dt * 60;
    time += dt;
    for (const k of fish) k.swim(f, now);
    if (S.rain && (rainIn -= dt) <= 0) { ripple(rand(0, W), rand(0, H), rand(0.2, 0.8)); rainIn = rand(0.8, 3); }
    let n = 0;
    for (const r of ripples) if ((r.age += dt) < r.life) ripples[n++] = r;
    ripples.length = n;
    for (const p of pads) {
      p.x += p.vx * dt; p.y += p.vy * dt; p.rot = (p.rot + p.vr * dt) % TAU;
      const m = p.r + 20;
      if (p.x < -m) p.x = W + m; else if (p.x > W + m) p.x = -m;
      if (p.y < -m) p.y = H + m; else if (p.y > H + m) p.y = -m;
      p.flip += clamp(p.flipTo - p.flip, -dt * 1.8, dt * 1.8);
    }
    if (notePad) place(notePad);
    for (const p of petals) {
      p.x += p.vx * dt; p.y += (p.vy + Math.sin(time * 0.5 + p.a) * 3) * dt; p.a = (p.a + p.va * dt) % TAU;
      if (p.x > W + 20) { p.x = -20; p.y = rand(0, H); }
      if (p.y < -20) p.y = H + 20; else if (p.y > H + 20) p.y = -20;
    }
  }

  function draw() {
    const c = ctx;
    c.setTransform(DPR, 0, 0, DPR, 0, 0);
    c.globalAlpha = 1; c.globalCompositeOperation = 'source-over';
    c.imageSmoothingEnabled = true; c.imageSmoothingQuality = 'low';
    c.drawImage(bed, 0, 0, W, H);

    // soft shadows on the floor
    sctx.setTransform(1, 0, 0, 1, 0, 0);
    sctx.clearRect(0, 0, shade.width, shade.height);
    sctx.fillStyle = '#000';
    for (const k of fish) {
      const off = 24 - k.depth * 6;
      sctx.globalAlpha = 0.6 - k.depth * 0.2;
      k.draw(sctx, true, SHADE, off * 0.6, off);
    }
    if (S.lilyPads) {
      sctx.globalAlpha = 0.75;
      for (const p of pads) {
        const cs = Math.cos(p.rot) * SHADE, sn = Math.sin(p.rot) * SHADE;
        sctx.setTransform(cs, sn, -sn, cs, (p.x + 30) * SHADE, (p.y + 46) * SHADE);
        sctx.fill(p.shape);
      }
    }
    sctx.globalAlpha = 1;
    // Smoothed well only up to half size: that costs a quarter as much and looks the same. Nothing
    // is scaled down, which would cost far more.
    fctx.drawImage(shade, 0, 0, soft.width, soft.height);
    c.globalAlpha = 0.45; c.drawImage(soft, 0, 0, W, H); c.globalAlpha = 1;

    for (const k of fish) k.draw(c, false);
    c.setTransform(DPR, 0, 0, DPR, 0, 0);

    // light through the surface
    if (S.caustics) {
      c.globalCompositeOperation = 'lighter';
      c.fillStyle = caustic;
      for (const [scale, vx, vy, alpha] of CAUSTIC_LAYERS) {
        const period = CAUSTIC_TILE * scale, ox = (time * vx) % period, oy = (time * vy) % period;
        c.setTransform(DPR * scale, 0, 0, DPR * scale, DPR * (ox - period), DPR * (oy - period));
        c.globalAlpha = alpha;
        c.fillRect(0, 0, W / scale + CAUSTIC_TILE * 2, H / scale + CAUSTIC_TILE * 2);
      }
      c.globalCompositeOperation = 'source-over'; c.globalAlpha = 1;
      c.setTransform(DPR, 0, 0, DPR, 0, 0);
    }

    // ripples: a bright ring with a faint dark one just below it
    c.lineWidth = 1.6;
    for (const r of ripples) {
      const p = r.age / r.life, rad = 6 + p * 110 * (0.6 + r.s * 0.6), a = (1 - p) ** 2 * 0.8 * (0.5 + r.s * 0.5);
      for (let j = 0; j < 3; j++) {
        const rr = rad - j * 12;
        if (rr <= 1) break;
        c.globalAlpha = a * (1 - j * 0.3);
        c.strokeStyle = 'rgb(230,255,250)'; c.beginPath(); c.arc(r.x, r.y, rr, 0, TAU); c.stroke();
        c.globalAlpha *= 0.4;
        c.strokeStyle = 'rgb(0,50,110)'; c.beginPath(); c.arc(r.x, r.y + 2, rr, 0, TAU); c.stroke();
      }
    }
    c.globalAlpha = 1;

    if (S.petals) {
      for (const p of petals) {
        const cs = Math.cos(p.a) * DPR, sn = Math.sin(p.a) * DPR;
        c.setTransform(cs, sn, -sn, cs, p.x * DPR, p.y * DPR);
        c.fillStyle = p.color;
        c.beginPath(); c.ellipse(0, 0, p.s, p.s * 0.6, 0, 0, TAU); c.fill();
      }
    }

    // lily pads float on top; a flipping pad narrows, then shows its underside
    if (S.lilyPads) {
      for (const p of pads) {
        const bob = 1 + Math.sin(time * 0.8 + p.bob) * 0.012, face = Math.cos(p.flip * Math.PI);
        const sx = bob * Math.max(0.04, Math.abs(face)) * Math.sign(face || 1), cs = Math.cos(p.rot) * DPR, sn = Math.sin(p.rot) * DPR;
        c.setTransform(cs * sx, sn * sx, -sn * bob, cs * bob, p.x * DPR, p.y * DPR);
        if (face >= 0) { const s = p.sprite.width / DPR; c.drawImage(p.sprite, -s / 2, -s / 2, s, s); }
        else drawUnderside(c, p);
      }
    }

    c.setTransform(DPR, 0, 0, DPR, 0, 0);
    c.fillStyle = surface; c.fillRect(0, 0, W, H);
  }

  // ---------- Frames ----------
  let last = 0;
  function frame(now) {
    requestAnimationFrame(frame);
    const dt = Math.min(0.05, (now - last) / 1000);
    last = now;
    if (resized && !resize()) return;
    if (stale) drawSprites();
    step(dt, now);
    draw();
  }

  // ---------- Mouse ----------
  addEventListener('pointermove', e => { mouse.x = e.clientX; mouse.y = e.clientY; mouse.until = e.timeStamp + 1500; });

  // Click the water: a ripple, and nearby koi dart away. Double-click a lily pad: it flips over
  // and shows a message, then flips back. Clicking it again flips it back at once.
  const tap = { pad: null, at: 0 };
  addEventListener('pointerdown', e => {
    const x = e.clientX, y = e.clientY;
    let pad = null;
    if (S.lilyPads) for (let i = pads.length - 1; i >= 0 && !pad; i--) if (Math.hypot(pads[i].x - x, pads[i].y - y) < pads[i].r) pad = pads[i];
    if (pad && pad === notePad) { close(); return; }
    if (pad && pad === tap.pad && e.timeStamp - tap.at < 450) { tap.pad = null; flip(pad); return; }
    tap.pad = pad; tap.at = e.timeStamp;
    ripple(x, y, 1.2);
    const reach = base * 0.24;
    for (const k of fish) {
      const dx = k.x - x, dy = k.y - y, d = Math.hypot(dx, dy);
      if (d < reach) { k.dart = turn(Math.atan2(dy, dx), k.a) * 0.7; k.boost = 2.2 * (1 - d / reach) + 0.4; }
    }
  });

  // ---------- Messages ----------
  const note = document.getElementById('note');
  let noteTimer = 0, notePad = null, noteW = 0, noteH = 0;
  function flip(pad) {
    const quotes = Array.isArray(window.KOI_QUOTES) ? window.KOI_QUOTES : [];
    const facts = Array.isArray(window.KOI_FACTS) ? window.KOI_FACTS : [];
    const wantQuote = S.message === 0 || (S.message === 2 && Math.random() < 0.5);
    const list = (wantQuote && quotes.length) || !facts.length ? quotes : facts;
    if (!list.length) return;
    const item = pick(list), text = typeof item === 'string' ? item : item?.text;
    if (typeof text !== 'string') return;
    if (notePad) notePad.flipTo = 0;
    notePad = pad; pad.flipTo = 1;
    note.textContent = text;
    if (typeof item?.by === 'string') {
      const by = document.createElement('small');
      by.textContent = '— ' + item.by;
      note.append(by);
    }
    noteW = note.offsetWidth; noteH = note.offsetHeight;
    place(pad);
    note.classList.add('show');
    // The pad stays over for about as long as the message takes to read, then flips back.
    clearTimeout(noteTimer);
    noteTimer = setTimeout(close, Math.min(10000, Math.max(4000, 2500 + text.length * 60)));
  }

  // The message sits beside its pad, on its right or, where that has no room, on its left, and
  // follows the pad as it drifts.
  function place(pad) {
    const right = pad.x + pad.r + 12;
    note.style.left = clamp(right + noteW + 16 > W ? pad.x - pad.r - 12 - noteW : right, 16, W - noteW - 16) + 'px';
    note.style.top = clamp(pad.y - 40, 16, H - noteH - 16) + 'px';
  }

  // The message fades and its pad turns back over.
  function close() {
    clearTimeout(noteTimer);
    note.classList.remove('show');
    if (notePad) notePad.flipTo = 0;
    notePad = null;
  }

  resize();
  requestAnimationFrame(frame);
})();
