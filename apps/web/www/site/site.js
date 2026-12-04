import init, { Backdrop, Feed, Intro, draw_series } from '../pkg/moonrise_intro_web.js';
import { intro, fallback, wipe } from './intro.js';

const doc = document.documentElement;
const draft = doc.dataset.draft;
const demo = doc.dataset.mode === 'demo';
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const dpr = () => Math.min(devicePixelRatio || 1, 2);
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const MONO = 'MoonMono, ui-monospace, monospace';
let heroCovers = false;
let pulse = () => {};

function sky() {
  const c = $('#sky');
  if (!c) {
    fallback();
    return;
  }
  let b;
  try {
    b = new Backdrop(c);
  } catch {
    c.hidden = true;
    fallback();
    return;
  }
  if (draft === 'b') b.set_reeds(0);
  let fx = null;
  let hold = doc.classList.contains('intro') && !reduce;
  const fit = () => {
    if (!fx && !hold) b.resize(innerWidth, innerHeight, innerWidth > 1600 ? 0.5 : 0.65);
  };
  fit();
  if (hold) {
    intro(b, reduce, () => {
      fx = null;
      fit();
    })
      .then((f) => {
        fx = f;
        hold = false;
      })
      .catch(() => {
        hold = false;
        fx = null;
        doc.classList.remove('intro');
        b.end_intro();
        fit();
      });
  }
  if (draft === 'a' && !reduce) {
    document.addEventListener('click', (e) => {
      if (e.defaultPrevented || e.button !== 0 || e.metaKey || e.ctrlKey || e.shiftKey || e.altKey || fx || hold) return;
      const a = e.target.closest('a[href]');
      if (!a || a.target) return;
      const u = new URL(a.href, location.href);
      if (u.origin !== location.origin || !/\/(signin|risk|privacy|terms)\.html$/.test(u.pathname)) return;
      e.preventDefault();
      fx = wipe(b, u.href, () => {});
    });
    addEventListener('pageshow', (e) => {
      if (!e.persisted) return;
      b.end_intro();
      fx = null;
      fit();
    });
  }
  new ResizeObserver(fit).observe(doc);
  const prog = () => Math.min(1, scrollY / (innerHeight * 2.4));
  if (reduce) {
    const still = () => b.draw(0, prog());
    still();
    addEventListener('scroll', () => requestAnimationFrame(still), { passive: true });
    addEventListener('resize', () => requestAnimationFrame(still));
    return;
  }
  let shown = prog();
  const t0 = performance.now();
  const tone = (cls) => {
    const e = document.createElement('span');
    e.className = cls;
    e.hidden = true;
    document.body.append(e);
    const m = getComputedStyle(e).color.match(/[\d.]+/g) || [255, 255, 255];
    e.remove();
    return m.slice(0, 3).map((v) => +v / 255);
  };
  const tints = { up: tone('c up'), down: tone('c down') };
  let tint = tints.up;
  let hit = -1e9;
  pulse = (dir) => {
    tint = dir > 0 ? tints.up : tints.down;
    hit = performance.now();
  };
  const ptr = [0, 0];
  const aim = [0, 0];
  if (matchMedia('(pointer: fine)').matches) {
    addEventListener('pointermove', (e) => {
      aim[0] = (e.clientX / innerWidth) * 2 - 1;
      aim[1] = (e.clientY / innerHeight) * 2 - 1;
    }, { passive: true });
  }
  const loop = (now) => {
    shown += (prog() - shown) * 0.12;
    ptr[0] += (aim[0] - ptr[0]) * 0.06;
    ptr[1] += (aim[1] - ptr[1]) * 0.06;
    b.set_pointer(ptr[0], ptr[1]);
    b.set_tint(tint[0], tint[1], tint[2], 0.35 * Math.max(0, 1 - (now - hit) / 1200));
    if (fx) fx.frame(now);
    if (!hold && !document.hidden && !heroCovers) b.draw((now - t0) / 1000, shown);
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

function asciiHero() {
  const c = $('#intro');
  if (!c) return;
  const box = c.parentElement;
  let intro;
  try {
    intro = new Intro(c, MONO, false, reduce);
  } catch {
    box.style.background = 'radial-gradient(80% 70% at 50% 40%, #16204a, #000)';
    return;
  }
  intro.set_progress(1, true);
  const fit = () => intro.resize(box.clientWidth, box.clientHeight, dpr());
  fit();
  new ResizeObserver(fit).observe(box);
  let visible = true;
  new IntersectionObserver(
    ([e]) => {
      visible = e.isIntersecting;
      heroCovers = e.intersectionRatio > 0.98;
    },
    { threshold: [0, 0.98, 1] },
  ).observe(box);
  let last = 0;
  const loop = (now) => {
    const settled = intro.phase() >= 2;
    if (visible && !document.hidden && (!settled || now - last >= 32)) {
      last = now;
      intro.frame(now);
    }
    requestAnimationFrame(loop);
  };
  requestAnimationFrame(loop);
}

const fmt = {
  pct: (v) => `${(v * 100).toFixed(1)}%`,
  pf: (v) => v.toFixed(2),
  int: (v) => String(Math.round(v)),
  r: (v) => `${v.toFixed(1)}R`,
  usd: (v) => `${v < 0 ? '-' : '+'}$${Math.abs(Math.round(v)).toLocaleString('en-US')}`,
};

function countUp(node, to, f) {
  if (reduce) {
    node.textContent = f(to);
    return;
  }
  const t0 = performance.now();
  const step = (now) => {
    const k = Math.min(1, (now - t0) / 1400);
    node.textContent = f(to * (1 - Math.pow(1 - k, 4)));
    if (k < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

async function json(url) {
  try {
    const r = await fetch(url, { cache: 'no-store' });
    return r.ok ? await r.json() : null;
  } catch {
    return null;
  }
}

async function figures() {
  const nodes = $$('[data-fig]');
  if (!nodes.length) return;
  let d = demo ? null : await json('/api/public/figures');
  if (!d) {
    const o = await json('./data/overview.json');
    if (o) d = { backtest: o.backtest, maxDdR: o.maxDdR, equity: o.equity, forwardClosed: o.forward.closed, forwardTarget: o.forward.target };
  }
  if (!d) return;
  const vals = {
    win: [d.backtest.winRate, fmt.pct],
    pf: [d.backtest.pf, fmt.pf],
    n: [d.backtest.n, fmt.int],
    dd: [d.maxDdR, fmt.r],
    net: [d.backtest.net, fmt.usd],
    paper: [d.forwardClosed, fmt.int],
    target: [d.forwardTarget, fmt.int],
  };
  const io = new IntersectionObserver((es) => {
    es.forEach((e) => {
      if (!e.isIntersecting) return;
      io.unobserve(e.target);
      const [v, f] = vals[e.target.dataset.fig] || [];
      if (v !== undefined) countUp(e.target, v, f);
    });
  }, { threshold: 0.4 });
  nodes.forEach((n) => {
    const [v, f] = vals[n.dataset.fig] || [];
    if (v === undefined) return;
    n.textContent = f(v);
    io.observe(n);
  });
  $$('[data-gate]').forEach((g) => g.style.setProperty('--p', String(d.forwardTarget ? d.forwardClosed / d.forwardTarget : 0)));
  $$('canvas[data-equity]').forEach((c) => {
    const paint = () => {
      const w = c.clientWidth;
      const h = c.clientHeight;
      if (w && h) draw_series(c, d.equity, w, h, dpr(), -1, '#eef2ff', 'rgba(77,116,255,0.12)', 'rgba(200,214,255,0.08)', '#5a6386', `11px ${MONO}`);
    };
    new ResizeObserver(paint).observe(c);
  });
}

function market() {
  const rows = $$('.q[data-sym]');
  if (!rows.length) return;
  const feed = new Feed();
  const index = {};
  let queued = 0;
  const paint = () => {
    queued = 0;
    for (let i = 0; i < feed.quote_count(); i++) index[feed.quote_sym(i)] = i;
    rows.forEach((row) => {
      const i = index[row.dataset.sym];
      if (i === undefined) return;
      $('.p', row).textContent = feed.quote_price(i);
      const ch = $('.c', row);
      ch.textContent = feed.quote_change(i);
      const d = feed.quote_dir(i);
      ch.className = `c ${d > 0 ? 'up' : d < 0 ? 'down' : ''}`;
      const cv = $('canvas', row);
      const w = cv.clientWidth;
      if (w) feed.draw_spark(cv, i, w, 30, dpr(), '#8d97bd');
    });
    read();
  };
  let lastMnq = 0;
  let lastPulse = -1e9;
  const tick = () => {
    const i = index.MNQ;
    if (i === undefined) return;
    const px = parseFloat(feed.quote_price(i).replace(/,/g, ''));
    const now = performance.now();
    if (lastMnq && px !== lastMnq && now - lastPulse >= 2000) {
      lastPulse = now;
      pulse(px > lastMnq ? 1 : -1);
    }
    lastMnq = px;
  };
  const queue = () => queued || (queued = requestAnimationFrame(() => {
    paint();
    tick();
  }));
  const card = $('.call');
  let called = false;
  const read = () => {
    if (!card || called) return;
    let best = -1;
    let conf = 0;
    for (let i = 0; i < feed.quote_count(); i++) {
      const c = feed.signal_conf(i);
      if (feed.signal_dir(i) !== 0 && c > conf) {
        conf = c;
        best = i;
      }
    }
    if (best < 0) return;
    called = true;
    const long = feed.signal_dir(best) > 0;
    const px = parseFloat(feed.quote_price(best).replace(/,/g, ''));
    const tick = (v) => (Math.round(v * 4) / 4).toLocaleString('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    $('[data-k=sym]', card).textContent = feed.quote_sym(best);
    $('[data-k=side]', card).textContent = long ? '▲ long' : '▼ short';
    $('[data-k=side]', card).className = long ? 'up' : 'down';
    $('[data-k=entry]', card).textContent = tick(px);
    $('[data-k=stop]', card).textContent = tick(px * (long ? 0.9975 : 1.0025));
    $('[data-k=target]', card).textContent = tick(px * (long ? 1.005 : 0.995));
    $('[data-k=conf]', card).textContent = `${conf}%`;
    card.style.setProperty('--c', String(conf / 100));
  };
  let back = 800;
  const open = () => {
    const ws = new WebSocket(location.origin.replace(/^http/, 'ws') + '/api/stream');
    ws.onmessage = (e) => {
      back = 800;
      if (typeof e.data === 'string' && feed.apply(e.data)) queue();
    };
    ws.onclose = () => setTimeout(open, (back = Math.min(back * 2, 15000)));
  };
  const simulate = (text) => {
    const sim = text
      .split(String.fromCharCode(10))
      .map((l) => l.trim().split(' '))
      .filter((f) => f[0] === 't')
      .map((f) => ({ sym: f[1], price: +f[2], open: +f[3] }));
    feed.apply(sim.map((q) => `t ${q.sym} ${q.price} ${q.open}`).join(String.fromCharCode(10)));
    setInterval(() => {
      let out = '';
      for (let n = 1 + Math.floor(Math.random() * 3); n > 0; n--) {
        const q = sim[Math.floor(Math.random() * sim.length)];
        const move = Math.round(q.price * (Math.random() - 0.5) * 0.003) || 1;
        if (q.price + move > 1) q.price += move;
        out += `t ${q.sym} ${q.price} ${q.open}${String.fromCharCode(10)}`;
      }
      if (feed.apply(out)) queue();
    }, 400);
  };
  (async () => {
    const live = demo ? null : await fetch('/api/snapshot', { cache: 'no-store' }).catch(() => null);
    const type = live?.headers.get('content-type') || '';
    if (live?.ok && type.startsWith('text/plain')) {
      feed.apply(await live.text());
      feed.seed_history(Date.now() % 100000);
      queue();
      open();
      return;
    }
    const sample = await fetch('./demo.txt', { cache: 'no-store' }).catch(() => null);
    if (!sample?.ok) return;
    simulate(await sample.text());
    feed.seed_history(Date.now() % 100000);
    queue();
  })();
  new ResizeObserver(queue).observe($('.quotes'));
}

function steps() {
  const list = $$('.step');
  const panes = $$('.pane');
  if (!list.length) return;
  const keys = list.map((x) => x.dataset.step);
  let raf = 0;
  const scrub = () => {
    raf = 0;
    const mid = innerHeight / 2;
    const centers = list.map((x) => {
      const r = x.getBoundingClientRect();
      return r.top + r.height / 2;
    });
    let pos = 0;
    if (mid <= centers[0]) pos = 0;
    else if (mid >= centers.at(-1)) pos = centers.length - 1;
    else {
      for (let i = 0; i < centers.length - 1; i++) {
        if (mid >= centers[i] && mid < centers[i + 1]) pos = i + (mid - centers[i]) / (centers[i + 1] - centers[i]);
      }
    }
    panes.forEach((p) => {
      const i = keys.indexOf(p.dataset.step);
      const v = Math.max(0, 1 - Math.abs(pos - i) * 2.2);
      p.style.opacity = v.toFixed(3);
      p.style.transform = reduce ? 'none' : `scale(${(0.97 + 0.03 * v).toFixed(4)})`;
      p.style.visibility = v > 0 ? 'visible' : 'hidden';
    });
    list.forEach((x, i) => x.classList.toggle('on', Math.round(pos) === i));
  };
  const queue = () => raf || (raf = requestAnimationFrame(scrub));
  addEventListener('scroll', queue, { passive: true });
  addEventListener('resize', queue);
  scrub();
}

function form() {
  const f = $('.form');
  if (!f) return;
  const input = $('input', f);
  const btn = $('button', f);
  const note = $('.note');
  const ok = (v) => /^[^\s@<>"]+@[^\s@<>"]+\.[^\s@<>"]+$/.test(v.trim());
  const say = (text, err) => {
    note.textContent = text;
    note.classList.toggle('err', !!err);
  };
  input.addEventListener('blur', () => {
    if (!input.value) return;
    const good = ok(input.value);
    input.setAttribute('aria-invalid', String(!good));
    say(good ? '' : 'That email is missing something.', !good);
  });
  input.addEventListener('input', () => {
    if (input.getAttribute('aria-invalid') === 'true' && ok(input.value)) {
      input.setAttribute('aria-invalid', 'false');
      say('');
    }
  });
  f.addEventListener('submit', async (e) => {
    e.preventDefault();
    if (btn.disabled) return;
    if (!ok(input.value)) {
      input.setAttribute('aria-invalid', 'true');
      say('That email is missing something.', true);
      input.focus();
      return;
    }
    const to = $('a[href^="mailto:"]')?.getAttribute('href')?.slice(7) || '';
    if (!to.includes('@')) {
      say("Couldn't find the Moonrise inbox. Reload and try again.", true);
      return;
    }
    const email = input.value.trim();
    const q = new URLSearchParams({ subject: 'Moonrise invite request', body: `Please add ${email} to the Moonrise list.` }).toString().replace(/\+/g, '%20');
    window.va?.('event', { name: 'invite' });
    location.href = `mailto:${to}?${q}`;
    say('Your email app should open with the request ready. Send it to hold your place.');
  });
}

function hero() {
  const h = $('.hero');
  if (!h) return;
  const go = () => requestAnimationFrame(() => requestAnimationFrame(() => h.classList.add('on')));
  document.fonts.ready.then(go, go);
}

hero();
form();
steps();
init()
  .then(() => {
    sky();
    asciiHero();
    figures();
    market();
  })
  .catch(() => {
    const s = $('#sky');
    if (s) s.hidden = true;
    fallback();
  });
