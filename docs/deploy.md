# Deploy

## Website (Vercel)
Vercel builds `target/pages` from `main` and proxies `/api/*` to the Fly API (`vercel.json`).

Set once in the Vercel project, Settings → Environment Variables:
- `MOONRISE_SUPPORT_EMAIL`: the support address shown in the footer and legal pages. The build fails without it, and Vercel keeps serving the last good deploy.

Turn on Web Analytics in the Vercel project. Invite signups send an `invite` event.

## API (Fly.io)
From `server/`:
```
fly apps create moonrise-api
fly volumes create moonrise_data --region iad --size 1
fly secrets set RESEND_API_KEY=... MOONRISE_MAIL_FROM="Moonrise <hello@your-domain>"
fly deploy
```
If `moonrise-api` is taken, pick another name and change it in `server/fly.toml` and `vercel.json`.

Accounts live in `/data/accounts.json` on the volume. Moving to Postgres is in `docs/payments.md`.

## Email (Resend)
Create a Resend account, verify a domain you own, and use an address on it for `MOONRISE_MAIL_FROM`. Without a verified domain Resend only delivers to your own inbox.

## Stripe, later
See `docs/payments.md`. Checkout stays closed until `MOONRISE_FOR_SALE=on` and the Stripe secrets are set on Fly.

## Before launch
Have a lawyer review `privacy.html`, `terms.html` and `risk.html`, and whether selling the app's calls needs CFTC/NFA registration or an exemption.
