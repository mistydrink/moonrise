import init, { Backdrop, Feed, Intro, draw_series } from '../pkg/moonrise_intro_web.js';

const doc = document.documentElement;
const draft = doc.dataset.draft;
const demo = doc.dataset.mode === 'demo';
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const dpr = () => Math.min(devicePixelRatio || 1, 2);
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const MONO = 'MoonMono, ui-monospace, monospace';
let heroCovers = false;

function sky() {
  const c = $('#sky');
  if (!c) return;
  let b;
  try {
    b = new Backdrop(c);
  } catch {
    c.hidden = true;
    return;
  }
  if (draft === 'b') b.set_reeds(0);
  const fit = () => b.resize(innerWidth, innerHeight, innerWidth > 1600 ? 0.5 : 0.65);
  fit();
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
  const loop = (now) => {
    shown += (prog() - shown) * 0.12;
    if (!document.hidden && !heroCovers) b.draw((now - t0) / 1000, shown);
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
  const queue = () => queued || (queued = requestAnimationFrame(paint));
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
  if (!list.length) return;
  const set = (k) => {
    list.forEach((s) => s.classList.toggle('on', s.dataset.step === k));
    $$('.pane').forEach((p) => p.classList.toggle('on', p.dataset.step === k));
  };
  set(list[0].dataset.step);
  const io = new IntersectionObserver((es) => es.forEach((e) => e.isIntersecting && set(e.target.dataset.step)), { rootMargin: '-45% 0px -45% 0px' });
  list.forEach((s) => io.observe(s));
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
    btn.disabled = true;
    say('');
    try {
      const r = await fetch('/api/invites', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email: input.value.trim(), company: $('input[name=company]', f)?.value || '' }) });
      if (r.status === 202) {
        f.replaceWith(Object.assign(document.createElement('p'), { className: 'lede', textContent: `Check ${input.value.trim()} for a link to confirm your place.` }));
        window.va?.('event', { name: 'invite' });
        say('');
        return;
      }
      if (r.status === 429) say('Too many tries from here. Give it a minute and send again.', true);
      else if (r.status === 422) say('That email is missing something.', true);
      else if (r.status === 503) say("Moonrise couldn't send the email. Send it again.", true);
      else say("Moonrise didn't take that. Send it again.", true);
    } catch {
      say("Couldn't reach Moonrise. Check your connection and send again.", true);
    }
    btn.disabled = false;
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
  });
