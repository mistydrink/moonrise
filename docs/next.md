# Next session

## Direction from mist
- Neon on black, taken from the intro: deep purple, magenta and cyan glow. Cyan is the one accent and the brightest thing on screen. Tokens live in `apps/web/www/app.css`, the shader palette in `crates/intro-web/src/gl.rs`.
- Intro is a moon rising over a river with a rippling reflection. No galaxy band or meteor. First visit about 3s, returning about 1.6s (`crates/ascii/src/timeline.rs`). DPR capped at 1.5.
- The dashboard and landing site are not restyled yet beyond the color tokens; that is deliverable 4.

## Done
- Intro palette moved to navy, blue and white; galaxy band, meteor and longer beat added.
- `app.css` restyled to night-blue tokens with a static CSS starfield; white is only the focus price; up/down colors only on data with +/- and ▲/▼.
- `crates/data`: per-quote price history ring buffer (cap 600), `seed_history`, high/low, `parse_price`, `validate_callout`, `momentum`; unit tested.
- `crates/chart`: pure scaling, nice ticks, index lookup; unit tested.
- `intro-web`: 2D canvas chart (2px line, faint area, 3 grid lines, right axis, hover crosshair with value) and watchlist sparklines; `check_callout`, `make_callout`, signal and stat getters on `Feed`.
- `dash.js`: hash routes `#markets`, `#callouts` (post form), `#signals` (momentum direction and confidence bar); top nav on desktop, bottom nav with 44px targets on mobile. Screenshots checked at 375, 1440 and 800x380.

- `POST /api/callouts` in the Go server (session required, line revalidated, author from session, published privately on the stream, tested); the web form sends the validated line there outside demo mode and applies the server's reply.

## To do
1. The signals view is a momentum stub; wire the model gateway when it exists.
2. Real-data history: the server snapshot has no history, so charts are seeded locally; add a history endpoint.
3. Hosting: Wrangler needs a Cloudflare login. Without one, `npx wrangler deploy --temporary` gives a URL that must be claimed within 60 minutes.

## Rules
No UI text beyond MOONRISE, navigation labels and real data. No code comments. Commit as misty <78385680+mistydrink@users.noreply.github.com> with no Claude attribution. Repo stays private. Run `cargo xtask check` before pushing.
