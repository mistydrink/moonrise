import init, { Intro, Feed } from './pkg/moonrise_intro_web.js';

const READY = 2;
const DONE = 4;
const FONT = 'MoonMono, ui-monospace, monospace';

const canvas = document.getElementById('intro');
const retry = document.getElementById('retry');
const root = document.getElementById('app');
const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;
const tauri = window.__TAURI_INTERNALS__;

let returning = false;
try {
  returning = localStorage.getItem('mr.seen') === '1';
} catch {}

const state = { api: '', feed: null, session: null, socket: null, dash: null, onFeed: null };
let intro = null;
let mounting = false;
let finished = false;

const timeout = (p, ms) =>
  Promise.race([p, new Promise((_, rej) => setTimeout(() => rej(new Error('timeout')), ms))]);

async function get(path, ms) {
  const ac = new AbortController();
  const t = setTimeout(() => ac.abort(), ms);
  try {
    return await fetch(state.api + path, { credentials: 'include', signal: ac.signal, cache: 'no-store' });
  } finally {
    clearTimeout(t);
  }
}

function closeSocket() {
  const ws = state.socket;
  state.socket = null;
  if (ws) {
    ws.onclose = ws.onerror = ws.onmessage = null;
    ws.close();
  }
}

let backoff = 500;
function openSocket() {
  closeSocket();
  return new Promise((resolve, reject) => {
    const base = state.api || location.origin;
    const ws = new WebSocket(base.replace(/^http/, 'ws') + '/api/stream');
    state.socket = ws;
    let first = true;
    ws.onmessage = (e) => {
      if (typeof e.data === 'string' && state.feed) {
        const changed = state.feed.apply(e.data);
        if (changed && state.onFeed) state.onFeed(changed);
      }
      if (first) {
        first = false;
        backoff = 500;
        resolve();
      }
    };
    ws.onclose = () => {
      if (first) return reject(new Error('closed'));
      if (state.socket === ws && finished) {
        state.socket = null;
        setTimeout(reconnect, backoff);
        backoff = Math.min(backoff * 2, 15000);
      }
    };
  });
}

function reconnect() {
  if (!state.socket && !document.hidden) openSocket().catch(() => setTimeout(reconnect, backoff));
}

const demo = document.documentElement.dataset.mode === 'demo';
const sim = [];

async function demoSnapshot() {
  const r = await get('./demo.txt', 5000);
  if (!r.ok) throw new Error(String(r.status));
  const now = Math.floor(Date.now() / 1000);
  const lines = (await r.text()).split('\n').map((l) => {
    const f = l.trim().split(' ');
    if (f[0] === 't') sim.push({ sym: f[1], price: +f[2], open: +f[3] });
    if (f[0] === 'c') f[2] = String(now + Number(f[2]));
    return f.join(' ');
  });
  state.feed.apply(lines.join('\n'));
}

function demoStream() {
  setInterval(() => {
    if (!sim.length) return;
    let out = '';
    for (let n = 1 + Math.floor(Math.random() * 3); n > 0; n--) {
      const q = sim[Math.floor(Math.random() * sim.length)];
      const move = Math.round(q.price * (Math.random() - 0.5) * 0.003) || 1;
      if (q.price + move > 1) q.price += move;
      out += `t ${q.sym} ${q.price} ${q.open}\n`;
    }
    const changed = state.feed.apply(out);
    if (changed && state.onFeed) state.onFeed(changed);
  }, 400);
}

const tasks = [
  { ms: 3000, run: () => Promise.all([document.fonts.load(`16px MoonMono`), document.fonts.load(`16px MoonSans`)]) },
  {
    ms: 4000,
    run: async () => {
      const r = await get('/api/session', 4000);
      if (r.status === 204) state.session = null;
      else if (r.ok) state.session = await r.json();
      else throw new Error(String(r.status));
    },
  },
  {
    ms: 5000,
    run: async () => {
      const r = await get('/api/snapshot', 5000);
      if (!r.ok) throw new Error(String(r.status));
      state.feed.apply(await r.text());
    },
  },
  { ms: 6000, run: openSocket, fail: closeSocket },
  { ms: 5000, run: async () => { state.dash = await import('./dash.js'); } },
].map((t) => ({ ...t, status: 'idle' }));

state.data = {};
state.load = async (name) => {
  if (state.data[name]) return state.data[name];
  const r = await get(demo ? `./data/${name.replace('/', '-')}.json` : `/api/v1/${name}`, 6000);
  if (r.status === 401) {
    state.locked = true;
    return null;
  }
  if (!r.ok) throw new Error(String(r.status));
  state.data[name] = await r.json();
  return state.data[name];
};

tasks.splice(4, 0, {
  ms: 6000,
  status: 'idle',
  run: () => Promise.all(['overview', 'scanner', 'risk', 'candles/MNQ'].map((n) => state.load(n))),
});

if (demo) {
  tasks[1].run = async () => { state.session = null; };
  tasks[2].run = demoSnapshot;
  tasks[3].run = async () => demoStream();
  tasks[3].fail = null;
}

function runTask(t) {
  t.status = 'running';
  return timeout(t.run(), t.ms).then(
    () => { t.status = 'done'; },
    () => {
      t.status = 'failed';
      t.fail?.();
      showRetry();
    },
  );
}

function showRetry() {
  if (tasks.some((t) => t.status === 'running')) return setTimeout(showRetry, 100);
  if (tasks.some((t) => t.status === 'failed')) {
    retry.hidden = false;
    retry.disabled = false;
  }
}

retry.addEventListener('click', () => {
  if (retry.disabled) return;
  retry.disabled = true;
  retry.hidden = true;
  tasks.filter((t) => t.status === 'failed').forEach(runTask);
});

function progress() {
  const done = tasks.filter((t) => t.status === 'done').length;
  return [done / tasks.length, done === tasks.length];
}

let pending = 0;
function resize() {
  if (pending) return;
  pending = requestAnimationFrame(() => {
    pending = 0;
    intro?.resize(innerWidth, innerHeight, devicePixelRatio || 1);
  });
}
const watcher = new ResizeObserver(resize);

const painted = () => new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));

async function handoff() {
  mounting = true;
  state.dash.mount(root, state);
  root.hidden = false;
  await painted();
  try {
    localStorage.setItem('mr.seen', '1');
  } catch {}
  root.classList.add('in');
  if (intro && !reduced) {
    intro.begin_handoff();
  } else {
    canvas.classList.add('out');
    setTimeout(finish, 320);
  }
}

function finish() {
  if (finished) return;
  finished = true;
  if (intro) {
    intro.release();
    intro.free();
    intro = null;
  }
  watcher.disconnect();
  cancelAnimationFrame(pending);
  canvas.remove();
  retry.remove();
  root.focus({ preventScroll: true });
}

let shown = false;
function loop(now) {
  if (finished) return;
  const [p, all] = progress();
  if (intro) {
    intro.set_progress(p, all);
    const phase = intro.frame(now);
    if (phase === READY && !mounting) handoff();
    if (phase === DONE) return finish();
  } else if (all && !mounting) {
    handoff();
  }
  if (!shown) {
    shown = true;
    tauri?.invoke('ready');
  }
  requestAnimationFrame(loop);
}

async function start() {
  if (tauri) state.api = await tauri.invoke('api_base').catch(() => '');
  await init();
  state.feed = new Feed();
  await runTask(tasks[1]);
  if (state.session?.paid) {
    await timeout(document.fonts.load('16px MoonMono'), 2500).catch(() => {});
    try {
      intro = new Intro(canvas, FONT, returning, reduced);
      intro.resize(innerWidth, innerHeight, devicePixelRatio || 1);
      watcher.observe(document.documentElement);
    } catch {
      intro = null;
    }
  }
  tasks.filter((t) => t.status === 'idle').forEach(runTask);
  requestAnimationFrame(loop);
}

addEventListener('pageshow', (e) => {
  if (!e.persisted) return;
  if (!finished) location.reload();
  else reconnect();
});
addEventListener('pagehide', () => {
  if (finished) closeSocket();
});
document.addEventListener('visibilitychange', () => {
  if (!document.hidden && finished) reconnect();
});

start().catch(() => {
  retry.hidden = false;
  retry.onclick = () => location.reload();
});
