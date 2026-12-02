# Next session

## Direction from mist
- Theme: white and dark blue, 90/10. 90% deep night-blue space, 10% white starlight (moon, title, focus price, active state). All colors live in CSS tokens in `apps/web/www/app.css` and the shader palette in `crates/intro-web/src/gl.rs`, so a flip to 90% white is one place each.
- Astral/galaxy theme, consistent with mist's portfolio (black hole, Big Bang, orbit). The intro has a Milky Way band, a denser star field and a shooting star; carry stars and orbit motifs into the app.
- The intro was too short. First visit is now about 6.6s and returning about 3s (`crates/ascii/src/timeline.rs`).
- Wants a workable demo site, not a thin shell.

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
