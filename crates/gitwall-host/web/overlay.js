// Injected into every wallpaper page: the frame-rate cap and brightness. The app calls
// window.__gw.set({fps, brightness}) when they change.
(() => {
  const GW = window.__gw = { o: Object.assign({ fps: 60, brightness: 1 }, __GW_INIT__) };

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

  // Brightness: a black layer over the page that lets no clicks stop on it.
  let dim;
  const render = () => { if (dim) dim.style.opacity = 1 - Math.max(0.1, Math.min(1, GW.o.brightness)); };
  function mount() {
    if (dim) return;
    dim = document.createElement('div');
    dim.style.cssText = 'position:fixed;inset:0;background:#000;pointer-events:none;z-index:2147483647';
    document.documentElement.append(dim);
    render();
  }

  GW.set = o => { Object.assign(GW.o, o); render(); };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount); else mount();
})();
