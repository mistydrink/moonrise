# Next session

## Direction from mist
- Theme: white and dark blue, 90/10. 90% deep night-blue space, 10% white starlight (moon, title, focus price, active state). All colors live in CSS tokens in `apps/web/www/app.css` and the shader palette in `crates/intro-web/src/gl.rs`, so a flip to 90% white is one place each.
- Astral/galaxy theme, consistent with mist's portfolio (black hole, Big Bang, orbit). The intro has a Milky Way band, a denser star field and a shooting star; carry stars and orbit motifs into the app.
- The intro was too short. First visit is now about 6.6s and returning about 3s (`crates/ascii/src/timeline.rs`).
- Wants a workable demo site, not a thin shell.

## Done in the last session
- Intro palette moved to navy, blue and white; galaxy band, meteor and longer beat added. Tests pass.

## To do, in order
1. Restyle `app.css` to the navy/white 90/10 tokens with a faint static starfield behind the app. White is the only accent and is used once per screen (the focus price). Up/down colors on data only, always with a +/- sign and ▲/▼ (CVD separation is in the 6–8 band).
2. Price history in `crates/data`: a ring buffer per quote (cap 600) pushed on change, plus `seed_history(seed)` that walks backwards to the current price so charts have data on first paint. Add unit tests.
3. A `crates/chart` crate with pure scaling and nice-tick logic (unit tested). Draw from `intro-web` through web-sys 2D context: a 2px line, a faint area fill, 3 recessive grid lines, a right axis in text tokens, and a crosshair with value on hover. One series means no legend. Add sparklines in watchlist rows.
4. Hash routes in `dash.js`: `#markets` (watchlist, focus price, big chart, open/high/low), `#callouts` (feed plus a post form: symbol, side, entry, target; validated in Rust; submit disabled while sending; invalid fields shake and turn red), `#signals` (model gateway stub; demo signals from momentum in Rust, with direction and a confidence bar). Desktop gets a top nav; mobile gets a bottom nav with 3 items and 44px targets.
5. Rebuild with `cargo xtask pages`, screenshot at 375, 1440, wide and short landscape, then push.
6. Hosting: Wrangler needs a Cloudflare login. Without one, `npx wrangler deploy --temporary` gives a URL that must be claimed within 60 minutes.

## Rules
No UI text beyond MOONRISE, navigation labels and real data. No code comments. Commit as misty <78385680+mistydrink@users.noreply.github.com> with no Claude attribution. Repo stays private. Run `cargo xtask check` before pushing.
