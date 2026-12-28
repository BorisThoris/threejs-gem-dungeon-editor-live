CREATE TABLE IF NOT EXISTS pouch (
    account TEXT NOT NULL,
    material TEXT NOT NULL,
    grains INTEGER NOT NULL CHECK (grains BETWEEN 0 AND 600),
    PRIMARY KEY (account, material)
) STRICT;

CREATE TABLE IF NOT EXISTS orders (
    position INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    owner TEXT NOT NULL,
    kind TEXT NOT NULL CHECK (kind IN ('consignment', 'wanted')),
    give_material TEXT NOT NULL,
    give_grains INTEGER NOT NULL CHECK (give_grains BETWEEN 1 AND 600),
    want_material TEXT NOT NULL,
    want_grains INTEGER NOT NULL CHECK (want_grains BETWEEN 1 AND 600),
    state TEXT NOT NULL CHECK (state IN ('open', 'filled', 'revoked')),
    CHECK (give_material <> want_material)
) STRICT;

CREATE INDEX IF NOT EXISTS open_orders ON orders(position) WHERE state = 'open';
CREATE INDEX IF NOT EXISTS owner_open_orders ON orders(owner) WHERE state = 'open';

CREATE TABLE IF NOT EXISTS operations (
    id TEXT PRIMARY KEY NOT NULL,
    actor TEXT NOT NULL,
    request_id TEXT NOT NULL,
    terms TEXT NOT NULL,
    response TEXT,
    committed_at INTEGER,
    UNIQUE (actor, request_id)
) STRICT;

CREATE TABLE IF NOT EXISTS deliveries (
    position INTEGER PRIMARY KEY,
    id TEXT NOT NULL UNIQUE,
    order_id TEXT NOT NULL REFERENCES orders(id),
    operation_id TEXT NOT NULL REFERENCES operations(id),
    account TEXT NOT NULL,
    material TEXT NOT NULL,
    grains INTEGER NOT NULL CHECK (grains BETWEEN 1 AND 600),
    reason TEXT NOT NULL CHECK (reason IN ('purchase', 'proceeds', 'refund')),
    collected_by TEXT REFERENCES operations(id),
    UNIQUE (order_id, reason)
) STRICT;

CREATE INDEX IF NOT EXISTS pending_deliveries ON deliveries(account, position) WHERE collected_by IS NULL;

CREATE TABLE IF NOT EXISTS sessions (
    digest TEXT PRIMARY KEY NOT NULL,
    account TEXT NOT NULL,
    expires_at INTEGER NOT NULL
) STRICT;

CREATE INDEX IF NOT EXISTS expiring_sessions ON sessions(expires_at);

CREATE TABLE IF NOT EXISTS exchanged_tickets (
    digest TEXT PRIMARY KEY NOT NULL,
    consumed_at INTEGER NOT NULL
) STRICT;
