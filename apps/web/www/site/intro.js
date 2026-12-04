const CH = ' .,:;-~=+*oxO#%@';
const KEY = 'mr.intro';
const doc = document.documentElement;
const $ = (s, r = document) => r.querySelector(s);
const ease = (x) => (x < 0.5 ? 4 * x * x * x : 1 - Math.pow(-2 * x + 2, 3) / 2);
const out = (x) => 1 - Math.pow(1 - x, 3);
const seg = (t, a, b) => Math.min(1, Math.max(0, (t - a) / (b - a)));

function seen() {
  try {
    return sessionStorage.getItem(KEY) === '1';
  } catch {
    return false;
  }
}

function mark() {
  try {
    sessionStorage.setItem(KEY, '1');
  } catch {}
}

let atlasCanvas = null;
function atlas() {
  if (atlasCanvas) return atlasCanvas;
  const s = 64;
  const c = document.createElement('canvas');
  c.width = s * CH.length;
  c.height = s;
  const x = c.getContext('2d');
  x.fillStyle = '#000';
  x.fillRect(0, 0, c.width, s);
  x.fillStyle = '#fff';
  x.font = `600 ${Math.round(s * 0.82)}px MoonMono, ui-monospace, monospace`;
  x.textAlign = 'center';
  x.textBaseline = 'middle';
  [...CH].forEach((ch, i) => x.fillText(ch, i * s + s / 2, s * 0.54));
  atlasCanvas = c;
  return c;
}

function box(x, el, s, fill, stroke) {
  const r = el.getBoundingClientRect();
  const rad = (parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0) * s;
  x.beginPath();
  x.roundRect(r.left * s, r.top * s, r.width * s, r.height * s, rad);
  if (fill) {
    x.fillStyle = fill;
    x.fill();
  }
  if (stroke) {
    x.strokeStyle = stroke;
    x.lineWidth = s;
    x.stroke();
  }
}

function words(x, el, s) {
  const cs = getComputedStyle(el);
  x.font = `${cs.fontStyle} ${cs.fontWeight} ${parseFloat(cs.fontSize) * s}px ${cs.fontFamily}`;
  x.fillStyle = cs.color;
  x.letterSpacing = `${(parseFloat(cs.letterSpacing) || 0) * s}px`;
  x.textBaseline = 'alphabetic';
  const m = x.measureText('Hg');
  const lift = (m.actualBoundingBoxAscent - m.actualBoundingBoxDescent) / 2;
  const walk = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  const rg = document.createRange();
  for (let n = walk.nextNode(); n; n = walk.nextNode()) {
    const txt = n.textContent;
    let i = 0;
    for (const w of txt.split(/(\s+)/)) {
      if (w.trim()) {
        rg.setStart(n, i);
        rg.setEnd(n, i + w.length);
        const b = rg.getBoundingClientRect();
        if (b.width) x.fillText(w, b.left * s, (b.top + b.height / 2) * s + lift);
      }
      i += w.length;
    }
  }
}

function layer(W, H, s) {
  const c = document.createElement('canvas');
  c.width = W;
  c.height = H;
  const x = c.getContext('2d');
  const shown = (el) => el && el.offsetWidth > 0 && el.offsetHeight > 0;
  for (const q of ['.cap .word', '.cap .caps']) {
    const el = $(q);
    if (shown(el)) box(x, el, s, 'rgba(16, 21, 49, 0.85)', 'rgba(200, 214, 255, 0.22)');
  }
  const word = $('.cap .word');
  if (shown(word)) words(x, word, s);
  document.querySelectorAll('.cap .caps a').forEach((a) => {
    if (!shown(a)) return;
    if (a.classList.contains('go')) box(x, a, s, getComputedStyle(a).backgroundColor);
    words(x, a, s);
  });
  const menu = $('.cap .menu');
  if (shown(menu)) {
    x.fillStyle = getComputedStyle(doc).getPropertyValue('--moon').trim() || '#eef2ff';
    menu.querySelectorAll('span').forEach((sp) => {
      const b = sp.getBoundingClientRect();
      x.fillRect(b.left * s, b.top * s, b.width * s, Math.max(2, b.height * s));
    });
  }
  document.querySelectorAll('.hero h1 .line > span').forEach((el) => words(x, el, s));
  const lede = $('.hero .lede');
  if (shown(lede)) words(x, lede, s);
  return c;
}

function handoff() {
  doc.classList.add('handoff');
  doc.classList.remove('intro');
  setTimeout(() => doc.classList.remove('handoff'), 320);
}

export function fallback() {
  if (!doc.classList.contains('intro')) return;
  window.mrIntro = true;
  const rows = 17;
  const cols = 38;
  let art = '';
  for (let r = 0; r < rows; r++) {
    for (let c = 0; c < cols; c++) {
      const x = (c - cols / 2) / (cols / 2);
      const y = ((r - rows / 2) / (rows / 2)) * 1.05;
      const d = x * x + y * y;
      if (d > 1) {
        art += ' ';
        continue;
      }
      const z = Math.sqrt(1 - d);
      const l = Math.max(0, -0.6 * x - 0.55 * y + 0.58 * z);
      art += CH[Math.min(CH.length - 1, Math.round(l * (CH.length - 1)))];
    }
    art += '\n';
  }
  const pre = document.createElement('pre');
  pre.className = 'amoon';
  pre.setAttribute('aria-hidden', 'true');
  pre.textContent = art;
  document.body.append(pre);
  setTimeout(() => {
    pre.classList.add('out');
    handoff();
    setTimeout(() => pre.remove(), 450);
  }, 900);
}

export async function intro(b, reduce, onDone) {
  window.mrIntro = true;
  const start = performance.now();
  const fast = seen();
  mark();
  const scale = Math.min(devicePixelRatio || 1, 1.5);
  const cur = document.createElement('span');
  cur.className = 'icursor';
  cur.textContent = '_';
  cur.setAttribute('aria-hidden', 'true');
  if (!fast) document.body.append(cur);
  await Promise.race([
    Promise.all([document.fonts.load('600 52px MoonMono'), document.fonts.load('500 64px MoonSans'), document.fonts.load('400 18px MoonSans')]),
    new Promise((r) => setTimeout(r, 900)),
  ]).catch(() => {});
  let W = 0;
  let H = 0;
  let origin = [0, 0];
  const build = () => {
    b.resize(innerWidth, innerHeight, scale);
    W = b.width();
    H = b.height();
    const s = W / innerWidth;
    b.set_text(layer(W, H, s));
    const hb = $('.hero h1').getBoundingClientRect();
    origin = [(hb.left + hb.width * 0.35) * s, H - (hb.top + hb.height / 2) * s];
  };
  b.set_glyphs(atlas(), CH.length);
  build();
  let rt = 0;
  const onResize = () => {
    clearTimeout(rt);
    rt = setTimeout(build, 120);
  };
  addEventListener('resize', onResize);
  const caps = $('.cap .caps');
  const mo = new MutationObserver(() => setTimeout(build, 340));
  if (caps) mo.observe(caps, { attributes: true, attributeFilter: ['class'] });
  let skipped = false;
  let handed = false;
  let live = true;
  const skip = () => {
    skipped = true;
  };
  const onPointer = (e) => {
    if (!e.target.closest('.cap')) skip();
  };
  const onKey = (e) => {
    if (e.key !== 'Tab') skip();
  };
  addEventListener('pointerdown', onPointer);
  addEventListener('keydown', onKey);
  const finish = () => {
    live = false;
    if (!handed) handoff();
    b.end_intro();
    b.set_reeds(1);
    cur.remove();
    mo.disconnect();
    removeEventListener('resize', onResize);
    removeEventListener('pointerdown', onPointer);
    removeEventListener('keydown', onKey);
    onDone();
  };
  return {
    get live() {
      return live;
    },
    frame(now) {
      if (!live) return;
      const el = (now - start) / 1000;
      const t = skipped ? 3.1 : fast ? 2.1 + el * 2.5 : el;
      if (t >= 3.1) {
        finish();
        return;
      }
      const rev = out(seg(t, 0.35, 1.1));
      const rise = ease(seg(t, 0.5, 2.0));
      const trev = out(seg(t, 1.15, 2.0));
      const zoom = 0.82 + 0.18 * ease(seg(t, 0.3, 2.9));
      const mix = ease(seg(t, 2.1, 2.95));
      const cell = (12 - 7 * ease(seg(t, 1.95, 3.0))) * (W / innerWidth);
      const textA = 1 - seg(t, 2.95, 3.1);
      cur.classList.toggle('off', t > 0.5);
      b.set_reeds(mix);
      b.intro(new Float32Array([zoom, origin[0], origin[1], rise, 1 - mix, trev, textA, cell, mix, rev, cell * (1 - mix)]));
      if (!handed && t >= 2.95) {
        handed = true;
        handoff();
      }
    },
  };
}

export function wipe(b, href, onGo) {
  const s = b.width() / innerWidth;
  b.set_glyphs(atlas(), CH.length);
  const start = performance.now();
  let live = true;
  try {
    sessionStorage.setItem('mr.wipe', '1');
  } catch {}
  return {
    get live() {
      return live;
    },
    frame(now) {
      if (!live) return;
      const k = Math.min(1, (now - start) / 350);
      const e = ease(k);
      b.intro(new Float32Array([1, 0, 0, 1, 0, 1, 0, (5 + 5 * e) * s, 1 - e, 1, 0]));
      if (k >= 1) {
        live = false;
        onGo();
        location.href = href;
      }
    },
  };
}
