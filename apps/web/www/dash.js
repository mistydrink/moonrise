import { check_callout, make_callout } from './pkg/moonrise_intro_web.js';

const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

const svg = (d) => {
  const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg');
  s.setAttribute('viewBox', '0 0 24 24');
  s.setAttribute('width', '22');
  s.setAttribute('height', '22');
  s.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path');
  p.setAttribute('d', d);
  p.setAttribute('fill', 'none');
  p.setAttribute('stroke', 'currentColor');
  p.setAttribute('stroke-width', '1.6');
  p.setAttribute('stroke-linecap', 'round');
  p.setAttribute('stroke-linejoin', 'round');
  s.append(p);
  return s;
};

const ROUTES = [
  ['markets', 'M3 17l5-6 4 4 8-10M16 5h4v4'],
  ['callouts', 'M4 5h16v11H9l-5 4z'],
  ['signals', 'M12 3l2.4 6.6L21 12l-6.6 2.4L12 21l-2.4-6.6L3 12l6.6-2.4z'],
];

const dirClass = (d) => (d > 0 ? 'up' : d < 0 ? 'down' : '');
const arrow = (d) => (d > 0 ? '▲' : d < 0 ? '▼' : '–');

function ago(ts) {
  const s = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

const pulse = (node) =>
  node.animate([{ opacity: 0.55 }, { opacity: 1 }], { duration: 240, easing: 'ease-out' });

const css = (name) => getComputedStyle(document.documentElement).getPropertyValue(name).trim();

export function mount(root, state) {
  const feed = state.feed;
  root.textContent = '';
  root.tabIndex = -1;
  feed.seed_history(Date.now() % 100000);

  let selected = 0;
  let route = 'markets';
  let hover = -1;
  let chartQueued = false;
  const rows = [];
  const dpr = () => devicePixelRatio || 1;

  const bar = el('header', 'bar');
  bar.append(el('span', 'mark', 'MOONRISE'));
  const nav = el('nav', 'nav');
  const links = {};
  for (const [name, d] of ROUTES) {
    const a = el('a', 'tab');
    a.href = `#${name}`;
    a.append(svg(d), el('span', 'tab-l', name));
    nav.append(a);
    links[name] = a;
  }
  if (state.session?.name) bar.append(el('span', 'who', state.session.name));

  const markets = el('section', 'view v-markets');
  const focus = el('div', 'focus');
  const fSym = el('div', 'f-sym');
  const fPx = el('div', 'f-px');
  const fChg = el('div', 'f-chg');
  focus.append(fSym, fPx, fChg);
  const stage = el('div', 'stage');
  const canvas = el('canvas', 'chart');
  const readout = el('div', 'readout');
  stage.append(canvas, readout);
  const stats = el('dl', 'stats');
  const stat = {};
  for (const k of ['open', 'high', 'low']) {
    const box = el('div', 'stat');
    const dd = el('dd');
    box.append(el('dt', '', k), dd);
    stats.append(box);
    stat[k] = dd;
  }
  const main = el('div', 'main');
  main.append(focus, stage, stats);
  const watch = el('ul', 'watch');
  markets.append(watch, main);

  const callsView = el('section', 'view v-callouts');
  const form = el('form', 'post');
  form.noValidate = true;
  const fields = {};
  const field = (name, attrs) => {
    const wrap = el('label', 'fld');
    const input = el('input');
    Object.assign(input, attrs);
    input.name = name;
    input.autocomplete = 'off';
    input.autocapitalize = 'characters';
    input.spellcheck = false;
    wrap.append(el('span', 'fld-l', name), input);
    input.addEventListener('input', () => wrap.classList.remove('bad'));
    fields[name] = { wrap, input };
    return wrap;
  };
  const sideWrap = el('div', 'fld side-pick');
  let side = 'L';
  const sideBtns = ['L', 'S'].map((v) => {
    const b = el('button', `seg ${v === 'L' ? 'up' : 'down'}`, v === 'L' ? '▲' : '▼');
    b.type = 'button';
    b.setAttribute('aria-label', v === 'L' ? 'long' : 'short');
    b.setAttribute('aria-pressed', String(v === side));
    b.addEventListener('click', () => {
      side = v;
      sideBtns.forEach((x, i) => x.setAttribute('aria-pressed', String(['L', 'S'][i] === v)));
      sideWrap.classList.remove('bad');
    });
    return b;
  });
  sideWrap.append(el('span', 'fld-l', 'side'), el('div', 'segs'));
  sideWrap.lastChild.append(...sideBtns);
  const send = el('button', 'send');
  send.type = 'submit';
  send.setAttribute('aria-label', 'post');
  send.append(svg('M5 12h14M13 6l6 6-6 6'));
  form.append(
    field('symbol', { maxLength: 8, inputMode: 'text' }),
    sideWrap,
    field('entry', { inputMode: 'decimal', maxLength: 12 }),
    field('target', { inputMode: 'decimal', maxLength: 12 }),
    send,
  );
  const calls = el('ol', 'calls');
  callsView.append(form, calls);

  const sigView = el('section', 'view v-signals');
  const sigList = el('ul', 'sigs');
  sigView.append(sigList);

  const lastCall = { id: -2, n: -1 };

  function drawChart() {
    chartQueued = false;
    if (route !== 'markets' || !feed.quote_count()) return;
    const w = stage.clientWidth;
    const h = stage.clientHeight;
    if (!w || !h) return;
    const text = css('--muted');
    const val = feed.draw_chart(
      canvas, selected, w, h, dpr(), hover,
      css('--chart'), css('--chart-area'), css('--grid'), text, `11px ${css('--mono')}`,
    );
    readout.textContent = hover >= 0 ? val : '';
  }
  const queueChart = () => {
    if (!chartQueued) {
      chartQueued = true;
      requestAnimationFrame(drawChart);
    }
  };

  canvas.addEventListener('pointermove', (e) => {
    hover = e.clientX - canvas.getBoundingClientRect().left;
    queueChart();
  });
  canvas.addEventListener('pointerleave', () => {
    hover = -1;
    queueChart();
  });
  new ResizeObserver(queueChart).observe(stage);

  function renderFocus(animate) {
    if (!feed.quote_count()) return;
    fSym.textContent = feed.quote_sym(selected);
    fPx.textContent = feed.quote_price(selected);
    const d = feed.quote_dir(selected);
    fChg.textContent = `${arrow(d)} ${feed.quote_change(selected)}`;
    fChg.className = `f-chg ${dirClass(d)}`;
    stat.open.textContent = feed.quote_open(selected);
    stat.high.textContent = feed.quote_high(selected);
    stat.low.textContent = feed.quote_low(selected);
    if (animate) pulse(fPx);
    queueChart();
  }

  function select(i) {
    if (rows[selected]) rows[selected].btn.setAttribute('aria-pressed', 'false');
    selected = i;
    rows[i].btn.setAttribute('aria-pressed', 'true');
    renderFocus(false);
  }

  function spark(i) {
    const r = rows[i];
    const d = feed.quote_dir(i);
    feed.draw_spark(r.spark, i, 56, 24, dpr(), css(d < 0 ? '--down' : d > 0 ? '--up' : '--muted'));
  }

  function syncRows() {
    const n = feed.quote_count();
    for (let i = rows.length; i < n; i++) {
      const li = el('li');
      const btn = el('button', 'row');
      btn.type = 'button';
      btn.setAttribute('aria-pressed', String(i === selected));
      const sym = el('span', 'sym');
      const sp = el('canvas', 'spark');
      sp.style.width = '56px';
      sp.style.height = '24px';
      const px = el('span', 'px');
      const chg = el('span', 'chg');
      btn.append(sym, sp, px, chg);
      btn.addEventListener('click', () => select(i));
      li.append(btn);
      watch.append(li);
      rows.push({ btn, sym, px, chg, spark: sp, v: -1 });
    }
    let focusChanged = false;
    for (let i = 0; i < n; i++) {
      const r = rows[i];
      const v = feed.quote_version(i);
      if (v === r.v) continue;
      const first = r.v === -1;
      r.v = v;
      r.sym.textContent = feed.quote_sym(i);
      r.px.textContent = feed.quote_price(i);
      const d = feed.quote_dir(i);
      r.chg.textContent = `${arrow(d)} ${feed.quote_change(i)}`;
      r.chg.className = `chg ${dirClass(d)}`;
      spark(i);
      if (!first) pulse(r.px);
      if (i === selected) focusChanged = !first;
    }
    renderFocus(focusChanged);
    if (route === 'signals') renderSignals();
  }

  function renderCalls() {
    const n = feed.callout_count();
    if (n === lastCall.n && feed.callout_id(0) === lastCall.id) return;
    lastCall.n = n;
    lastCall.id = feed.callout_id(0);
    const frag = document.createDocumentFragment();
    for (let i = 0; i < n; i++) {
      const li = el('li', 'call');
      const long = feed.callout_long(i);
      const s = el('span', `side ${long ? 'up' : 'down'}`, long ? '▲' : '▼');
      s.setAttribute('aria-label', long ? 'long' : 'short');
      s.setAttribute('role', 'img');
      li.append(
        s,
        el('span', 'c-sym', feed.callout_sym(i)),
        el('span', 'c-lvl', `${feed.callout_entry(i)} → ${feed.callout_target(i)}`),
        el('span', 'c-who', feed.callout_author(i)),
        el('time', 'c-ago', ago(feed.callout_ts(i))),
      );
      frag.append(li);
    }
    calls.replaceChildren(frag);
  }

  function renderSignals() {
    const n = feed.quote_count();
    const items = [];
    for (let i = 0; i < n; i++) {
      items.push({ i, dir: feed.signal_dir(i), conf: feed.signal_conf(i) });
    }
    items.sort((a, b) => b.conf - a.conf);
    const frag = document.createDocumentFragment();
    for (const { i, dir, conf } of items) {
      const li = el('li', 'sig');
      const meter = el('span', 'meter');
      const fill = el('span', `fill ${dirClass(dir)}`);
      fill.style.width = `${conf}%`;
      meter.append(fill);
      meter.setAttribute('role', 'img');
      meter.setAttribute('aria-label', `${conf}%`);
      li.append(
        el('span', 'c-sym', feed.quote_sym(i)),
        el('span', `s-dir ${dirClass(dir)}`, arrow(dir)),
        meter,
        el('span', 's-conf', `${conf}%`),
      );
      frag.append(li);
    }
    sigList.replaceChildren(frag);
  }

  function shake(wrap) {
    wrap.classList.remove('bad', 'shake');
    void wrap.offsetWidth;
    wrap.classList.add('bad', 'shake');
  }

  let sending = false;
  form.addEventListener('submit', (e) => {
    e.preventDefault();
    if (sending) return;
    const symbol = fields.symbol.input.value.trim().toUpperCase();
    fields.symbol.input.value = symbol;
    const entry = fields.entry.input.value;
    const target = fields.target.input.value;
    const bad = check_callout(symbol, side, entry, target);
    if (bad) {
      if (bad & 1) shake(fields.symbol.wrap);
      if (bad & 2) shake(fields.entry.wrap);
      if (bad & 4) shake(fields.target.wrap);
      return;
    }
    const author = /^[a-z0-9_]{1,24}$/.test(state.session?.name || '') ? state.session.name : 'you';
    const line = make_callout(Math.floor(Math.random() * 1e9) + 1e9, Date.now() / 1000, author, side, symbol, entry, target);
    if (!line) return;
    sending = true;
    send.disabled = true;
    form.classList.add('busy');
    const done = (reply) => {
      if (reply) {
        const changed = feed.apply(reply);
        if (changed & 2) renderCalls();
        fields.entry.input.value = '';
        fields.target.input.value = '';
      } else {
        shake(fields.entry.wrap);
        shake(fields.target.wrap);
      }
      sending = false;
      send.disabled = false;
      form.classList.remove('busy');
    };
    if (document.documentElement.dataset.mode === 'demo') {
      setTimeout(() => done(line), 500);
      return;
    }
    fetch(state.api + '/api/callouts', { method: 'POST', credentials: 'include', headers: { 'Content-Type': 'text/plain' }, body: line })
      .then((r) => (r.ok ? r.text() : ''))
      .catch(() => '')
      .then(done);
  });

  const views = { markets, callouts: callsView, signals: sigView };
  function show() {
    const name = location.hash.slice(1);
    route = views[name] ? name : 'markets';
    for (const [k, v] of Object.entries(views)) v.hidden = k !== route;
    for (const [k, a] of Object.entries(links)) {
      if (k === route) a.setAttribute('aria-current', 'page');
      else a.removeAttribute('aria-current');
    }
    root.dataset.route = route;
    if (route === 'signals') renderSignals();
    if (route === 'markets') queueChart();
  }

  syncRows();
  if (rows.length) select(0);
  renderCalls();

  const body = el('div', 'body');
  body.append(markets, callsView, sigView);
  root.append(bar, nav, body);
  addEventListener('hashchange', show);
  show();

  state.onFeed = (changed) => {
    if (changed & 1) syncRows();
    if (changed & 2) renderCalls();
  };
  setInterval(() => {
    if (!document.hidden) {
      calls.querySelectorAll('.call').forEach((li, i) => {
        li.querySelector('time').textContent = ago(feed.callout_ts(i));
      });
      if (route === 'signals') renderSignals();
    }
  }, 15000);
}
