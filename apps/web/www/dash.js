const el = (tag, cls, text) => {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
};

const dirClass = (d) => (d > 0 ? 'up' : d < 0 ? 'down' : '');

function ago(ts) {
  const s = Math.max(0, Math.floor(Date.now() / 1000 - ts));
  if (s < 60) return `${s}s`;
  if (s < 3600) return `${Math.floor(s / 60)}m`;
  if (s < 86400) return `${Math.floor(s / 3600)}h`;
  return `${Math.floor(s / 86400)}d`;
}

const pulse = (node) =>
  node.animate([{ opacity: 0.55 }, { opacity: 1 }], { duration: 240, easing: 'ease-out' });

export function mount(root, state) {
  const feed = state.feed;
  root.textContent = '';
  root.tabIndex = -1;

  const bar = el('header', 'bar');
  bar.append(el('span', 'mark', 'MOONRISE'));
  if (state.session?.name) bar.append(el('span', 'who', state.session.name));

  const focus = el('section', 'focus');
  const fSym = el('div', 'f-sym');
  const fPx = el('div', 'f-px');
  const fChg = el('div', 'f-chg');
  focus.append(fSym, fPx, fChg);

  const watch = el('ul', 'watch');
  const rows = [];
  let selected = 0;

  const calls = el('ol', 'calls');
  const lastCall = { id: -1, n: -1 };

  function renderFocus(animate) {
    if (!feed.quote_count()) return;
    fSym.textContent = feed.quote_sym(selected);
    fPx.textContent = feed.quote_price(selected);
    fChg.textContent = feed.quote_change(selected);
    fChg.className = `f-chg ${dirClass(feed.quote_dir(selected))}`;
    if (animate) pulse(fPx);
  }

  function select(i) {
    if (rows[selected]) rows[selected].btn.setAttribute('aria-pressed', 'false');
    selected = i;
    rows[i].btn.setAttribute('aria-pressed', 'true');
    renderFocus(false);
  }

  function syncRows() {
    const n = feed.quote_count();
    for (let i = rows.length; i < n; i++) {
      const li = el('li');
      const btn = el('button', 'row');
      btn.type = 'button';
      btn.setAttribute('aria-pressed', String(i === selected));
      const sym = el('span', 'sym');
      const px = el('span', 'px');
      const chg = el('span', 'chg');
      btn.append(sym, px, chg);
      btn.addEventListener('click', () => select(i));
      li.append(btn);
      watch.append(li);
      rows.push({ btn, sym, px, chg, v: -1 });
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
      r.chg.textContent = feed.quote_change(i);
      r.chg.className = `chg ${dirClass(feed.quote_dir(i))}`;
      if (!first) pulse(r.px);
      if (i === selected) focusChanged = !first;
    }
    renderFocus(focusChanged);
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
      const side = el('span', `side ${long ? 'up' : 'down'}`, long ? '▲' : '▼');
      side.setAttribute('aria-label', long ? 'long' : 'short');
      side.setAttribute('role', 'img');
      li.append(
        side,
        el('span', 'c-sym', feed.callout_sym(i)),
        el('span', 'c-lvl', `${feed.callout_entry(i)} → ${feed.callout_target(i)}`),
        el('span', 'c-who', feed.callout_author(i)),
        el('time', 'c-ago', ago(feed.callout_ts(i))),
      );
      frag.append(li);
    }
    calls.replaceChildren(frag);
  }

  syncRows();
  if (rows.length) select(0);
  renderCalls();

  const grid = el('div', 'grid');
  grid.append(focus, watch, calls);
  root.append(bar, grid);

  state.onFeed = (changed) => {
    if (changed & 1) syncRows();
    if (changed & 2) renderCalls();
  };
  setInterval(() => {
    if (!document.hidden) calls.querySelectorAll('.call').forEach((li, i) => {
      li.querySelector('time').textContent = ago(feed.callout_ts(i));
    });
  }, 15000);
}
