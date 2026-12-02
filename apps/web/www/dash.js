import { draw_series, draw_bars, draw_candles, draw_spark_values } from './pkg/moonrise_intro_web.js';

const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};
const usd = (v, sign) => {
  const s = Math.abs(v).toLocaleString('en-US', { minimumFractionDigits: 0, maximumFractionDigits: 0 });
  return `${v < 0 ? '-' : sign && v > 0 ? '+' : ''}$${s}`;
};
const pct = (v, d = 1) => `${(v * 100).toFixed(d)}%`;
const num = (v, d = 2) => v.toLocaleString('en-US', { minimumFractionDigits: d, maximumFractionDigits: d });
const signed = (v, d = 2, suf = '') => `${v > 0 ? '+' : v < 0 ? '-' : ''}${Math.abs(v).toFixed(d)}${suf}`;
const dir = (v) => (v > 0 ? 'up' : v < 0 ? 'down' : '');
const blocks = ' .:-=+*#%@';
const spark = (vals) => {
  const lo = Math.min(...vals);
  const hi = Math.max(...vals);
  return vals.map((v) => blocks[Math.round(((v - lo) / (hi - lo || 1)) * 9)]).join('');
};
const meter = (v, max, w = 20) => {
  const f = Math.round(Math.min(1, v / max) * w);
  return `${'#'.repeat(f)}${'.'.repeat(w - f)}`;
};
const ago = (ts) => {
  const s = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
};
const day = (ts) => new Date(ts * 1000).toISOString().slice(0, 10);

let css;
const reduce = matchMedia('(prefers-reduced-motion: reduce)').matches;
const SPRING = 'linear(0, 0.0447, 0.1574, 0.3078, 0.4697, 0.6221, 0.7531, 0.8576, 0.9346, 0.9862, 1.0164, 1.0303, 1.0328, 1.0287, 1.0213, 1.0133, 1.0063, 1.0011, 0.998, 0.9965, 0.9962, 0.9967, 0.9976, 1)';

function pill(bar, sel) {
  const p = el('span', 'pill');
  p.setAttribute('aria-hidden', 'true');
  bar.prepend(p);
  let placed = false;
  const place = () => {
    const a = bar.querySelector(sel);
    if (!a || !a.offsetWidth) {
      p.style.opacity = '0';
      return;
    }
    if (!placed) p.style.transition = 'none';
    p.style.opacity = '1';
    p.style.width = `${a.offsetWidth}px`;
    p.style.transform = `translateX(${a.offsetLeft}px)`;
    if (!placed) {
      placed = true;
      p.getBoundingClientRect();
      p.style.transition = '';
    }
    if (bar.scrollWidth > bar.clientWidth) a.scrollIntoView({ block: 'nearest', inline: 'nearest', behavior: reduce ? 'auto' : 'smooth' });
  };
  new ResizeObserver(place).observe(bar);
  bar.sync = place;
  return place;
}

function countTo(node, to, fmt, ms = 900) {
  if (reduce) {
    node.textContent = fmt(to);
    return;
  }
  const t0 = performance.now();
  const step = (now) => {
    const k = Math.min(1, (now - t0) / ms);
    node.textContent = fmt(Math.round(to * (1 - Math.pow(1 - k, 4))));
    if (k < 1) requestAnimationFrame(step);
  };
  node.textContent = fmt(0);
  requestAnimationFrame(step);
}

function enter(view) {
  if (reduce) return;
  const flat = view.matches('.grid-ov, .grid-2, .cols3, .cards');
  const items = flat ? [...view.children] : [...view.children].flatMap((c) => (c.matches('div:not(.tabs):not(.panel)') && c.children.length ? [...c.children] : [c]));
  items.forEach((c, i) =>
    c.animate([{ opacity: 0, transform: 'translateY(14px) scale(0.97)' }, { opacity: 1, transform: 'none' }], {
      duration: 560,
      delay: Math.min(i, 8) * 45,
      easing: SPRING,
      fill: 'backwards',
    }),
  );
}
const tok = (n) => css.getPropertyValue(n).trim();
const font = () => `11px ${tok('--mono')}`;

function panel(title, cls = '') {
  const p = el('section', `panel ${cls}`);
  if (title) p.append(el('h2', 'ph', title));
  return p;
}

function stat(label, value, cls = '', sub) {
  const s = el('div', `stat ${cls}`);
  s.append(el('span', 'sl', label), el('span', 'sv', value));
  if (sub) s.append(el('span', 'ss', sub));
  return s;
}

function table(cols, rows) {
  const t = el('table', 'tbl');
  const hr = el('tr');
  cols.forEach((c) => hr.append(el('th', c.num ? 'n' : '', c.h)));
  const th = el('thead');
  th.append(hr);
  t.append(th);
  const tb = el('tbody');
  rows.forEach((r) => {
    const tr = el('tr', r._cls || '');
    cols.forEach((c, i) => {
      const v = r[i];
      const td = el('td', c.num ? 'n' : '');
      if (v && typeof v === 'object') {
        td.textContent = v.t;
        if (v.c) td.classList.add(v.c);
      } else td.textContent = v;
      tr.append(td);
    });
    tb.append(tr);
  });
  t.append(tb);
  const wrap = el('div', 'tblw');
  wrap.append(t);
  return wrap;
}

function chartBox(h0, paint) {
  const fill = h0 === 'fill';
  const box = el('div', fill ? 'chart fill' : 'chart');
  if (!fill) box.style.height = `${h0}px`;
  let shown = false;
  const c = el('canvas');
  c.setAttribute('role', 'img');
  const tip = el('div', 'tip');
  tip.hidden = true;
  box.append(c, tip);
  let hover = -1;
  let raf = 0;
  const draw = () => {
    raf = 0;
    const w = box.clientWidth;
    const h = fill ? box.clientHeight : h0;
    if (!w || !h) return;
    c.style.width = `${w}px`;
    c.style.height = `${h}px`;
    const out = paint(c, w, h, Math.min(devicePixelRatio || 1, 2), hover);
    if (out && hover >= 0) {
      tip.hidden = false;
      tip.textContent = out.text;
      tip.style.transform = `translateX(${Math.min(Math.max(hover - 40, 0), w - 150)}px)`;
    } else tip.hidden = true;
    if (!shown) {
      shown = true;
      if (!reduce) c.animate([{ clipPath: 'inset(0 100% 0 0)' }, { clipPath: 'inset(0 0 0 0)' }], { duration: 1100, easing: 'cubic-bezier(0.22, 1, 0.36, 1)' });
    }
  };
  const queue = () => raf || (raf = requestAnimationFrame(draw));
  c.addEventListener('pointermove', (e) => {
    hover = e.offsetX;
    queue();
  });
  c.addEventListener('pointerleave', () => {
    hover = -1;
    queue();
  });
  new ResizeObserver(queue).observe(box);
  box.redraw = queue;
  return box;
}

const split = (s) => (s ? s.split('|') : null);

function overview(state) {
  const o = state.data.overview;
  const v = el('div', 'view grid-ov');
  const hero = panel('', 'hero');
  const net = el('div', 'big');
  countTo(net, o.backtest.net, (v) => usd(v, true), 1100);
  const hl = el('div', 'hl');
  const ring = el('div', 'ring');
  const rin = el('div');
  rin.append(el('div', 'rv', `${o.forward.closed}/${o.forward.target}`), el('div', 'ss', 'forward'));
  ring.append(rin);
  hl.append(el('div', 'kick', `${o.strategy} · 2y backtest · MNQ 1h`), net, el('div', 'stats'));
  hero.append(hl, ring);
  hl.lastChild.append(
    stat('Win', pct(o.backtest.winRate), '', `n=${o.backtest.n}`),
    stat('PF', num(o.backtest.pf)),
    stat('Avg', signed(o.backtest.avgR, 2, 'R')),
    stat('Max DD', `${o.maxDdR}R`),
  );
  const eq = panel('Equity');
  eq.append(
    chartBox('fill', (c, w, h, dpr, hv) => {
      const r = draw_series(c, o.equity, w, h, dpr, hv, tok('--text'), tok('--area'), tok('--line'), tok('--muted'), font());
      const s = split(r);
      return s && { text: `#${s[0]}  $${s[1]}` };
    }),
  );
  const pr = panel('Per trade R');
  pr.append(
    chartBox(150, (c, w, h, dpr, hv) => {
      const s = split(draw_bars(c, o.tradeR, w, h, dpr, hv, tok('--up'), tok('--down'), tok('--line'), tok('--muted'), font()));
      return s && { text: `#${+s[0] + 1}  ${signed(+s[1], 2, 'R')}` };
    }),
  );
  const roll = panel('Rolling win, 20');
  const tail = el('pre', 'ascii tail');
  tail.append(el('span', '', spark(o.rolling.slice(-64))));
  roll.append(tail, el('div', 'ss', `${pct(o.rolling.at(-1), 0)} last 20`));
  const fw = panel('Forward paper');
  fw.append(
    el('pre', 'ascii', `[${meter(o.forward.closed, o.forward.target)}] ${o.forward.closed}/${o.forward.target}`),
    el('div', 'kv'),
  );
  fw.lastChild.append(
    stat('Since', o.forward.since),
    stat('Expect', `+${o.forward.expectR}R/trade`),
    stat('Pace', `~${o.forward.perMonth}/mo`),
    stat('Balance', usd(o.forward.balance)),
  );
  const live = panel('Live', 'live');
  live.append(el('div', 'state blocked', o.live.state.toUpperCase()), gateList(o.live.gate));
  const log = panel('Activity', 'log');
  o.events.forEach((e) => {
    const r = el('div', 'ev');
    r.append(el('span', 'et', ago(e.ts)), el('span', `ek k-${e.kind}`, e.kind), el('span', 'ex', e.text));
    log.append(r);
  });
  v.append(hero, eq, pr, roll, fw, live, log);
  return v;
}

function gateList(gate) {
  const ul = el('ul', 'gate');
  gate.forEach((g) => {
    const li = el('li', g.ok ? 'ok' : 'no');
    li.append(el('span', 'gm', g.ok ? '[x]' : '[ ]'), el('span', '', g.name));
    ul.append(li);
  });
  return ul;
}

async function trading(state, sub) {
  const v = el('div', 'view');
  const tabs = el('div', 'tabs');
  const body = el('div');
  const go = (k) => {
    tabs.querySelectorAll('button').forEach((b) => b.setAttribute('aria-selected', String(b.dataset.k === k)));
    tabs.sync();
    const put = (n) => {
      body.replaceChildren(n);
      if (v.isConnected) enter(body);
    };
    if (k === 'paper') put(paperPane(state));
    if (k === 'live') put(livePane(state));
    if (k === 'history') historyPane(state).then((n) => k === tabs.querySelector('[aria-selected="true"]')?.dataset.k && put(n));
    history.replaceState(null, '', `#trading/${k}`);
  };
  ['paper', 'live', 'history'].forEach((k) => {
    const b = el('button', 'tab', k[0].toUpperCase() + k.slice(1));
    b.type = 'button';
    b.dataset.k = k;
    b.setAttribute('role', 'tab');
    b.onclick = () => go(k);
    tabs.append(b);
  });
  tabs.setAttribute('role', 'tablist');
  pill(tabs, '[aria-selected="true"]');
  v.append(tabs, body);
  go(['paper', 'live', 'history'].includes(sub) ? sub : 'paper');
  return v;
}

function paperPane(state) {
  const o = state.data.overview;
  const g = el('div', 'grid-2');
  const acct = panel('Paper account');
  const bal = el('div', 'big');
  countTo(bal, o.forward.balance, (v) => usd(v), 900);
  acct.append(bal, el('div', 'kv'));
  acct.lastChild.append(stat('Open', o.forward.open ? o.forward.open.sym : 'flat'), stat('Closed', String(o.forward.closed)), stat('Strategy', o.strategy));
  const k = panel('Kill switch');
  k.append(killControl(state));
  g.append(acct, k);
  return g;
}

function livePane(state) {
  const o = state.data.overview;
  const p = panel('Live gate');
  const f = el('form', 'confirm');
  const inp = el('input');
  inp.placeholder = 'ENABLE LIVE <account>';
  inp.setAttribute('aria-label', 'Typed confirmation');
  inp.disabled = true;
  const b = el('button', 'btn', 'Enable');
  b.disabled = true;
  f.append(inp, b);
  f.onsubmit = (e) => e.preventDefault();
  p.append(el('div', 'state blocked', o.live.state.toUpperCase()), gateList(o.live.gate), f);
  return p;
}

async function historyPane(state) {
  const t = await state.load('trades');
  const p = panel('Trades');
  p.append(
    table(
      [{ h: 'Date' }, { h: 'Side' }, { h: 'Setup' }, { h: 'Entry', num: 1 }, { h: 'Exit', num: 1 }, { h: 'R', num: 1 }, { h: 'P&L', num: 1 }],
      t.map((x) => [
        day(x.ts),
        { t: x.long ? '▲ long' : '▼ short', c: x.long ? 'up' : 'down' },
        x.setup,
        num(x.entry),
        num(x.exit),
        { t: signed(x.r), c: dir(x.r) },
        { t: usd(x.pnl, true), c: dir(x.pnl) },
      ]),
    ),
  );
  return p;
}

function killControl(state) {
  const wrap = el('div', 'kill');
  const render = () => {
    wrap.replaceChildren();
    const on = !!state.kill;
    wrap.append(el('div', `state ${on ? 'blocked' : 'armed'}`, on ? 'ENGAGED' : 'OFF'));
    const f = el('form', 'confirm');
    const b = el('button', `btn ${on ? '' : 'danger'}`, on ? 'Release' : 'Engage');
    let inp;
    if (on) {
      inp = el('input');
      inp.placeholder = 'RELEASE';
      inp.setAttribute('aria-label', 'Type RELEASE');
      inp.autocomplete = 'off';
      f.append(inp);
    }
    f.append(b);
    f.onsubmit = async (e) => {
      e.preventDefault();
      if (on && inp.value !== 'RELEASE') {
        inp.setAttribute('aria-invalid', 'true');
        inp.animate([{ translate: '0' }, { translate: '-8px' }, { translate: '8px' }, { translate: '-4px' }, { translate: '0' }], 300);
        return;
      }
      b.disabled = true;
      const next = !on;
      try {
        if (!state.demo) {
          const r = await fetch(`${state.api}/api/v1/kill`, {
            method: 'POST',
            credentials: 'include',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ engaged: next, confirm: on ? 'RELEASE' : '' }),
          });
          if (!r.ok) throw new Error();
        }
        state.kill = next;
      } catch {
        b.disabled = false;
        return;
      }
      render();
    };
    wrap.append(f);
  };
  render();
  return wrap;
}

async function charts(state, sub) {
  const v = el('div', 'view');
  const syms = ['MNQ', 'NQ', 'ES', 'YM', 'RTY'];
  const tabs = el('div', 'tabs');
  tabs.setAttribute('role', 'tablist');
  const holder = el('div');
  const head = el('div', 'chead');
  const show = async (sym) => {
    tabs.querySelectorAll('button').forEach((b) => b.setAttribute('aria-selected', String(b.textContent === sym)));
    tabs.sync();
    const d = await state.load(`candles/${sym}`);
    if (!d) return;
    const n = d.ohlc.length / 4;
    const last = d.ohlc[n * 4 - 1];
    const first = d.ohlc[0];
    head.replaceChildren(el('span', 'csym', sym), el('span', 'cpx', num(last)), el('span', `cchg ${dir(last - first)}`, signed(((last - first) / first) * 100, 2, '%')), el('span', 'ss', `${d.frame} · ${n} bars · ${d.setups.length} setups`));
    holder.replaceChildren(
      chartBox(Math.max(320, Math.min(520, innerHeight - 260)), (c, w, h, dpr, hv) => {
        const s = split(draw_candles(c, d.ohlc, d.ema, Uint32Array.from(d.setups || []), w, h, dpr, hv, tok('--cup'), tok('--cdown'), tok('--soft'), tok('--line'), tok('--muted'), font()));
        return s && { text: `O ${s[1]}  H ${s[2]}  L ${s[3]}  C ${s[4]}` };
      }),
    );
    history.replaceState(null, '', `#charts/${sym}`);
  };
  syms.forEach((s) => {
    const b = el('button', 'tab', s);
    b.type = 'button';
    b.setAttribute('role', 'tab');
    b.onclick = () => show(s);
    tabs.append(b);
  });
  pill(tabs, '[aria-selected="true"]');
  const p = panel('');
  p.append(head, holder);
  v.append(tabs, p);
  await show(syms.includes(sub) ? sub : 'MNQ');
  return v;
}

async function backtests(state) {
  const b = await state.load('backtests');
  const v = el('div', 'view grid-2');
  const runs = panel('Runs', 'wide');
  runs.append(
    table(
      [{ h: 'Run' }, { h: 'Strategy' }, { h: 'TF' }, { h: 'n', num: 1 }, { h: 'Win', num: 1 }, { h: 'Net', num: 1 }, { h: 'PF', num: 1 }, { h: 'Months+', num: 1 }],
      b.runs.map((r) => [r.id, r.name, r.frame, r.n, pct(r.win), { t: usd(r.net, true), c: dir(r.net) }, num(r.pf), r.months]),
    ),
  );
  const fin = panel(`Finalists · ${b.qualified}/${b.tried} qualified · p≈${b.p}`, 'wide');
  fin.append(
    table(
      [{ h: '#' }, { h: 'Train n', num: 1 }, { h: 'Train net', num: 1 }, { h: 'Test n', num: 1 }, { h: 'Test win', num: 1 }, { h: 'Test net', num: 1 }, { h: 'PF', num: 1 }, { h: 'Verdict' }],
      b.finalists.map((f) => Object.assign([f.rank, f.trainN, usd(f.trainNet, true), f.testN, pct(f.testWin, 0), { t: usd(f.testNet, true), c: dir(f.testNet) }, num(f.testPf), f.promoted ? `${f.verdict} → v2` : f.verdict], { _cls: f.promoted ? 'hl' : '' })),
    ),
  );
  const mk = panel('Cross-market, v2');
  const max = Math.max(...b.markets.map((m) => Math.abs(m.avgR)));
  b.markets.forEach((m) => {
    const r = el('div', 'bar');
    const n = Math.round((Math.abs(m.avgR) / max) * 14);
    r.append(el('span', 'bs', m.sym), el('span', `bb ${dir(m.avgR)}`, '#'.repeat(n) || '.'), el('span', `bv ${dir(m.avgR)}`, signed(m.avgR, 2, 'R')), el('span', 'ss', `n=${m.n} PF ${num(m.pf)}`));
    mk.append(r);
  });
  const mc = panel(`Monte Carlo · ${(b.monteCarlo.years / 1000).toFixed(0)}k years`);
  const m = b.monteCarlo;
  mc.append(el('div', 'kv'));
  mc.lastChild.append(
    stat('Losing year', pct(m.losingYear, 0)),
    stat('Median', `+${m.medianR}R`),
    stat('5–95%', `${m.p5R}R … +${m.p95R}R`),
    stat('Median DD', `${m.medianDdR}R`),
    stat('95% DD', `${m.p95DdR}R`),
    stat('Trades/yr', `~${m.tradesPerYear}`),
  );
  v.append(runs, fin, mk, mc);
  return v;
}

function scanner(state) {
  const d = state.data.scanner;
  const feed = state.feed;
  const v = el('div', 'view cards');
  const cards = d.map((m) => {
    const c = el('a', 'card');
    c.href = `#charts/${m.sym}`;
    const top = el('div', 'ctop');
    const px = el('span', 'cpx');
    const ch = el('span', 'cchg');
    top.append(el('span', 'csym', m.sym), px, ch);
    const cv = el('canvas', 'spk');
    const meta = el('div', 'kv');
    meta.append(stat('Corr', num(m.corr)), stat('Div 24h', signed(m.div, 2, '%'), dir(m.div)), stat('Score', `${m.score}/6`));
    const tag = el('div', `tag ${m.setup ? (m.side === 'long' ? 'up' : 'down') : ''}`, m.setup ? `${m.side === 'long' ? '▲' : '▼'} setup ${m.side}` : '— no setup');
    c.append(top, cv, meta, tag);
    v.append(c);
    return { m, px, ch, cv };
  });
  const paint = () => {
    const dpr = Math.min(devicePixelRatio || 1, 2);
    cards.forEach(({ m, px, ch, cv }) => {
      let i = -1;
      for (let k = 0; k < feed.quote_count(); k++) if (feed.quote_sym(k) === m.sym) i = k;
      if (i >= 0) {
        px.textContent = feed.quote_price(i);
        ch.textContent = feed.quote_change(i);
        ch.className = `cchg ${dir(feed.quote_dir(i))}`;
      } else px.textContent = num(m.close.at(-1));
      const w = Math.floor(cv.getBoundingClientRect().width);
      if (w > 0 && cv.dataset.w !== String(w)) {
        cv.dataset.w = String(w);
        draw_spark_values(cv, m.close, w, 44, dpr, tok('--muted'));
        cv.style.width = '';
        cv.style.height = '';
      }
    });
  };
  requestAnimationFrame(paint);
  new ResizeObserver(() => {
    cards.forEach(({ cv }) => delete cv.dataset.w);
    paint();
  }).observe(v);
  v.onFeed = paint;
  return v;
}

async function learning(state) {
  const d = await state.load('learning');
  const v = el('div', 'view cols3');
  d.forEach((m) => {
    const p = panel(m.role, m.role === 'champion' ? 'champ' : '');
    p.append(el('div', 'big', m.name), el('div', 'ss', `${m.frame} · ${m.status}`), el('div', 'kv'));
    p.lastChild.append(stat('n', String(m.stat.n)), stat('Win', pct(m.stat.winRate)), stat('PF', num(m.stat.pf)), stat('Net', usd(m.stat.net, true), dir(m.stat.net)));
    p.append(gateList(m.gates));
    v.append(p);
  });
  return v;
}

function risk(state) {
  const d = state.data.risk;
  const v = el('div', 'view grid-2');
  const hard = panel('Hard caps');
  const fmt = (l) => (l.unit === '$' ? usd(l.value) : l.unit === 'required' || l.unit === 'off' ? l.unit : `${l.value}${l.unit ? ` ${l.unit}` : ''}`);
  hard.append(
    table(
      [{ h: 'Cap' }, { h: 'Value', num: 1 }],
      d.hard.map((l) => [l.name, fmt(l)]),
    ),
  );
  const lim = panel('Limits');
  const f = el('form', 'limits');
  d.limits.forEach((l) => {
    const row = el('label', 'lim');
    const inp = el('input');
    inp.type = 'number';
    inp.inputMode = 'decimal';
    inp.min = '0';
    inp.value = String(l.value);
    inp.name = l.key;
    row.append(el('span', '', l.name), el('span', 'lu', l.unit), inp);
    f.append(row);
  });
  const conf = el('input');
  conf.placeholder = 'APPLY';
  conf.setAttribute('aria-label', 'Type APPLY');
  const save = el('button', 'btn', 'Save');
  const bar = el('div', 'confirm');
  bar.append(conf, save);
  f.append(bar);
  f.onsubmit = (e) => {
    e.preventDefault();
    const bad = [...f.querySelectorAll('input[type=number]')].filter((i) => !(i.valueAsNumber >= 0) || i.valueAsNumber > 1e6);
    bad.forEach((i) => i.setAttribute('aria-invalid', 'true'));
    if (bad.length || conf.value !== 'APPLY') {
      (bad[0] || conf).animate([{ translate: '0' }, { translate: '-8px' }, { translate: '8px' }, { translate: '0' }], 280);
      return;
    }
    save.disabled = true;
    setTimeout(() => {
      save.disabled = false;
      conf.value = '';
    }, 400);
  };
  lim.append(f);
  const k = panel('Kill switch');
  k.append(killControl(state));
  const al = panel('Instruments');
  al.append(el('div', 'big', d.allowed.join(' ')), el('div', 'ss', 'live'));
  v.append(hard, lim, k, al);
  return v;
}

function loginView(state) {
  const v = el('div', 'view login');
  const f = el('form', 'confirm');
  const inp = el('input');
  inp.placeholder = 'invite code';
  inp.setAttribute('aria-label', 'Invite code');
  inp.autocomplete = 'one-time-code';
  inp.maxLength = 128;
  const b = el('button', 'btn', 'Enter');
  f.append(inp, b);
  f.onsubmit = async (e) => {
    e.preventDefault();
    b.disabled = true;
    const r = await fetch(`${state.api}/api/session`, { method: 'POST', credentials: 'include', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ code: inp.value }) }).catch(() => null);
    if (r && r.ok) return location.reload();
    b.disabled = false;
    inp.setAttribute('aria-invalid', 'true');
    inp.animate([{ translate: '0' }, { translate: '-10px' }, { translate: '10px' }, { translate: '-6px' }, { translate: '0' }], 360);
  };
  v.append(el('div', 'big', 'MOONRISE'), f);
  return v;
}

const ROUTES = [
  ['overview', 'Overview', overview],
  ['trading', 'Trading', trading],
  ['charts', 'Charts', charts],
  ['backtests', 'Backtests', backtests],
  ['scanner', 'Scanner', scanner],
  ['learning', 'Learning', learning],
  ['risk', 'Risk', risk],
];

export function mount(root, state) {
  css = getComputedStyle(document.documentElement);
  state.demo = document.documentElement.dataset.mode === 'demo';
  state.kill = state.data.risk ? state.data.risk.kill : false;
  root.textContent = '';
  root.tabIndex = -1;
  const rail = el('nav', 'rail');
  rail.setAttribute('aria-label', 'Sections');
  const mark = el('a', 'mark', 'MOONRISE');
  mark.href = '#overview';
  rail.append(mark);
  const list = el('div', 'nav');
  const links = {};
  ROUTES.forEach(([k, label], i) => {
    const a = el('a', 'nl');
    a.href = `#${k}`;
    a.append(el('span', 'nk', String(i + 1)), el('span', '', label));
    links[k] = a;
    list.append(a);
  });
  const foot = el('div', 'rfoot');
  const clock = el('span', 'clk');
  foot.append(el('span', `dot ${state.demo ? 'sim' : 'on'}`), clock, el('span', 'who', state.session?.name || (state.demo ? 'sim' : '')));
  rail.append(list, foot);
  pill(list, '[aria-current="page"]');
  const main = el('main', 'main');
  main.id = 'content';
  root.append(rail, main);

  let current = null;
  let token = 0;
  const route = async () => {
    const [k, sub] = (location.hash.slice(1) || 'overview').split('/');
    const r = ROUTES.find((x) => x[0] === k) || ROUTES[0];
    Object.entries(links).forEach(([key, a]) => (key === r[0] ? a.setAttribute('aria-current', 'page') : a.removeAttribute('aria-current')));
    list.sync();
    const t = ++token;
    if (state.locked) {
      main.replaceChildren(loginView(state));
      return;
    }
    const old = current;
    const [view] = await Promise.all([
      r[2](state, sub),
      old && !reduce ? old.animate([{ opacity: 1 }, { opacity: 0, transform: 'scale(0.985)' }], { duration: 140, easing: 'ease-in', fill: 'forwards' }).finished.catch(() => {}) : null,
    ]);
    if (t !== token) return;
    view.dataset.route = r[0];
    current = view;
    main.replaceChildren(view);
    main.scrollTop = 0;
    enter(view);
  };
  addEventListener('hashchange', route);
  addEventListener('keydown', (e) => {
    if (e.target.closest('input,textarea') || e.metaKey || e.ctrlKey || e.altKey) return;
    const i = Number(e.key) - 1;
    if (ROUTES[i]) location.hash = ROUTES[i][0];
  });
  const tick = () => {
    const d = new Date();
    clock.textContent = d.toLocaleTimeString('en-US', { hour12: false, timeZone: 'America/New_York' }) + ' ET';
  };
  tick();
  setInterval(tick, 1000);
  state.onFeed = () => current?.onFeed?.();
  route();
}
