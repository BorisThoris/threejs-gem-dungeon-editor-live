import assert from "node:assert/strict";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import test from "node:test";
import { isMainThread, parentPort, Worker, workerData } from "node:worker_threads";
import { openLedger } from "./ledger.mjs";
import { marketServer, STEAM_TICKET_IDENTITY, steamVerifier } from "./server.mjs";

const SELLER = "76561198000000001";
const BUYER = "76561198000000002";
const OTHER = "76561198000000003";
const stack = (material, grains) => ({ material, grains });

function fixture(t) {
    const dir = mkdtempSync(join(tmpdir(), "gem-market-test-"));
    writeFileSync(join(dir, "SAFE_TO_DELETE"), new Date().toISOString().slice(0, 10) +
        " gem-dungeon market test ledger keep-until=none\n");
    const path = join(dir, "test.sqlite");
    const ledger = openLedger(path);
    t.after(() => {
        ledger.close();
        rmSync(dir, { recursive: true, force: true });
    });
    return { ledger, path };
}

function offer(ledger, account, requestId, give, want, kind = "consignment") {
    return ledger.command(account, { requestId, op: "post", kind, give, want }).order;
}

function answer(op, requestId, order) {
    return { requestId, op, orderId: order.id, terms: order.terms };
}

function inventory(ledger, account, material) {
    return ledger.wallet(account).balances[material] ?? 0;
}

function conservation(path) {
    const db = new DatabaseSync(path, { readOnly: true });
    try {
        return Object.fromEntries(db.prepare(`SELECT material, sum(grains) AS total FROM (
            SELECT material, grains FROM pouch
            UNION ALL SELECT give_material, give_grains FROM orders WHERE state = 'open'
            UNION ALL SELECT material, grains FROM deliveries WHERE collected_by IS NULL
        ) GROUP BY material ORDER BY material`).all().map(({ material, total }) => [material, total]));
    } finally {
        db.close();
    }
}

if (!isMainThread) {
    const { path, gate, account, order } = workerData;
    const ledger = openLedger(path);
    const barrier = new Int32Array(gate);
    parentPort.postMessage("ready");
    Atomics.wait(barrier, 0, 0, 5000);
    try {
        parentPort.postMessage({ account, receipt: ledger.command(account, answer("claim", "same-order", order)) });
    } catch (error) {
        parentPort.postMessage({ account, error: error.code ?? error.message });
    } finally {
        ledger.close();
    }
} else {
    test("two independent writers can settle a consignment only once", async (t) => {
        const { ledger, path } = fixture(t);
        ledger.issue(SELLER, "seed-wood", stack("wood", 70));
        ledger.issue(BUYER, "seed-bone", stack("bone", 80));
        ledger.issue(OTHER, "seed-bone", stack("bone", 80));
        const expected = conservation(path);
        const order = offer(ledger, SELLER, "first", stack("wood", 20), stack("bone", 12));
        const gate = new SharedArrayBuffer(4);
        let ready = 0;
        const settlements = [BUYER, OTHER].map((account) => new Promise((resolve, reject) => {
            const worker = new Worker(new URL(import.meta.url), { workerData: { path, gate, account, order } });
            worker.on("error", reject);
            worker.on("exit", (code) => { if (code !== 0) reject(new Error(`writer exited ${code}`)); });
            worker.on("message", (result) => {
                if (result !== "ready") return resolve(result);
                ready++;
                if (ready !== 2) return;
                Atomics.store(new Int32Array(gate), 0, 1);
                Atomics.notify(new Int32Array(gate), 0);
            });
        }));
        const results = await Promise.all(settlements);
        const winner = results.find((result) => result.receipt);
        const slower = results.find((result) => !result.receipt);
        assert.ok(winner, JSON.stringify(results));
        assert.equal(slower?.error, "order_closed", JSON.stringify(results));
        assert.equal(inventory(ledger, winner.account, "bone"), 68);
        assert.equal(inventory(ledger, slower.account, "bone"), 80);
        assert.equal(ledger.wallet(SELLER).deliveries.length, 1);
        assert.equal(ledger.wallet(winner.account).deliveries.length, 1);
        assert.equal(ledger.wallet(slower.account).deliveries.length, 0);
        assert.deepEqual(ledger.command(winner.account, answer("claim", "same-order", order)), winner.receipt);
        assert.deepEqual(conservation(path), expected);
    });

    test("wanted terms are binding and only their owner can revoke them for a refund", (t) => {
        const { ledger, path } = fixture(t);
        ledger.issue(SELLER, "seed-wood", stack("wood", 35));
        ledger.issue(BUYER, "seed-bone", stack("bone", 25));
        const expected = conservation(path);
        const order = offer(ledger, SELLER, "wanted-1", stack("wood", 9), stack("bone", 7), "wanted");
        const changed = { ...order, terms: { ...order.terms, want: stack("bone", 1) } };
        assert.throws(() => ledger.command(BUYER, answer("claim", "seen-old", changed)), { code: "order_terms_changed" });
        assert.throws(() => ledger.command(BUYER, answer("claim", "seen-old", order)), { code: "request_terms_changed" });
        assert.throws(() => ledger.command(BUYER, answer("revoke", "steal", order)), { code: "order_not_yours" });
        const receipt = ledger.command(SELLER, answer("revoke", "revoke-1", order));
        assert.deepEqual(ledger.command(SELLER, answer("revoke", "revoke-1", order)), receipt);
        assert.throws(() => ledger.command(BUYER, answer("claim", "late", order)), { code: "order_closed" });
        assert.equal(ledger.wallet(SELLER).deliveries[0].reason, "refund");
        ledger.command(SELLER, { op: "collect", requestId: "refund-1", deliveryId: receipt.deliveryId });
        assert.equal(inventory(ledger, SELLER, "wood"), 35);
        const fresh = offer(ledger, SELLER, "wrapped-wanted", stack("wood", 6), stack("bone", 5), "wanted");
        const filled = ledger.command(BUYER, answer("claim", "fill-fresh", fresh));
        ledger.command(BUYER, { op: "collect", requestId: "collect-wanted", deliveryId: filled.deliveryId });
        assert.equal(inventory(ledger, BUYER, "wood"), 6);
        assert.equal(inventory(ledger, BUYER, "bone"), 20);
        assert.equal(ledger.wallet(SELLER).deliveries[0].reason, "proceeds");
        assert.deepEqual(conservation(path), expected);
    });

    test("a full pouch leaves the delivery, and reconnecting after a lost reply only collects once", (t) => {
        const { ledger, path } = fixture(t);
        ledger.issue(SELLER, "seed-wood", stack("wood", 60));
        ledger.issue(BUYER, "seed-wood", stack("wood", 600));
        ledger.issue(BUYER, "seed-bone", stack("bone", 30));
        const expected = conservation(path);
        const order = offer(ledger, SELLER, "first", stack("wood", 10), stack("bone", 7));
        const bought = ledger.command(BUYER, answer("claim", "bought", order));
        const collect = { op: "collect", requestId: "my-parcel", deliveryId: bought.deliveryId };
        assert.throws(() => ledger.command(OTHER, collect), { code: "delivery_unknown" });
        assert.throws(() => ledger.command(BUYER, collect), { code: "pouch_full" });
        assert.equal(ledger.wallet(BUYER).deliveries[0].id, bought.deliveryId);
        assert.equal(inventory(ledger, BUYER, "wood"), 600);
        offer(ledger, BUYER, "make-room", stack("wood", 20), stack("iron", 3));
        const lostReply = ledger.command(BUYER, collect);
        const reconnected = openLedger(path);
        try {
            assert.deepEqual(reconnected.command(BUYER, collect), lostReply);
            assert.throws(() => reconnected.command(BUYER, { ...collect, requestId: "twice" }), { code: "already_collected" });
            assert.equal(inventory(reconnected, BUYER, "wood"), 590);
            assert.equal(reconnected.wallet(BUYER).deliveries.length, 0);
        } finally {
            reconnected.close();
        }
        assert.deepEqual(conservation(path), expected);
    });

    test("the HTTP pool is shared and each account is set by the Steam verifier", async (t) => {
        const { ledger } = fixture(t);
        const tickets = { a1: SELLER, a2: BUYER };
        const server = marketServer(ledger, async (ticket) => tickets[ticket] ?? null);
        await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
        t.after(() => new Promise((resolve) => server.close(resolve)));
        const at = `http://127.0.0.1:${server.address().port}`;
        const request = async (path, body, token) => {
            const headers = token ? { authorization: `Bearer ${token}` } : {};
            if (body !== undefined) headers["content-type"] = "application/json";
            const res = await fetch(at + path, { method: body === undefined ? "GET" : "POST", headers, body: JSON.stringify(body) });
            return { status: res.status, body: await res.json() };
        };
        assert.equal((await request("/v1/wallet")).status, 401);
        assert.equal((await request("/v1/session", { ticket: "ff" })).status, 401);
        const seller = (await request("/v1/session", { ticket: "A1" })).body;
        const buyer = (await request("/v1/session", { ticket: "a2" })).body;
        assert.equal(seller.account, SELLER);
        assert.deepEqual(await request("/v1/session", { ticket: "a1" }), { status: 401, body: { error: "ticket_already_exchanged" } });
        assert.equal((await request("/v1/issue", { account: BUYER, material: "wood", grains: 100 }, buyer.token)).status, 404);
        assert.deepEqual((await request("/v1/wallet", undefined, buyer.token)).body.balances, {});
        const issue = ledger.issue(SELLER, "trusted-wood", stack("wood", 20));
        assert.deepEqual(ledger.issue(SELLER, "trusted-wood", stack("wood", 20)), issue);
        assert.throws(() => ledger.issue(SELLER, "trusted-wood", stack("wood", 40)), { code: "request_terms_changed" });
        const list = { requestId: "post", op: "post", kind: "consignment", give: stack("wood", 9), want: stack("bone", 4) };
        assert.equal((await request("/v1/commands", { ...list, account: SELLER }, buyer.token)).status, 400);
        assert.equal((await request("/v1/commands", list, buyer.token)).body.error, "insufficient_material");
        const posted = await request("/v1/commands", list, seller.token);
        assert.equal(posted.status, 200);
        const sees = async (room, token) => (await request(`/v1/orders?room=${room}`, undefined, token)).body.orders;
        assert.deepEqual(await sees("courtyard", seller.token), [{ ...posted.body.order, mine: true }]);
        assert.deepEqual(await sees("cellar", buyer.token), [{ ...posted.body.order, mine: false }]);
    });

    test("the publisher endpoint uses the game identity and the player's Steam ID", async () => {
        const verified = steamVerifier({ appId: "41", publisherKey: "test-secret", request: async (url, opts) => {
            assert.equal(url.origin + url.pathname, "https://partner.steam-api.com/ISteamUserAuth/AuthenticateUserTicket/v1/");
            assert.equal(url.searchParams.get("appid"), "41");
            assert.equal(url.searchParams.get("identity"), STEAM_TICKET_IDENTITY);
            assert.equal(url.searchParams.get("ticket"), "a1");
            assert.equal(opts.redirect, "error");
            return Response.json({ response: { params: { result: "OK", steamid: BUYER, ownersteamid: SELLER } } });
        } });
        assert.equal(await verified("a1"), BUYER);
        const unavailable = steamVerifier({ appId: "41", publisherKey: "test-secret", request: () => { throw new Error("sensitive failed URL"); } });
        await assert.rejects(() => unavailable("a1"), { message: "steam_unavailable" });
    });
}
