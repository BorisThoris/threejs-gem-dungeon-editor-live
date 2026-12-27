# Ether consignment ledger

A server pouch holds the materials that can be traded. A delver can consign one material for another or post a wanted order with a fixed reward. Courtyards and pubs browse the same book. Posting moves the offered amount into escrow. Claiming moves both sides into the recipients’ deliveries in one transaction. Revoking restores the escrow as a refund delivery. The recipient collects a delivery when there is room in their server pouch.

The five materials are `bone`, `cloth`, `iron`, `stone` and `wood`. Each pouch holds up to 600 grains of each material, and each order has two distinct stacks of 1–600 grains. Each account can leave up to twelve orders open. There is one accepted claim per order. A listing is immutable. To change it, revoke it and post another.

## Run locally

```sh
node --test market/market.test.mjs
```

The suite uses Node 22’s built-in SQLite binding and temporary databases. It exercises competing writers on separate connections, stale terms, refund, full pouch, reconnect and lost reply, authenticated ownership, and a stand-in for the Steam publisher endpoint.

To run the HTTP adapter, put the app’s Steam ID, publisher key and a persistent SQLite path in the server’s environment as `GEM_STEAM_APP_ID`, `GEM_STEAM_PUBLISHER_KEY` and `GEM_MARKET_DB`. Run `node market/server.mjs`. The process binds to loopback at port 8788, or `GEM_MARKET_PORT`. For a public installation, terminate HTTPS before this listener, limit ticket exchanges and command rates, and back up the shared database with SQLite’s backup facilities. This repository does not configure or deploy that installation.

The game creates a Steam Web API ticket with identity `gem-dungeon-ether-market`. The HTTP service exchanges it at the publisher endpoint and takes the acting account from the validated `steamid`. Its opaque session token expires after 15 minutes. A ticket is exchanged once, so a client that lost the session response needs a new ticket. The service stores only digests of session tokens and exchanged tickets. [Valve authentication documentation](https://partner.steamgames.com/doc/features/auth) · [Publisher endpoint](https://partner.steamgames.com/doc/webapi/ISteamUserAuth)

## Closed-test setup

Build the Steam client with `GEM_MARKET_URL` set to the board's HTTPS origin. Use the same origin when packaging the build. Omit the variable to leave the public board unavailable. Friends can still use the local inn counter. The publisher key stays with the HTTP service.

Use the issuance method below to seed two signed-in test accounts with different materials. Post a consignment in one courtyard, claim it from another, then collect both deliveries. Close and reopen the game and check both balances. For a lost response while the game stays open, use **Check last request** to resend the exact command. On a fresh launch, refresh the board and check the pouch and deliveries before repeating a transaction.

## API

| Request | Successful response |
|---|---|
| `POST /v1/session` with `{ "ticket": "<hex>" }` | `{ token, account, expiresAt }`, with the account as a decimal string and expiration in Unix milliseconds |
| `GET /v1/orders?after=0` | `{ orders: [{ id, terms, mine }], nextAfter }` |
| `GET /v1/wallet?after=0` | `{ balances, deliveries: [{ id, orderId, material, grains, reason }], nextAfter }` |
| `POST /v1/commands` | The durable receipt for the command |

Send `Authorization: Bearer <token>` for all requests after session exchange. Pages have up to 50 entries. Continue with the numeric `nextAfter` until it is null. POST bodies use `application/json`. An error has a single `error` string. Order, delivery and transaction identifiers are UUID strings.

| Command | JSON fields in addition to `requestId` and `op` | Receipt fields in addition to `transactionId` |
|---|---|---|
| `post` | `kind` is `consignment` or `wanted`. `give` and `want` are each `{ material, grains }`. For wanted orders, `give` is the reward. | `order` containing `{ id, terms }` |
| `claim` | `orderId` and the complete displayed `terms` | `orderId`, `deliveryId` for the buyer |
| `revoke` | `orderId` and the complete displayed `terms` | `orderId`, `deliveryId` for the owner |
| `collect` | `deliveryId` | `deliveryId`, `material`, `grains` |

Terms have `{ version: 1, kind, give, want }`. Match the order ID and every term for a purchase or revoke. Keep each command’s request ID across retransmissions, including after reconnect. Request IDs accept 1–80 letters, digits, underscores or hyphens. Replaying a committed command with the same account and terms returns its original receipt. Changing a bound request ID’s operation or terms returns `request_terms_changed`. On `pouch_full` the delivery stays pending. The same collection request can succeed after room is available.

## Issuance and records

Trusted server code calls `openLedger(path).issue(verifiedSteamId, issuanceId, { material, grains })` with its own award identifier. This is the only entry for new tradeable material. The HTTP handler has no issuance action, and local saves, co-op spoils and uploaded inventory cannot credit the market. A future game-side award source must establish which rewards the server approves before calling issuance. Collecting credits the server pouch.

Every command binds its account and request ID to normalized terms. The SQLite `operations` table carries a stable transaction ID, intent and committed receipt, and `deliveries` links settlement and collection to those IDs. Refused operations have no committed receipt. SQLite serializes the write transaction over the pool, so balance, escrow, deliveries and receipt commit together. [SQLite transaction model](https://www.sqlite.org/lang_transaction.html)
