// Shows the video or picture in ?src=, which gitwall points at a file in the wallpapers folder.
const src = new URLSearchParams(location.search).get('src') || '';
const isVideo = /\.(mp4|webm|mkv|mov|m4v)$/i.test(src);
const el = document.createElement(isVideo ? 'video' : 'img');
if (isVideo) Object.assign(el, { autoplay: true, muted: true, loop: true, playsInline: true });
el.src = src;
document.body.append(el);
