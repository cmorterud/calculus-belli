// What players are told when Cloudflare refuses to run a Durable Object because the account has used up
// what its plan allows: on the free plan, so much a day, until midnight UTC (README.md, "How many
// players it can take"). The site's files are still served then, and matches against the AI still work.

/** Cloudflare has no code for this, only what the error says. */
const OVER_FREE = /free (tier|plan)|daily .*limit/i;
const OVER_BUDGET = /spending (cap|limit)/i;

/** What to tell players about an error, or null when it is anything else. */
export function fullMessage(error: unknown, now = new Date()): string | null {
  const said = String((error as Error | null)?.message ?? error);
  const still = "You can still play against the AI";
  if (OVER_BUDGET.test(said)) return `online play is closed for now. ${still}`;
  if (!OVER_FREE.test(said)) return null;
  const minutes = 24 * 60 - now.getUTCHours() * 60 - now.getUTCMinutes();
  const wait = minutes > 90 ? `about ${Math.round(minutes / 60)} hours` : minutes > 45 ? "about an hour" : `${minutes} minutes`;
  return `online play is full for today, and opens again in ${wait}. ${still}`;
}

/** The answer to a request that failed so. A game or a page that opens a WebSocket never sees the
 *  status, so it is told on one. */
export function fullAnswer(request: Request, message: string, headers: Record<string, string>): Response {
  if (request.headers.get("upgrade")?.toLowerCase() !== "websocket") return Response.json({ error: message, full: true }, { status: 503, headers });
  const [client, server] = Object.values(new WebSocketPair());
  server.accept();
  const quick = new URL(request.url).pathname === "/api/quick";
  server.send(JSON.stringify(quick ? { t: "stopped", why: "error", message: `${message[0].toUpperCase()}${message.slice(1)}.` } : { t: "error", message }));
  server.close(4005, "full");
  return new Response(null, { status: 101, webSocket: client });
}
