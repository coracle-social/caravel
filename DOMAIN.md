# Domain

Caravel's domain language. The code is organized around this vocabulary first; imports, the call graph and the crate layout follow it.

## Actors

A **tenant** is a person or organization, identified by a nostr pubkey. A tenant has a single billing cycle, to which usage, invoices and payouts accrue.

An **admin** is someone authorized to manage the entire list of tenants.

A **member** is a member of a tenant's relay.

## Layers

**Interfaces** are the frontends that certain types of users use to access the app.

**Services** are the entry points into the application. They are a thin layer concerned with routing, scheduling and resource management.

**The core** sits between services and domain. It is an adapter layer that translates business logic from service terms to domain terms.

**Domain modules** are well-demarcated areas of responsibility. A module provides the models, utilities, queries and commands that cover its area. Modules are directories; a crate groups related modules.

**Database, config and other utilities** sit at the bottom.

## Interfaces

- **Admin app** — the web frontend for admins, in `web/src/admin`.
- **Tenant app** — the web frontend for tenants, in `web/src/tenant`.
- **Portal** — the web frontend for members, in `web/src/portal`.

## Services

- **API** (`crates/services/api`) — serves tenant, admin and member use cases.
- **Relay** (`crates/services/relay`) — an instance of a relay, actively managing websocket traffic.
- **Worker** (`crates/services/worker`) — operates in the background to manage async tasks.

## Domain modules

### Billing

Billing (`crates/domain/billing`) is concerned with tenants and relays as billable entities, and with the services being billed for: relays and their settings, memberships, and so on.

- **Tenants** — invoices, plans, usage, payouts. Priced activity becomes line items on the tenant's **draft**. Billing claims the draft's items onto an **invoice** for a fixed amount once they come to more than $1, but only while none of the tenant's invoices is open, so charges made meanwhile wait on the draft. A **payment** is an attempt to pay an open invoice: a Lightning invoice, a Checkout page or a card charge.
- **Relays** — relay settings, relay activity, member billing, custom domains.

The tenant and relay rows live here, so billing owns the model of a relay. What the relay itself does with one belongs to Relays.

### Relays

Relays (`crates/domain/relays`) is the relay itself. It knows nothing about billing or the layers above it; its concern is correctly implementing a nostr relay that fits our use case.

- **Profiles** — NIP-11 documents.
- **Access** — bans, members, roles, claims.
- **Management** — NIP-86 methods.
- **Rooms** — room-level bans, membership, metadata.
- **Media** — blossom file storage.
- **Events** — nostr event storage.
- **Select** — `SELECT` queries, which group and aggregate events with JMESPath expressions.
- **Calls** — LiveKit calls.
- **Transfer** — imports and exports.
- **Notify** — messages the relay sends members over their connections.
- **Policy** — the complex read/write controls, kept in a module of their own.

Where the relay needs something only its billable row knows, the row states it: `Relay::snapshot` gives the policy snapshot, `Relay::info` the NIP-11 document.

### Operations

Operations (`crates/domain/operations`) is what the platform's operators need to run it.

- **Moderation** — the feed of events and uploads stored on every relay, admins' own included. Each item joins the **queue** as it arrives, and waits there until any admin reviews it; Unmoderated lists the queue and All lists everything, queued or not. Relays admins trust go on the whitelist: what they store skips the queue, and Unmoderated hides what they queued before, until they leave it, while All still shows their items. An item is legible when a person can read it on a card; the moderation rules decide which events are. Admins see each run of illegible events as one digest, and reviewing a digest reviews every event it covers.
- **Sessions** — web sessions for tenants and admins.
- **Stats** — figures on how each relay is used, for admins' overview: members, storage, newest event and events per day.

## Dependencies

The domain crates depend only on the bottom layer. Billing may depend on Relays, and Operations on both. The core depends on the domain, services depend on the core, and only the app wires them together.
