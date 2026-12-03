# Payments and backend

## Recommendation
Stripe, using hosted Checkout for subscriptions and the hosted Customer Portal for cancel, card changes and invoices. Card data never touches Moonrise, which keeps PCI scope at the lightest level (SAQ A), and the portal gives the easy cancel we need before launch without building it.

## How a purchase works
1. A signed-in member presses Subscribe. The page calls `POST /api/billing/checkout` with a plan id, never a price.
2. The Go server looks up the Stripe price id from env, creates a Checkout Session with the secret key, tags it with the user, and returns Stripe's URL.
3. Stripe takes payment and redirects back. The redirect proves nothing.
4. Stripe calls `POST /api/billing/webhook`. The server checks the `Stripe-Signature` HMAC against the webhook secret within 5 minutes, skips event ids it has already handled, and only then grants or revokes the entitlement.
5. The app checks the entitlement on the server for every paid feature, including the ASCII intro.

All of this is built in `server/internal/billing` and tested. It stays closed (`403 not_for_sale`) until all three are set: `MOONRISE_FOR_SALE=on`, `STRIPE_SECRET_KEY`, `STRIPE_WEBHOOK_SECRET`, plus `STRIPE_PRICE_MOONRISE` and `MOONRISE_SITE_URL`.

## What has to change before taking money
- **Host the Go server.** Vercel only serves the static site; it can't hold the WebSocket stream or long-lived state. Fly.io or Railway run the single Go binary with TLS and env secrets for a few dollars a month. Point `api.` at it and add the origin to the CSP.
- **Real storage.** Entitlements, invites and processed event ids live in memory today and vanish on restart. Move them to Postgres (Neon or Supabase) with row level security, one row per user, unique on Stripe customer id and event id.
- **Accounts.** Invite codes become email sign-in (magic link) so a Stripe customer maps to one person.
- **Portal link.** Add `POST /api/billing/portal` that returns a Customer Portal session for the signed-in user.
- **Stripe setup.** One product, one monthly price, webhook endpoint subscribed to `checkout.session.completed`, `customer.subscription.updated`, `customer.subscription.deleted`. Test mode first with `stripe listen --forward-to localhost:8080/api/billing/webhook`.
- **Price.** $49 a month on the page is a placeholder. Set the real one in `server/internal/billing/billing.go` and `index.html`.

## Security rules
- Secret and webhook keys only in server env, never in the repo or the browser. Only a publishable key could ever reach the frontend, and hosted Checkout doesn't need one.
- Rate limits on checkout (5 a minute per user), invites (3 a minute per IP) and sign-in (5 a minute).
- Body size caps on every POST, strict CSP, no cross-origin requests.

## Legal, before launch
Selling trading calls on futures can fall under CFTC and NFA rules for commodity trading advisors, and backtest results need a hypothetical-performance disclosure. Get a lawyer to review the offer, the terms, the privacy policy and the risk disclosure before the band comes off.
