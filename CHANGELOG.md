# Changelog

Each release is tagged `vX.Y.Z` on master. Migrations are append-only, so every release upgrades a database in place.

## v0.4.0 — 2026-12-14

### Added

- Scheduled events: events dated ahead are held for their authors and delivered when they come due, addressable events included.
- `SELECT`, which groups and aggregates a relay's events with JMESPath expressions over an array of filters, bounded in expression size, groups, events read and time.
- An admin overview of active relays, attention items, moderation, invoices and activity, backed by relay stats and activity routes and a `payouts_ready` flag on tenants.
- A moderation queue shared by every admin: the feed's Unmoderated tab lists what no admin has reviewed yet, All lists everything, and items are marked reviewed as they're viewed.
- A relay whitelist for moderation: a whitelisted relay's items skip the queue but still show in All.
- Digest cards that fold runs of illegible events, such as encrypted app data and empty deletions, into counts by kind and relay.
- A card body for each event kind (profiles, notes, follows, reactions, reposts, reports, files, articles and highlights), pretty-printed JSON content, and a row of thumbnails for every URL an event mentions.

### Changed

- The moderation feed's 24 hour and 7 day ranges and its type filters are replaced by the Unmoderated and All tabs, and a relay links to its moderation feed.
- A REQ's limit counts only events the reader may see, so hidden events no longer shorten or empty a page.
- A room's creation is replayed before events dated just ahead of it.
- Routing keeps older urls working.
- Builds publish sha artifacts.

### Upgrading

- Migration `0002_moderation.sql` adds a `whitelisted` flag to relays and the moderation queue's tables. It rewrites no existing table.
- Events and uploads stored before the upgrade aren't queued: they show in All but not in Unmoderated.

## v0.3.0 — 2026-11-04

### Added

- Caravel serves the relays itself, on a shared Postgres event store with zooid's policy chain, replacing the zooid client.
- Relay membership, NIP-86 management and NIP-29 rooms run from tables, and each relay publishes its state as events it signs.
- Media, push, calls, notifications, moderation and event transfer are served by caravel, with usage metered locally.
- Paid relay memberships sold through Stripe Connect, with invites bound at join, a sweep that renews, lapses and releases them, and a member API.
- Tenant, admin and member portal web apps embedded in one binary that routes every request by its host, shipped as a single-binary image.
- Relay management from the tenant dashboard over NIP-86, NIP-43 and NIP-29: members, roles, invites, staff, rooms with per-kind permissions, reports, content and bans.
- Delete Tenant, Delete Relay (freeing its subdomain) and Erase Relay.
- NIP-45 counts, filtered by the same visibility rule as subscriptions.
- Paged admin lists of tenants, relays and invoices.

### Changed

- The backend is a layered Cargo workspace: util, the relays, billing and operations domain crates, core, the api, relay and worker services, and the app.
- API requests authenticate with session bearer tokens instead of per-request NIP-98 signatures, and the API is served at `/api` on the platform's host.
- nostr-sdk and nwc are replaced by coracle-lib and coracle-kinds, behind caravel's own relay client.
- The web apps build with pnpm on Node 26.
- Relays' media is kept in S3 only.
- Members are charged only for a price the tenant can collect, and a tenant only once its earlier payments are known unpaid.

### Fixed

- Billing and membership races, renewals counted before Stripe collected, churned tenants restored by a payment method, custom domain takeovers and unguarded dashboard reads.
- Room events with a missing or empty room id are refused, live and on import.
- A management grant, an invite's checkout and every other add take a seat on the plan.

## v0.2.0 — 2026-10-15

### Added

- Custom domains, host redirects and multiple relay domains.
- Public read and write settings, and a setting that lets members invite others.
- A moderation queue, with ban, unban and purge.
- Relay data import and export in the hosting panel.
- Usage in the billing model, and comp as a payment method for server admins.
- A customizable logo, a license, and a contact option on the pricing page.

### Changed

- Relays owned by server admins are left out of moderation, and control events are filtered from the moderation queue.
- Pull requests run the backend and frontend checks.

### Fixed

- Nostr Wallet Connect race conditions, invoice reconciliation and the sync of imported relays.

## v0.1.0 — 2026-06-03

The first release: tenants create relays on zooid, choose plans and pay invoices by card through Stripe or by Lightning, with draft invoices, dunning, an activity log and billing notifications sent as NIP-17 messages.
