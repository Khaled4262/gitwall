// Injected into every wallpaper page: the frame-rate cap and brightness. The app calls
// window.__gw.set({fps, brightness}) when they change. A page the user allowed to change the PC's
// volume (`--volume`) calls window.__gw.setVolume(0 to 1), and hears the volume from
// window.gitwallVolume(level) once it has loaded.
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

  // Brightness: a black layer over the page that lets no clicks stop on it. It is a layer of its own
  // for the graphics card too, so that dimming draws nothing again.
  let dim;
  const render = () => { if (dim) dim.style.opacity = 1 - Math.max(0.1, Math.min(1, GW.o.brightness)); };
  function mount() {
    if (dim) return;
    dim = document.createElement('div');
    dim.style.cssText = 'position:fixed;inset:0;background:#000;pointer-events:none;z-index:2147483647;will-change:opacity';
    document.documentElement.append(dim);
    render();
  }

  GW.setVolume = level => window.ipc && window.ipc.postMessage(JSON.stringify({ volume: level }));
  GW.set = o => { Object.assign(GW.o, o); render(); };
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', mount); else mount();
})();
