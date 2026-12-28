import { createServer } from "node:http";
import { pathToFileURL } from "node:url";
import { MarketError, openLedger, steamAccount } from "./ledger.mjs";

export const STEAM_TICKET_IDENTITY = "gem-dungeon-ether-market";
const STEAM_AUTH = "https://partner.steam-api.com/ISteamUserAuth/AuthenticateUserTicket/v1/";
const TICKET = /^(?:[0-9a-fA-F]{2}){1,4096}$/;
const MAX_BODY = 9 * 1024;

/** Authenticate the account that presented the ticket, including when a license is borrowed. */
export function steamVerifier({ appId, publisherKey, request = globalThis.fetch }) {
    if (!/^[1-9][0-9]{0,9}$/.test(appId ?? "") || !publisherKey) {
        throw new Error("Steam app ID and publisher key are required");
    }
    return async (ticket) => {
        const url = new URL(STEAM_AUTH);
        url.search = new URLSearchParams({ key: publisherKey, appid: appId, ticket, identity: STEAM_TICKET_IDENTITY });
        let body;
        try {
            const upstream = await request(url, { redirect: "error", signal: AbortSignal.timeout(6000) });
            if (!upstream.ok) throw new Error();
            body = await upstream.json();
        } catch {
            // Do not surface the fetch exception. It may contain the ticket or key.
            throw new MarketError("steam_unavailable", 503);
        }
        const answer = body?.response?.params;
        if (answer?.result !== "OK") return null;
        try {
            return steamAccount(answer.steamid);
        } catch {
            return null;
        }
    };
}

async function json(req) {
    if (req.headers["content-type"]?.split(";", 1)[0].trim().toLowerCase() !== "application/json") {
        throw new MarketError("json_required", 415);
    }
    const chunks = [];
    let size = 0;
    for await (const chunk of req.iterator({ destroyOnReturn: false })) {
        size += chunk.length;
        if (size > MAX_BODY) {
            req.resume();
            throw new MarketError("request_too_large", 413);
        }
        chunks.push(chunk);
    }
    try {
        return JSON.parse(Buffer.concat(chunks).toString("utf8"));
    } catch {
        throw new MarketError("invalid_json");
    }
}

function cursor(params) {
    const after = params.get("after") ?? "0";
    if (!/^[0-9]{1,16}$/.test(after) || !Number.isSafeInteger(Number(after))) {
        throw new MarketError("invalid_cursor");
    }
    return Number(after);
}

function reply(res, status, body) {
    res.writeHead(status, { "content-type": "application/json", "cache-control": "no-store" });
    res.end(JSON.stringify(body));
}

/** The public API has no path to issuance and never trusts an account named by the player. */
export function marketServer(ledger, verifyTicket) {
    return createServer({ requestTimeout: 10000, headersTimeout: 5000, maxHeaderSize: 4096 }, async (req, res) => {
        try {
            const { pathname, searchParams } = new URL(req.url, "http://localhost");
            if (req.method === "POST" && pathname === "/v1/session") {
                const body = await json(req);
                if (!body || Object.keys(body).length !== 1 || typeof body.ticket !== "string" || !TICKET.test(body.ticket)) {
                    throw new MarketError("invalid_ticket");
                }
                const ticket = body.ticket.toLowerCase();
                const verified = await verifyTicket(ticket);
                if (!verified) throw new MarketError("ticket_refused", 401);
                return reply(res, 200, ledger.session(verified, ticket));
            }
            const account = ledger.authenticate(/^Bearer ([A-Za-z0-9_-]+)$/.exec(req.headers.authorization ?? "")?.[1]);
            if (!account) throw new MarketError("session_required", 401);
            if (req.method === "GET" && pathname === "/v1/orders") return reply(res, 200, ledger.orders(account, cursor(searchParams)));
            if (req.method === "GET" && pathname === "/v1/wallet") return reply(res, 200, ledger.wallet(account, cursor(searchParams)));
            if (req.method === "POST" && pathname === "/v1/commands") return reply(res, 200, ledger.command(account, await json(req)));
            throw new MarketError("route_unknown", 404);
        } catch (error) {
            if (error instanceof MarketError) return reply(res, error.status, { error: error.code });
            console.error("Market request failed");
            return reply(res, 503, { error: "market_unavailable" });
        }
    });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
    const { GEM_MARKET_DB, GEM_STEAM_APP_ID, GEM_STEAM_PUBLISHER_KEY, GEM_MARKET_PORT = "8788" } = process.env;
    if (!GEM_MARKET_DB) throw new Error("GEM_MARKET_DB is required");
    const verify = steamVerifier({ appId: GEM_STEAM_APP_ID, publisherKey: GEM_STEAM_PUBLISHER_KEY });
    const ledger = openLedger(GEM_MARKET_DB);
    const server = marketServer(ledger, verify);
    const port = Number(GEM_MARKET_PORT);
    if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error("Invalid GEM_MARKET_PORT");
    server.listen(port, "127.0.0.1", () => console.log(`Market listening on 127.0.0.1:${port}`));
}
