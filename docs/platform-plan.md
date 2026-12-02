# MOONRISE: Research Record and Platform Plan

*Written 2026-12-01 for the owner and any developer they hire. Every number below comes from backtests, research runs and the results file `data/research/LATEST.md` produced in this project. Nothing is estimated unless it says "estimate".*

**How to read results**
- **Win rate** is always shown with **n**, the number of closed trades.
- **R** is profit or loss measured in units of the risk taken on a trade. +1R means you won as much as you risked.
- **PF** (profit factor) is gross profit ÷ gross loss. Above 1 means the system made money overall.
- **p** is the chance the result is just luck. Lower is better, and 0.05 or less is the usual bar.

---

## 1. Summary

**What MOONRISE is today.** MOONRISE is a locally run trading platform for **MNQ (Micro E-mini Nasdaq-100) futures**:
- A Python backend and a React dashboard at `http://localhost:8787`.
- It imports real market data, backtests strategies, paper-trades with simulated money, learns from results, and scans related futures markets.
- It has a gated path to live trading through Tradovate that is **switched off and blocked** today.
- **No real money has ever been traded.**

**Honest state of the strategy**
- The original strategy (**v1**) lost money on recent 5-minute data: n=12, win rate 16.7%, −$1,075.
- A disciplined search found **v2**, an hourly version. On an untouched test period it made **+$1,648 over 33 trades** (win rate 64%, PF 1.50). Over 2 years it made **+$3,766 over 96 trades** (win rate 60%, PF 1.47).
- It is **promising but unproven**:
  - The evidence is borderline (p ≈ 0.07).
  - It was picked from 480 tried settings.
  - It lost money on the Dow and Russell futures.
  - It was profitable in only 10 of 21 months.
- **v2 has been paper-trading forward since 2026-12-01.** No paper trades have closed yet. Forward results are the real test, because they cannot be overfit.

**Top 5 next steps**
1. **Let v2 paper-trade for months**, until roughly 30+ closed trades, without tuning it. Then compare against the backtest's expectations (about +0.17R per trade, about 3 trades a month).
2. **Get licensed 1-minute history** (Databento or similar) and re-test v1 and v2 on years of clean data.
3. **Finish or drop the paused multi-market paper work** (section 4), and commit the pending scanner changes.
4. **Add authentication before MOONRISE is ever reachable from the internet** (section 5).
5. **Keep live trading off** until the forward evidence holds up, every Tradovate endpoint is verified, and the owner explicitly approves.

---

## 2. What has been built

### 2.1 Architecture

| Layer | Technology | Notes |
|---|---|---|
| Backend API | Python 3.13, FastAPI, Uvicorn | `mnq/` package; started with `python -m mnq` or `scripts\start.ps1` |
| Database | SQLAlchemy 2 + Alembic migrations, SQLite (`data/mnq.db`) | Schema is PostgreSQL-compatible; migrations `0001` (initial) and `0002` (account instrument, *uncommitted*) |
| Frontend | React 19, TypeScript, Vite, Tailwind 4, Recharts | `frontend/`, built into `frontend/dist` and served by the backend |
| Background loops | asyncio + worker threads (`mnq/execution/runtime.py`) | Every ~15 s: data feed (every 15 min), paper trading, multi-market scanner, alert rules, live (gated) |
| Real-time UI | WebSocket `/api/ws` | Pushes notifications and events |

### 2.2 Main modules

| Area | Module(s) | What it does |
|---|---|---|
| Config & secrets | `mnq/config.py`, `.env` | Settings from environment; secrets never returned by the API |
| Data | `mnq/data/` (importer, store, bars, calendar, providers, yahoo_feed, databento_src, symbols) | Import CSV/Parquet, validate, de-duplicate, time zones + DST, CME schedule gap check, resampling, no-look-ahead rule |
| Analysis | `mnq/analysis/` | Indicators, market structure, smart-money concepts, volume profile, sessions, regime detection, statistics |
| Strategy | `mnq/strategy/` (engine, params, versions, runner) | 6-category confluence score; append-only versions; one bar loop shared by backtests and paper trading |
| Risk | `mnq/risk/engine.py` | Final authority over every order (section 2.4) |
| Execution | `mnq/execution/` (simbroker, paper, router, runtime, tradovate/) | Conservative simulated fills; forward paper trading; gated live router; Tradovate adapter + simulated Tradovate for tests |
| Learning | `mnq/learning/` | Per-trade reviews, persistent performance memory, insights (n ≥ 30), champion/challenger validation gates, optional Claude analyst |
| Backtesting | `mnq/backtest/` | Backtests, walk-forward with embargo and untouched holdout |
| Dashboard data | `mnq/insights.py`, `mnq/scanner.py`, `mnq/market_scan.py`, `mnq/alerts.py`, `mnq/api/*` | Performance series, market snapshot, cross-market futures scanner, simultaneous setup scanner, custom alerts |
| Prop firms | `mnq/propfirm.py` | Lucid Trading rule templates (off by default, can only tighten risk) |

### 2.3 Dashboard pages

| Page | Purpose |
|---|---|
| Overview | Paper and live performance (always separate), MNQ chart, market info, active trades, equity, daily P&L, rolling win rate, drawdown, recent activity |
| Trading | Paper, Live (emergency controls, gated activation) and Trade history tabs |
| Live Charts | Candlestick charts for MNQ, NQ, ES, YM, RTY with EMA/VWAP, setup markers and the simultaneous setup scanner |
| Strategies | Measured signal performance, confluence model, versions, recent setups with reasons |
| Backtesting | Run backtests and walk-forward; results, breakdowns, trade-on-chart |
| Market Scanner | Futures price-chart cards, correlation and divergence vs MNQ |
| Learning Engine | Original vs champion vs challenger, validation results, learning log |
| Analytics | Win rate by strategy, setup, regime and session (always with n) |
| Accounts, Settings | Simulated accounts, prop-firm profiles, risk/cost settings (typed confirmation), backups |
| Technology, Intelligence, Alerts, Data, Events | Feature overview, trend/momentum/sizing, alert rules, data import, event and risk logs |

### 2.4 Safety design

- **The risk engine has the final say.** It checks every order from the strategy, learning, webhooks or the UI.
- **Hard caps live in code**, and settings can only make them stricter:
  - maximum **3 contracts**
  - **1 position** at a time
  - **3 trades per day**
  - a **stop loss is mandatory**
  - **no averaging down**
  - **full-size NQ is disabled**
- **Configurable limits:** per-trade risk, daily loss (including the worst case of the next stop-out), drawdown, consecutive losses, profit stop, entry window, flatten time, news blackout.
- **Paper and live are kept apart.** They use separate trade tables (`paper_trades`, `live_trades`, `backtest_trades`), and statistics are never combined.
- **Kill switch:** blocks all new trades and flattens positions; releasing it needs a typed confirmation.
- **Live gate (all required):**
  - `MNQ_ALLOW_LIVE=true` in `.env`
  - a broker connection
  - a discovered account
  - the typed confirmation `ENABLE LIVE <account>`
  - no open positions anywhere when switching
  - a strategy version the owner approved for live
  - every required Tradovate endpoint verified
  - the kill switch off
- **Tradovate:** only 4 endpoints were confirmed from Tradovate's official example code. The other 7 and the base URLs are **blocked** until verified (`config/tradovate_endpoints.json`).
- **Credentials** live only in `.env` (ignored by git), never in the UI, logs or chat.

### 2.5 Data sources

| Source | Status | Notes |
|---|---|---|
| Yahoo Finance (`yfinance`) | In use | Free, unofficial, delayed, front-month continuous (not adjusted at rolls). ~60 days of 5m, ~2 years of 1h. Auto feed every 15 min. |
| Databento | Importer ready, not used | Licensed CME data back to 2010; owner declined the sign-up (address required) |
| Dukascopy CSV | Importer ready, not used | Nasdaq-100 CFD stored as a separate `NDX_CFD` proxy series; export widget was down |
| TradingView webhook | Ready, not configured | Authenticated bar feed + signals; needs a public HTTPS URL |
| Tradovate market data | Not implemented | Needs a subscription and protocol verification |

### 2.6 Tests and history

- **74 automated tests pass** at the last committed state. They cover:
  - fills, fees, slippage, stop/target logic and P&L math
  - no look-ahead
  - risk limits and the kill switch
  - paper/live separation, restart behaviour
  - webhook authentication and deduplication
  - simulated Tradovate
  - learning persistence, backtests, the scanner, and more
- **Commits on `paper-trading-dashboard`**, oldest first, none pushed:

| Commit | Change |
|---|---|
| `ced326a` | Original MNQ platform (in `mnq-bot/`) |
| `fa55831` | Snapshot of the old memecoin bot |
| `e87b254`, `f8d7ed0` | Memecoin bot archived to `legacy/`; platform moved to repo root; `.gitignore` fix |
| `357209a` | MOONRISE rebrand, data sources, sizing, feature engines |
| `7cc9a30` | Preview launch config |
| `c8f499e`, `ea9963b` | Hourly research, forward paper feed, research markets; test fix |
| `cd99bd7` | Live Charts + simultaneous multi-market scanner |
| `2d453e5` | Real price charts for every scanned market |

---

## 3. Research done and findings

### 3.1 Data used and its limits

- **MNQ 5-minute:** 10,887 bars, Oct 4 – Nov 30, 2026 (Yahoo). Only about 2 months.
- **MNQ 1-hour:** 11,432 bars, Dec 2, 2024 – Dec 1, 2026 (Yahoo). About 2 years.
- **NQ, ES, YM, RTY 1-hour:** about 11,400 bars each over the same 2 years (Yahoo), used for research only.
- **Limits:**
  - Yahoo is unofficial and delayed.
  - The continuous series jumps at contract rolls (not back-adjusted).
  - Exchange holidays appear as gaps.
  - There is no bid/ask data, so order-flow features are off.

### 3.2 Five-minute strategy (v1 and variants)

| Run | Trades (n) | Win rate | Net | PF | Notes |
|---|---|---|---|---|---|
| #3 v1, original tight risk limits | 0 | – | $0 | – | All 34 accepted setups blocked: stops of 80–250 pts exceeded the $150 / 60-pt caps |
| #4/#5 v1, widened stops, 1 MNQ | 12 | 16.7% (95% CI 5–45%) | −$1,075 | 0.51 | Avg −0.38R per trade, p = 0.87 |
| v1, risk-based sizing 1–3 MNQ (research) | 12 | 25% (CI 9–53%) | −$1,634 | 0.44 | Bigger size magnified the losses |
| #6 walk-forward + optimisation | 0 out-of-sample | – | – | – | No configuration reached the 20-trade minimum per training window; nothing selected |
| 480-config search, 5m (2 qualified) | 30 each on test | 47% | +$201 / +$277 | 1.07 / 1.10 | Average R slightly negative on test: no usable edge |

Conclusion: 2 months of 5-minute data is too little to judge anything, and the 5-minute strategy showed no edge.

### 3.3 The disciplined hourly search

- **Train:** Jan 1, 2025 – Jan 20, 2026. **Test (untouched):** Jan 21 – Dec 1, 2026.
- **480 settings tried on training data only.** 27 qualified under rules fixed in advance: n ≥ 40, PF ≥ 1.2, positive expectancy.
- **The top 5 were each tested once on the untouched period, and all 5 are reported:**

| Finalist | Train (n, win, net) | Test (n, win, net, PF) | Verdict |
|---|---|---|---|
| #1 | 120, 57%, +$2,207 | 52, 42%, **−$2,221**, 0.71 | Failed |
| #2 (became v2) | 62, 60%, +$2,499 | 33, 64%, **+$1,648**, 1.50 | Passed |
| #3 (near-identical) | 63, 59%, +$2,289 | 33, 64%, **+$1,632**, 1.50 | Passed |
| #4 | 60, 58%, +$2,128 | 29, 59%, +$316, 1.10 | Marginal |
| #5 | 57, 60%, +$1,243 | 24, 42%, **−$935**, 0.72 | Failed |

**Two finalists failed on new data despite looking good in training.** That is why the untouched test matters.

**v2's settings:**
- hourly bars, with daily and 4-hour context
- needs 3 of 6 confirmations, with the higher-timeframe trend required
- market entry, profit target at 1R
- stop 12 ticks beyond the swept level
- London + New York sessions, so the paper entry window starts at 03:00 ET

### 3.4 Dashboard backtests (hourly, real MNQ)

| Run | n | Win rate (95% CI) | Net | PF | Profitable months |
|---|---|---|---|---|---|
| #7 v1 hourly, 2 years | 27 | 59% (41–75%) | +$533 | 1.34 | 7/13 |
| #8 v2, 2 years | 96 | 60% (50–70%) | +$3,766 | 1.47 | 10/21 |
| #9 v2, test period only | 32 | 66% (48–80%) | +$2,010 | 1.68 | 5/8 |
| #10 / #11 auto re-run (v2 / v1) | 96 / 27 | same as #8 / #7 | same | same | — |

### 3.5 Robustness battery (`data/research/LATEST.md`)

**Cross-market (v2, hourly, 2 years; compare R, not dollars)**

| Market | n | Win rate | PF | Avg per trade |
|---|---|---|---|---|
| MNQ | 96 | 60% | 1.47 | +0.13R |
| NQ (same index) | 95 | 58% | 1.26 | +0.08R |
| ES (S&P) | 111 | 56% | 1.13 | +0.02R |
| YM (Dow) | 118 | 42% | 0.77 | −0.06R |
| RTY (Russell) | 82 | 48% | 0.83 | −0.07R |

**Other tests**
- **Nearby settings, one change at a time:** profit factor stayed between 1.26 and 1.66 for every change that traded. Two changes had no effect. One made zero trades, a quirk of the test itself: a 0.75R target sits below the strategy's 1.0 minimum reward:risk.
- **Higher costs:** double slippage, double commission, or both still gave a profit factor of 1.44–1.46.
- **Quarters and years:** 7 of 8 quarters profitable; 2025 +$2,173 (n=60); 2026 +$1,593 (n=36). By month, only 10 of 21 were profitable.
- **Monte Carlo** (20,000 synthetic years resampled from v2's trades):
  - about 55 trades per year
  - **13% chance of a losing year**
  - median year +6.9R (5th–95th percentile: −3.4R to +16.9R)
  - median worst drawdown 4.2R (95th percentile 8.8R)

### 3.6 What this does and does not prove

- **Does show:** v2 held up on one untouched period. It isn't on a fragile knife-edge setting, it survives higher costs, and it was positive on MNQ in both years.
- **Does not prove an edge:**
  - The best p is about 0.07, before adjusting for the 480 settings tried.
  - It fails on YM and RTY and is weak on ES.
  - Months are profitable only about half the time.
  - All of the data is free, unofficial and only 2 years long.
- **The deciding evidence is v2's forward paper trades.** Zero have closed as of this writing.

---

## 4. Open and in-progress work

**Paused mid-change (uncommitted in the working tree; do not deploy as-is):**
- **Per-market micro-futures paper trading.** Goal: separate simulated $50K accounts trading MES (S&P data), MYM (Dow), M2K (Russell) and MGC (gold) alongside MNQ, each with correct contract values. Full-size NQ stays disabled. **Done so far:**
  - contract specs (`mnq/instruments.py`)
  - `instrument` / `data_symbol` columns on accounts, plus migration `0002`
  - `allowed_instruments` in the risk config, with live forced to MNQ only
  - per-instrument rounding, sizing and P&L in the strategy engine, runner, trade records and backtester

  **Not done yet:**
  - paper engine per account
  - 2 years of gold history and gold in the auto feed
  - creating the accounts
  - UI roles
  - tests

  The full test suite has **not** been re-run after these edits.
- **Daily forward record + per-market backtests:** after each trading day, copy each market's paper trades into a "Forward record" on the Backtesting page, and re-run a backtest per market. Not started.
- **Futures-only scanner:** QQQ, VIX, the dollar index, EUR/USD and Bitcoin were removed and the text updated. Finished and tested, but **not committed**.

**Known limitations**
- No exchange holiday calendar (missing days are flagged as "possible holiday").
- No built-in economic news calendar (blackout windows are entered by hand).
- Optimisation is grid/random search only (no Bayesian optimiser).
- 7 Tradovate endpoints and the base URLs are unverified, so live is blocked.
- No broker commission pull (live net = gross until reconciled).
- Tradovate token renewal re-authenticates instead of renewing.
- **No authentication of any kind.** Anyone who can reach the port has full control.
- Everything runs only while the PC is on and the server process is running.

---

## 5. Website: running MOONRISE as a hosted site

Today MOONRISE is a single-user app on `localhost`. Hosting it means it stays on 24/7 and can be opened from anywhere. **It must not be exposed to the internet in its current form: there is no login.**

### 5.1 What is needed

| Need | What to do | Why |
|---|---|---|
| Hosting | **VPS** (one Linux server, e.g. 2 vCPU / 4 GB), **managed platform** (Render, Fly.io, Railway), or **containers** (Docker on a VPS or a cloud container service) | Must run 24/7; the paper loop, feed and scanner stop when the process stops |
| Always-on process | systemd/supervisor or the platform's process manager; restart on crash | Background loops live inside the API process today; a separate worker + scheduler is cleaner |
| Database | Move SQLite → **managed PostgreSQL** (schema is already compatible; set `MNQ_DATABASE_URL`, run Alembic) | Concurrent access, backups, durability |
| HTTPS + domain | Domain name; reverse proxy (Caddy/nginx or the platform's) with automatic TLS | Required for logins, and for TradingView webhooks |
| **Authentication** | Login (email + password with strong hashing), secure sessions or short-lived tokens, **2FA** (TOTP), roles (owner/admin vs read-only), lockout after failed attempts | None exists today; the single most important item |
| API protection | Require auth on **every** endpoint (webhook keeps its own passphrase), CSRF protection for cookie sessions, strict CORS, rate limiting | Prevents others controlling the bot |
| Secrets | Move `.env` values to the host's secret store or a vault; never in the repo or images | Broker and data keys |
| Backups | Daily automated Postgres backups, tested restore, off-site copy | Trade history must never be lost |
| Monitoring | Uptime check, error tracking (e.g. Sentry), structured logs, alerts on feed/loop failures and kill switch | Know when the bot stops |
| Market data | A **licensed real-time feed** (Databento, a broker feed, or a CME-licensed vendor) | Yahoo is unofficial and delayed; its terms don't allow redistribution. CME charges for showing real-time data to other people |
| TradingView webhooks | Public HTTPS URL `https://<domain>/api/webhooks/tradingview` + passphrase | Already implemented; just needs hosting |
| Security hardening | Dependency updates, firewall (only 443 open), no debug endpoints, audit log of logins and setting changes | Standard for anything that can trade |
| Legal / compliance | "Not investment advice" and risk disclaimers. Respect data-vendor redistribution terms. **If offered to other people** (subscriptions, managing their accounts or signals), get professional advice on broker and regulatory rules (e.g. CFTC/NFA in the US) | Trading software for others is a regulated area |

### 5.2 Rough effort and cost (estimates only)

| Item | Effort (developer time) | Monthly cost |
|---|---|---|
| Hosting (VPS or managed) | 1–3 days to set up | $10–$60 |
| Managed PostgreSQL + backups | 1 day | $15–$50 |
| Authentication (login, 2FA, roles, protect all endpoints) | 1–2 weeks | $0 (self-built) or $0–$25 (auth service) |
| Monitoring / error tracking | 1–2 days | $0–$30 |
| Domain + TLS | hours | ~$1–$2 (domain); TLS free |
| Licensed market data | 1–3 days to integrate | Highly variable: roughly tens to hundreds of dollars per month for personal use; more if shown to others (check vendor and CME fees) |
| Legal review (only if offered to others) | — | One-off professional fees |

### 5.3 Ordered checklist

1. Add authentication + 2FA, and protect every endpoint (test locally first).
2. Containerise or script the deployment; separate the API from the background worker.
3. Provision PostgreSQL; migrate and verify data.
4. Deploy behind HTTPS on a domain; firewall everything else.
5. Move secrets into the host's secret store.
6. Turn on backups and test a restore.
7. Add monitoring and alerts (process down, feed stale, kill switch, errors).
8. Switch to a licensed data feed; keep Yahoo only as a fallback for personal research.
9. Point TradingView webhooks at the public URL.
10. Add disclaimers; get legal advice before letting anyone else use it.

---

## 6. App (mobile, optionally desktop)

An app is just another screen for the same hosted backend. **Everything in section 5 comes first**, especially authentication.

### 6.1 Options

| Option | What it is | Pros | Cons | Effort (estimate) |
|---|---|---|---|---|
| **PWA** (recommended first) | The existing React site made installable ("Add to Home Screen") | Fastest; one codebase; no app-store review | Fewer native features; iOS push needs iOS 16.4+ and the app added to the home screen | 1–2 weeks |
| React Native / Expo | A real mobile app that shares TypeScript types and the API | App-store presence; better native feel and push | Screens must be rebuilt; two codebases to maintain | 4–8 weeks |
| Fully native (Swift/Kotlin) | Separate iOS and Android apps | Best performance and polish | Most expensive; two separate codebases | 3–6 months |
| Desktop (optional) | Wrap the website with Tauri/Electron | Desktop icon, notifications | Little benefit over a browser tab | 1–2 weeks |

### 6.2 What any app needs

- **The hosted backend from section 5.** An app cannot talk to `localhost` on your PC.
- **Token-based login:** short-lived access tokens + refresh tokens, and the same 2FA.
- **Push notifications** for alerts, setups, fills, risk blocks and kill-switch events (web push for a PWA; APNs/FCM for native apps).
- **Mobile-friendly layouts and charts:** simplified overview, a compact chart view, large tap targets for emergency controls.
- **Poor-network behaviour:** clearly show "stale data" and reconnect automatically; never act on outdated prices.
- **Security:**
  - biometric unlock (Face ID / fingerprint) to open the app
  - **never store broker credentials on the phone**; they stay on the server
  - sign out remotely if a phone is lost
- **Live controls on mobile use the same server-side gates.** The phone can only *request* actions such as the kill switch or flatten; the server's risk engine and live gate still decide.
- **App stores (native only):**
  - Apple Developer ($99/year) and Google Play ($25 one-off) accounts
  - a privacy policy
  - finance apps get stricter review, and may need to show they are not offering unlicensed financial services

### 6.3 Checklist

1. Finish section 5 (hosted, authenticated, HTTPS).
2. Make every page responsive; add a mobile overview and emergency-controls screen.
3. Add a PWA manifest, service worker and web push for alerts.
4. Add biometric or PIN unlock, and remote sign-out.
5. Test on real iOS and Android devices and on bad connections.
6. Only if needed: build an Expo app reusing the API and types; prepare store listings, a privacy policy and review notes.

---

## 7. Recommended roadmap

| Phase | Goal | Done when |
|---|---|---|
| 1 | **Finish and verify multi-market paper trading** (or drop it); commit pending work; keep v2 running untouched | Tests pass; each market's paper results show separately; the daily forward record appears on the Backtesting page |
| 2 | **Gather forward evidence** | v2 reaches ~30+ closed paper trades; results compared honestly to the backtest (≈ +0.17R/trade, PF ≈ 1.5) |
| 3 | **Licensed data** | Years of clean 1-minute MNQ history imported; v1/v2 re-tested; conclusions updated |
| 4 | **Hosted website with authentication** | Section 5 checklist complete; nothing reachable without login + 2FA |
| 5 | **PWA** | Installable on phone, push alerts working, emergency controls usable on mobile |
| 6 | **Native app** (only if the PWA isn't enough) | Store-approved app using the same API and gates |
| Live trading (separate decision) | **Only after:** convincing forward evidence, every Tradovate endpoint verified against official docs, a demo-account dry run, and the owner's explicit approval. Start with 1 MNQ | All live-gate conditions met; owner types the confirmation |

*Throughout:* never tune v2 on its own forward results. Keep paper and live results separate. Always show win rate with its sample size.
