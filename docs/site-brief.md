# Landing site brief

## Job
Sell the Moonrise agent: an AI model that watches MNQ, NQ, ES, YM and RTY overnight and calls the setups it trusts. The site sells; the app (`/`) is the product. The dashboard is not the landing page.

## Reference
Future of Finance (Awwwards HM, Jun 2026, https://futureoffinance.peachweb.io/). Take its moves, not its assets, copy or template sections:
- fixed WebGL backdrop seen through reeded glass, with a curved light ribbon and grain
- frosted navy glass panels scrolling over the backdrop
- floating glass capsule nav with one solid CTA
- sticky stacked figure cards
- sticky feature scroll: visual pinned left, steps scroll right
- 70–110px medium-weight headlines with tight tracking, one sentence each

Leave out: partner logo walls, testimonials, invented percentages, numbered sections that aren't sequences, all-caps eyebrows, arrow buttons.

## Look
Navy, blue and white, 90/10 (`docs/next.md`). Night #04061a, deep #101531, moonlight #eef2ff as the one bright accent, steel #8d97bd for secondary text. Inter for type, the mono only for live prices. The moon is the brand object: in the backdrop it rises as you scroll.

## Rules carried over
- No helper text, captions or disclaimers. Copy written like someone at Moonrise: plain, specific, short.
- Real numbers only, pulled from `/api/public/figures`. Mock data until the model's record replaces it.
- One CTA, "Get an invite", always in the nav.
- Rust/WASM renders the backdrop, the ASCII hero, sparklines and charts. JS is glue.
- Self-hosted fonts, no cross-origin requests, CSP-safe (no inline scripts).
- 44px targets, focus rings, reduced motion, validate on blur, submit disabled while sending, errors with retry.
- Invite endpoint rate-limited per IP; duplicates look the same as new requests.

## Done means
Both drafts load with no console errors at 1440, 1280, 1024 and 390 wide, no horizontal scroll, the backdrop holds 60fps, and screenshots are reviewed before reporting.

## Where things live
- `/` is the landing site (draft A): `apps/web/www/index.html` with `site/site.css`, `site/site.js`, `site/head.js`.
- `/app.html` is the app. The desktop shell opens it directly.
- The ASCII moonrise plays only for signed-in members inside the app. Visitors without a session go straight to the invite screen.
- Draft B is parked at `site/b.html`, not linked from anywhere.
- mist is reworking the landing page into a product page for the agent and its app; check `git log` on `index.html` and `site/` before changing them.

## Open
- Payments aren't built, so "paid" currently means "has a session". Gate on a paid plan once billing exists.
- Real track record and confidence once the model plugs into the gateway.
- Privacy policy, terms and cancel flow before launch.
