import { createHash, randomBytes, randomUUID } from "node:crypto";
import { readFileSync } from "node:fs";
import { DatabaseSync } from "node:sqlite";

const SCHEMA = readFileSync(new URL("./schema.sql", import.meta.url), "utf8");
const MATERIALS = new Set(["bone", "cloth", "iron", "stone", "wood"]);
const CAPACITY = 600;
const MAX_OPEN_ORDERS = 12;
const PAGE = 50;
const SESSION_MS = 15 * 60 * 1000;
const UUID = /^[a-f0-9]{8}(?:-[a-f0-9]{4}){3}-[a-f0-9]{12}$/;
const REQUEST_ID = /^[a-zA-Z0-9_-]{1,80}$/;
const TOKEN = /^[a-zA-Z0-9_-]{43}$/;

export class MarketError extends Error {
    constructor(code, status = 400) {
        super(code);
        this.code = code;
        this.status = status;
    }
}

function need(ok, code, status) {
    if (!ok) throw new MarketError(code, status);
}

export function steamAccount(value) {
    need(typeof value === "string" && /^[1-9][0-9]{0,19}$/.test(value), "invalid_account");
    need(BigInt(value) <= 18446744073709551615n, "invalid_account");
    return value;
}

function fields(value, ...keys) {
    need(value && typeof value === "object" && !Array.isArray(value) &&
        Object.keys(value).length === keys.length && keys.every((key) => Object.hasOwn(value, key)), "invalid_fields");
}

function id(value, pattern) {
    need(typeof value === "string" && pattern.test(value), "invalid_id");
    return value;
}

function stack(value) {
    fields(value, "material", "grains");
    const { material, grains } = value;
    need(MATERIALS.has(material) && Number.isSafeInteger(grains) && grains >= 1 && grains <= CAPACITY, "invalid_stack");
    return { material, grains };
}

function terms(version, kind, give, want) {
    need(Number.isSafeInteger(version) && version > 0, "invalid_version");
    need(kind === "consignment" || kind === "wanted", "invalid_order_kind");
    give = stack(give);
    want = stack(want);
    need(give.material !== want.material, "same_material");
    return { version, kind, give, want };
}

function normalize(command) {
    const { op } = command ?? {};
    if (op === "post") {
        fields(command, "requestId", "op", "kind", "give", "want");
        return { op, terms: terms(1, command.kind, command.give, command.want) };
    }
    if (op === "claim" || op === "revoke") {
        fields(command, "requestId", "op", "orderId", "terms");
        fields(command.terms, "version", "kind", "give", "want");
        const { version, kind, give, want } = command.terms;
        return { op, orderId: id(command.orderId, UUID), terms: terms(version, kind, give, want) };
    }
    if (op === "collect") {
        fields(command, "requestId", "op", "deliveryId");
        return { op, deliveryId: id(command.deliveryId, UUID) };
    }
    throw new MarketError("unknown_operation");
}

function orderView(row) {
    return {
        id: row.id,
        terms: terms(1, row.kind, { material: row.give_material, grains: row.give_grains },
            { material: row.want_material, grains: row.want_grains }),
    };
}

function page(rows, key, read) {
    const shown = rows.slice(0, PAGE);
    return { [key]: shown.map(read), nextAfter: rows.length > PAGE ? shown.at(-1).position : null };
}

function digest(token) {
    return createHash("sha256").update(token).digest("hex");
}

/** Persistent, synchronous ledger. Callers must get the account from a verified server session. */
export function openLedger(path, { now = Date.now } = {}) {
    const db = new DatabaseSync(path);
    db.exec("PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL;");
    db.exec(SCHEMA);
    const statements = new Map();
    function sql(query) {
        if (!statements.has(query)) statements.set(query, db.prepare(query));
        return statements.get(query);
    }
    function transaction(work, begin = "BEGIN IMMEDIATE") {
        db.exec(begin);
        try {
            const result = work();
            db.exec("COMMIT");
            return result;
        } catch (error) {
            db.exec("ROLLBACK");
            throw error;
        }
    }

    // Bind even a refused request to its exact terms. A blocked request can try again with those terms.
    // The operation ID and committed response are also the audit trail for an acknowledged or lost reply.
    function perform(actor, requestId, command, apply) {
        id(requestId, REQUEST_ID);
        const written = JSON.stringify(command);
        const result = transaction(() => {
            const earlier = sql("SELECT * FROM operations WHERE actor = ? AND request_id = ?").get(actor, requestId);
            if (earlier) {
                need(earlier.terms === written, "request_terms_changed", 409);
                if (earlier.response !== null) return { response: JSON.parse(earlier.response) };
            }
            const transactionId = earlier?.id ?? randomUUID();
            if (!earlier) sql("INSERT INTO operations (id, actor, request_id, terms) VALUES (?, ?, ?, ?)").run(transactionId, actor, requestId, written);
            db.exec("SAVEPOINT change");
            try {
                const response = { transactionId, ...apply(transactionId) };
                sql("UPDATE operations SET response = ?, committed_at = ? WHERE id = ?").run(JSON.stringify(response), now(), transactionId);
                db.exec("RELEASE change");
                return { response };
            } catch (error) {
                if (!(error instanceof MarketError)) throw error;
                db.exec("ROLLBACK TO change; RELEASE change");
                return { error };
            }
        });
        if (result.error) throw result.error;
        return result.response;
    }

    function addToPouch(account, material, change) {
        const current = sql("SELECT grains FROM pouch WHERE account = ? AND material = ?").get(account, material)?.grains ?? 0;
        const next = current + change;
        need(next >= 0, "insufficient_material", 409);
        need(next <= CAPACITY, "pouch_full", 409);
        sql("INSERT INTO pouch (account, material, grains) VALUES (?, ?, ?) ON CONFLICT(account, material) DO UPDATE SET grains = excluded.grains")
            .run(account, material, next);
    }

    function deliver(transactionId, orderId, account, { material, grains }, reason) {
        const deliveryId = randomUUID();
        sql("INSERT INTO deliveries (id, order_id, operation_id, account, material, grains, reason) VALUES (?, ?, ?, ?, ?, ?, ?)")
            .run(deliveryId, orderId, transactionId, account, material, grains, reason);
        return deliveryId;
    }

    function command(account, body) {
        steamAccount(account);
        const request = normalize(body);
        return perform("player/" + account, body.requestId, request, (transactionId) => {
            if (request.op === "post") {
                const { kind, give, want } = request.terms;
                const open = sql("SELECT count(*) AS count FROM orders WHERE owner = ? AND state = 'open'").get(account).count;
                need(open < MAX_OPEN_ORDERS, "too_many_orders", 409);
                addToPouch(account, give.material, -give.grains);
                const orderId = randomUUID();
                sql("INSERT INTO orders (id, owner, kind, give_material, give_grains, want_material, want_grains, state) VALUES (?, ?, ?, ?, ?, ?, ?, 'open')")
                    .run(orderId, account, kind, give.material, give.grains, want.material, want.grains);
                return { order: { id: orderId, terms: request.terms } };
            }
            if (request.op === "collect") {
                const { deliveryId } = request;
                const row = sql("SELECT * FROM deliveries WHERE id = ? AND account = ?").get(deliveryId, account);
                need(row, "delivery_unknown", 404);
                need(row.collected_by === null, "already_collected", 409);
                addToPouch(account, row.material, row.grains);
                sql("UPDATE deliveries SET collected_by = ? WHERE id = ?").run(transactionId, deliveryId);
                return { deliveryId, material: row.material, grains: row.grains };
            }
            const { orderId } = request;
            const row = sql("SELECT * FROM orders WHERE id = ?").get(orderId);
            need(row, "order_unknown", 404);
            need(JSON.stringify(orderView(row).terms) === JSON.stringify(request.terms), "order_terms_changed", 409);
            need(row.state === "open", "order_closed", 409);
            const { give, want } = request.terms;
            if (request.op === "revoke") {
                need(row.owner === account, "order_not_yours", 403);
                sql("UPDATE orders SET state = 'revoked' WHERE id = ?").run(orderId);
                return { orderId, deliveryId: deliver(transactionId, orderId, account, give, "refund") };
            }
            need(row.owner !== account, "own_order", 409);
            addToPouch(account, want.material, -want.grains);
            sql("UPDATE orders SET state = 'filled' WHERE id = ?").run(orderId);
            deliver(transactionId, orderId, row.owner, want, "proceeds");
            return { orderId, deliveryId: deliver(transactionId, orderId, account, give, "purchase") };
        });
    }

    return {
        command,
        // Only trusted server code can grant material. No uploaded run or player request can call it.
        issue(account, issuanceId, materialStack) {
            steamAccount(account);
            const granted = stack(materialStack);
            return perform("issuer/" + account, issuanceId, { op: "issue", granted }, () => {
                addToPouch(account, granted.material, granted.grains);
                return { account, ...granted };
            });
        },
        orders(account, after = 0) {
            const rows = sql("SELECT * FROM orders WHERE state = 'open' AND position > ? ORDER BY position LIMIT ?").all(after, PAGE + 1);
            return page(rows, "orders", (row) => ({ ...orderView(row), mine: row.owner === account }));
        },
        wallet(account, after = 0) {
            return transaction(() => {
                const balances = Object.fromEntries(sql("SELECT material, grains FROM pouch WHERE account = ? AND grains > 0 ORDER BY material")
                    .all(account).map(({ material, grains }) => [material, grains]));
                const rows = sql("SELECT * FROM deliveries WHERE account = ? AND collected_by IS NULL AND position > ? ORDER BY position LIMIT ?")
                    .all(account, after, PAGE + 1);
                return { balances, ...page(rows, "deliveries", (row) => ({
                    id: row.id, orderId: row.order_id, material: row.material, grains: row.grains, reason: row.reason,
                })) };
            }, "BEGIN");
        },
        session(verifiedAccount, ticket) {
            steamAccount(verifiedAccount);
            const token = randomBytes(32).toString("base64url");
            const issued = now();
            const expiresAt = issued + SESSION_MS;
            transaction(() => {
                if (ticket !== undefined) {
                    const used = sql("INSERT OR IGNORE INTO exchanged_tickets (digest, consumed_at) VALUES (?, ?)").run(digest(ticket), issued);
                    need(used.changes === 1, "ticket_already_exchanged", 401);
                }
                sql("DELETE FROM sessions WHERE expires_at <= ?").run(issued);
                sql("INSERT INTO sessions (digest, account, expires_at) VALUES (?, ?, ?)").run(digest(token), verifiedAccount, expiresAt);
            });
            return { token, account: verifiedAccount, expiresAt };
        },
        authenticate(token) {
            if (typeof token !== "string" || !TOKEN.test(token)) return null;
            return sql("SELECT account FROM sessions WHERE digest = ? AND expires_at > ?").get(digest(token), now())?.account ?? null;
        },
        close() { db.close(); },
    };
}
