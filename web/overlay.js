// Injected into every wallpaper page: frame-rate cap, brightness, clock and calendar.
// The app calls window.__gw.set({...}) when settings or calendar events change.
(() => {
  const GW = window.__gw = { o: Object.assign({ fps: 60, brightness: 1, clock: false, calendar: false, events: [] }, __GW_INIT__) };

  // Frame-rate cap: hold back requestAnimationFrame callbacks until the next allowed frame.
  const raf = window.requestAnimationFrame.bind(window), caf = window.cancelAnimationFrame.bind(window);
  const ids = new Map(); let next = 0, gate = -1e9;
  window.requestAnimationFrame = cb => {
    const id = ++next;
    const loop = t => {
      if (!ids.has(id)) return;
      const fps = GW.o.fps;
      if (!fps || t === gate || t - gate >= 1000 / fps - 2) { gate = t; ids.delete(id); cb(t); }
      else ids.set(id, raf(loop));
    };
    ids.set(id, raf(loop));
    return id;
  };
  window.cancelAnimationFrame = id => { caf(ids.get(id)); ids.delete(id); };

  const css = `
    :host { all: initial; }
    .dim { position: fixed; inset: 0; background: #000; pointer-events: none; z-index: 1; }
    .box { position: fixed; top: 48px; right: 56px; z-index: 2; display: flex; flex-direction: column; gap: 14px; width: 270px;
           font-family: "Segoe UI", system-ui, sans-serif; color: #fff; pointer-events: none; }
    .card { background: rgba(10, 20, 35, .35); backdrop-filter: blur(14px); border-radius: 16px; padding: 16px 20px;
            box-shadow: 0 8px 30px rgba(0,0,0,.2); text-shadow: 0 1px 3px rgba(0,0,0,.3); }
    .time { font-size: 64px; font-weight: 300; line-height: 1; text-align: right; }
    .date { font-size: 18px; opacity: .9; text-align: right; margin-top: 6px; }
    .month { font-size: 15px; font-weight: 600; margin-bottom: 8px; }
    .grid { display: grid; grid-template-columns: repeat(7, 30px); gap: 2px; font-size: 13px; text-align: center; }
    .grid b { opacity: .6; font-weight: 600; font-size: 11px; }
    .grid span { line-height: 28px; border-radius: 50%; position: relative; }
    .grid .today { background: #fff; color: #0b2540; text-shadow: none; font-weight: 700; }
    .grid .ev::after { content: ""; position: absolute; left: 13px; bottom: 2px; width: 4px; height: 4px; border-radius: 50%; background: #7cd3ff; }
    .list { margin-top: 12px; font-size: 13px; max-width: 230px; }
    .list div { margin-top: 6px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
    .list i { opacity: .7; font-style: normal; margin-right: 6px; }
    .muted { opacity: .65; }`;

  let root, dim, clock, cal;
  function mount() {
    if (root) return;
    const host = document.createElement('div');
    host.style.cssText = 'position:fixed;inset:0;pointer-events:none;z-index:2147483647';
    document.documentElement.append(host);
    root = host.attachShadow({ mode: 'open' });
    root.innerHTML = `<style>${css}</style><div class="dim"></div><div class="box"><div class="card c1"></div><div class="card c2"></div></div>`;
    dim = root.querySelector('.dim'); clock = root.querySelector('.c1'); cal = root.querySelector('.c2');
    render(); setInterval(render, 1000);
  }

  const day = d => d.toDateString();
  // A date without a time ("2026-12-11") means that day here, not midnight UTC.
  const at = s => new Date(/^\d{4}-\d{2}-\d{2}$/.test(s) ? s + 'T00:00' : s);
  function render() {
    if (!root) return;
    const o = GW.o, now = new Date();
    dim.style.opacity = 1 - Math.max(0.1, Math.min(1, o.brightness));
    clock.style.display = o.clock && o.primary ? '' : 'none';
    cal.style.display = o.calendar && o.primary ? '' : 'none';
    if (o.clock) clock.innerHTML = `<div class="time">${now.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' })}</div>
      <div class="date">${now.toLocaleDateString([], { weekday: 'long', month: 'long', day: 'numeric' })}</div>`;
    if (o.calendar && render.min !== now.getMinutes()) { render.min = now.getMinutes(); cal.innerHTML = calendar(now, o.events || []); }
  }

  function calendar(now, events) {
    const esc = s => String(s).replace(/[&<>"]/g, c => '&#' + c.charCodeAt(0) + ';');
    const evDays = new Set(events.map(e => day(at(e.start))));
    const first = new Date(now.getFullYear(), now.getMonth(), 1);
    const days = new Date(now.getFullYear(), now.getMonth() + 1, 0).getDate();
    let h = `<div class="month">${now.toLocaleDateString([], { month: 'long', year: 'numeric' })}</div><div class="grid">`;
    h += ['S', 'M', 'T', 'W', 'T', 'F', 'S'].map(d => `<b>${d}</b>`).join('');
    h += '<span></span>'.repeat(first.getDay());
    for (let d = 1; d <= days; d++) {
      const date = new Date(now.getFullYear(), now.getMonth(), d);
      const cls = [d === now.getDate() ? 'today' : '', evDays.has(day(date)) ? 'ev' : ''].join(' ');
      h += `<span class="${cls}">${d}</span>`;
    }
    h += '</div><div class="list">';
    const up = events.filter(e => {
      const end = at(e.end || e.start);
      if (e.allDay && !e.end) end.setDate(end.getDate() + 1); // lasts the whole day
      return end > now;
    }).slice(0, 5);
    h += up.length ? up.map(e => {
      const s = at(e.start);
      const when = day(s) === day(now) ? (e.allDay ? 'Today' : s.toLocaleTimeString([], { hour: 'numeric', minute: '2-digit' }))
                                        : s.toLocaleDateString([], { weekday: 'short', day: 'numeric' });
      return `<div><i>${esc(when)}</i>${esc(e.title)}</div>`;
    }).join('') : '<div class="muted">No upcoming events</div>';
    return h + '</div>';
  }

  GW.set = o => { Object.assign(GW.o, o); render.min = -1; render(); };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount); else mount();
})();
