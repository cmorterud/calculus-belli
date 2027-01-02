// Signing in, for players who want their matches and a rating kept, and what the site's page for it
// (assets/web/ratings.html) asks. Nobody needs an account to play. What an account holds is in src/players.ts.
//
// The switch is `on` under [accounts] in data/site.toml. While it is off the site has no
// accounts.json (examples/site.rs), and all of this answers that there are no accounts. Each way to sign in
// also needs its two secrets on the Worker (server/README.md), and is not offered without them.
//
//   GET  /api/account                     who is signed in, their rating and matches; or how to sign in
//   GET  /api/account?before=             only their matches from before that moment
//   GET  /api/account/data                all that is kept of them, as a file
//   GET  /api/account/sign-in/:with       to Google or Discord, which send the player back to
//   GET  /api/account/back/:with          this, which signs them in and goes to the page they came from
//   POST /api/account/rename              another name
//   POST /api/account/listed              { listed }  whether they are on the public list
//   POST /api/account/sign-out            { everywhere? }
//   POST /api/account/delete              the account and all that is kept of it
//   GET  /api/ratings                     the public list
//
// It is OAuth's authorization code flow. The browser keeps what ties the answer to the question
// (`state`, and PKCE's verifier) in a cookie for ten minutes, and after that only the session's token,
// in a cookie no script can read, which the browser does not send along from other sites.

import type { Env } from "./match";
import { LISTED_AFTER, PAGE, type Account } from "./players";

interface Provider {
  /** The Worker's settings that hold this site's ID and secret there. */
  id: "GOOGLE_CLIENT_ID" | "DISCORD_CLIENT_ID";
  secret: "GOOGLE_CLIENT_SECRET" | "DISCORD_CLIENT_SECRET";
  name: string;
  authorize: string;
  token: string;
  scope: string;
  /** Who it may say it is, in the answer's `iss` and in an ID token. */
  issuers: string[];
  /** The player's ID there, from what the token endpoint answered. */
  subject(answer: TokenAnswer, check: { id: string; nonce: string; at: (url: string) => string }): Promise<string | null>;
}

interface TokenAnswer {
  access_token?: unknown;
  id_token?: unknown;
}

// Only an ID is asked for: no email, name or picture.
const PROVIDERS: Record<string, Provider> = {
  google: {
    id: "GOOGLE_CLIENT_ID",
    secret: "GOOGLE_CLIENT_SECRET",
    name: "Google",
    authorize: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    scope: "openid",
    issuers: ["https://accounts.google.com", "accounts.google.com"],
    async subject({ id_token }, { id, nonce }) {
      // It came from Google itself, over TLS, in answer to our secret, so its signature has nothing to add.
      const claims = claimsOf(id_token);
      const ours = claims && this.issuers.includes(String(claims.iss)) && claims.aud === id && claims.nonce === nonce && Number(claims.exp) * 1000 > Date.now();
      return ours ? textOf(claims.sub) : null;
    },
  },
  discord: {
    id: "DISCORD_CLIENT_ID",
    secret: "DISCORD_CLIENT_SECRET",
    name: "Discord",
    authorize: "https://discord.com/oauth2/authorize",
    token: "https://discord.com/api/oauth2/token",
    scope: "identify",
    issuers: ["https://discord.com"],
    async subject({ access_token }, { at }) {
      const response = await fetch(at("https://discord.com/api/users/@me"), { headers: { authorization: `Bearer ${String(access_token)}` }, signal: AbortSignal.timeout(WAIT_MS) });
      if (!response.ok) return null;
      return textOf(((await response.json()) as { id?: unknown }).id);
    },
  },
};

const WAIT_MS = 10_000;
const SIGNING_IN_SECONDS = 600;
const SIGNED_IN_SECONDS = 90 * 86_400;
/** How long the edge keeps the public list. */
const LIST_SECONDS = 60;
/** Pages a sign-in may go back to. */
const BACK: Record<string, string> = { ratings: "/ratings/", quick: "/#quick" };

const textOf = (said: unknown) => (typeof said === "string" && said.length > 0 && said.length <= 255 ? said : null);

function claimsOf(token: unknown): Record<string, unknown> | null {
  try {
    const part = String(token).split(".")[1].replaceAll("-", "+").replaceAll("_", "/");
    return JSON.parse(new TextDecoder().decode(Uint8Array.from(atob(part), (letter) => letter.charCodeAt(0))));
  } catch {
    return null;
  }
}

const base64url = (bytes: Uint8Array) => btoa(String.fromCharCode(...bytes)).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
const random = () => base64url(crypto.getRandomValues(new Uint8Array(32)));
const sha256 = async (text: string) => base64url(new Uint8Array(await crypto.subtle.digest("SHA-256", new TextEncoder().encode(text))));

/** The site's own address. `wrangler dev` takes itself for the published site, so tests say what it is. */
const siteOf = (env: Env, url: URL) => env.SITE_ORIGIN ?? url.origin;

/** Whether one of the site's own pages sent this. (`wrangler dev` writes the published site's address over its own.) */
function fromHere(request: Request, url: URL, site: string): boolean {
  const from = request.headers.get("origin");
  return from === site || from === url.origin;
}

/** A browser takes a `__Host-` cookie only over HTTPS and only from this very site. Tests have no HTTPS. */
const cookieName = (site: string, name: string) => (site.startsWith("https:") ? `__Host-${name}` : name);

function cookie(site: string, name: string, value: string, seconds: number): string {
  return `${cookieName(site, name)}=${value}; Path=/; Max-Age=${seconds}; HttpOnly; SameSite=Lax${site.startsWith("https:") ? "; Secure" : ""}`;
}

function readCookie(request: Request, site: string, name: string): string | null {
  const wanted = `${cookieName(site, name)}=`;
  for (const each of (request.headers.get("cookie") ?? "").split(";")) if (each.trim().startsWith(wanted)) return each.trim().slice(wanted.length);
  return null;
}

/** The session's token, if the request has one that could be. */
function tokenOf(request: Request, site: string): string | null {
  const token = readCookie(request, site, "account");
  return token && /^[0-9a-f]{64}$/.test(token) ? token : null;
}

/** The site is published as one with this code, so once is enough. */
let on: boolean | null = null;

export async function accountsOn(env: Env, site: string): Promise<boolean> {
  if (env.ACCOUNTS) return env.ACCOUNTS === "on";
  return (on ??= (await env.ASSETS?.fetch(`${site}/accounts.json`).then((response) => response.ok, () => null)) ?? null) ?? false;
}

const players = (env: Env) => env.PLAYERS.get(env.PLAYERS.idFromName("players"));

/**
 * The same request with who is signed in, if anyone is, for the objects that hold a player's
 * WebSocket. Only the site's own pages may say who they are by their cookie, and nobody by writing
 * the header themselves.
 */
export async function withAccount(request: Request, env: Env): Promise<Request> {
  const headers = new Headers(request.headers);
  headers.delete(ACCOUNT_HEADER);
  const url = new URL(request.url);
  const site = siteOf(env, url);
  const token = tokenOf(request, site);
  if (token && fromHere(request, url, site) && (await accountsOn(env, site))) {
    // A match goes on without it, rather than not at all.
    const account = await players(env).who(token).catch(() => null);
    if (account) headers.set(ACCOUNT_HEADER, JSON.stringify(account));
  }
  return new Request(request, { headers });
}

const ACCOUNT_HEADER = "x-account";

/** Who `withAccount` found. */
export function accountOf(request: Request): Account | undefined {
  const said = request.headers.get(ACCOUNT_HEADER);
  return said ? (JSON.parse(said) as Account) : undefined;
}

/** An answer about one person, which nothing on the way may keep. */
function answer(body: unknown, status = 200, headers: [string, string][] = []): Response {
  return new Response(JSON.stringify(body), { status, headers: new Headers([["content-type", "application/json"], ["cache-control", "no-store"], ...headers]) });
}

function goTo(address: string, cookies: string[]): Response {
  return new Response(null, { status: 302, headers: new Headers([["location", address], ["cache-control", "no-store"], ["referrer-policy", "no-referrer"], ...cookies.map((each): [string, string] => ["set-cookie", each])]) });
}

export async function accountRoute(request: Request, url: URL, env: Env): Promise<Response> {
  const site = siteOf(env, url);
  if (!(await accountsOn(env, site))) return answer({ error: "there are no accounts" }, 404);
  const [, , , action, which] = url.pathname.split("/");
  if (request.method === "GET" && action === "sign-in") return signIn(url, env, site, which);
  if (request.method === "GET" && action === "back") return signedIn(request, url, env, site, which);

  const token = tokenOf(request, site);
  const signOut: [string, string] = ["set-cookie", cookie(site, "account", "", 0)];
  const stranger = () => answer({ signed_in: false, with: offered(env) }, 200, token ? [signOut] : []);
  if (request.method === "GET" && !action) {
    if (!token) return stranger();
    const before = Number(url.searchParams.get("before")) || Number.MAX_SAFE_INTEGER;
    const history = await players(env).history(token, before, PAGE);
    if (!history) return stranger();
    if (url.searchParams.has("before")) return answer({ matches: history, more: history.length === PAGE });
    // Stays signed in for as long again.
    return answer({ signed_in: true, ...(await players(env).profile(token)), matches: history, more: history.length === PAGE }, 200, [["set-cookie", cookie(site, "account", token, SIGNED_IN_SECONDS)]]);
  }
  if (!token) return answer({ error: "sign in first" }, 401);
  if (request.method === "GET" && action === "data") {
    const [profile, matches] = [await players(env).profile(token), await players(env).history(token, Number.MAX_SAFE_INTEGER, 1_000_000)];
    if (!profile) return answer({ error: "sign in first" }, 401);
    return answer({ ...profile, matches }, 200, [["content-disposition", 'attachment; filename="calculus-belli-account.json"']]);
  }
  if (request.method !== "POST") return answer({ error: "not found" }, 404);

  // Only from the site's own pages: a form on another site cannot rename or delete anyone.
  if (!fromHere(request, url, site)) return answer({ error: "only from this site" }, 403);
  const body = ((await request.json().catch(() => null)) ?? {}) as { listed?: unknown; everywhere?: unknown };
  switch (action) {
    case "rename": {
      const named = await players(env).rename(token);
      return named ? answer(named, "error" in named ? 429 : 200) : answer({ error: "sign in first" }, 401);
    }
    case "listed":
      if (typeof body.listed !== "boolean") return answer({ error: "listed is true or false" }, 400);
      return (await players(env).list(token, body.listed)) ? answer({ listed: body.listed }) : answer({ error: "sign in first" }, 401);
    case "sign-out":
      await players(env).signOut(token, body.everywhere === true);
      return answer({ signed_in: false }, 200, [signOut]);
    case "delete":
      return (await players(env).remove(token)) ? answer({ deleted: true }, 200, [signOut]) : answer({ error: "sign in first" }, 401);
  }
  return answer({ error: "not found" }, 404);
}

const offered = (env: Env) => Object.keys(PROVIDERS).filter((each) => env[PROVIDERS[each].id] && env[PROVIDERS[each].secret]);

const providerOf = (env: Env, which: string | undefined) => (which && offered(env).includes(which) ? PROVIDERS[which] : null);

/** A provider's address, or the one that stands in for it in tests. */
const standIn = (env: Env) => (address: string) => (env.SIGN_IN_AT ? `${env.SIGN_IN_AT}/${address.replace("https://", "")}` : address);

const returnTo = (site: string, which: string) => `${site}/api/account/back/${which}`;

async function signIn(url: URL, env: Env, site: string, which: string | undefined): Promise<Response> {
  const provider = providerOf(env, which);
  if (!provider) return goTo(`${site}/ratings/?problem=failed`, []);
  const [state, verifier] = [random(), random()];
  const from = url.searchParams.get("from") ?? "";
  const address = new URL(standIn(env)(provider.authorize));
  const ask = { client_id: env[provider.id]!, response_type: "code", redirect_uri: returnTo(site, which!), scope: provider.scope, state, code_challenge: await sha256(verifier), code_challenge_method: "S256", nonce: await sha256(state) };
  for (const [name, value] of Object.entries(ask)) address.searchParams.set(name, value);
  return goTo(address.href, [cookie(site, "signing-in", [which, state, verifier, Object.hasOwn(BACK, from) ? from : "ratings"].join("."), SIGNING_IN_SECONDS)]);
}

/** The player is back from Google or Discord, with a code that says who they are, or without. */
async function signedIn(request: Request, url: URL, env: Env, site: string, which: string | undefined): Promise<Response> {
  const over = cookie(site, "signing-in", "", 0);
  const problem = (what: "cancelled" | "failed" | "busy") => goTo(`${site}/ratings/?problem=${what}`, [over]);
  const [asked, state, verifier, from] = (readCookie(request, site, "signing-in") ?? "").split(".");
  const provider = providerOf(env, which);
  const given = (name: string) => url.searchParams.get(name);
  if (!provider || asked !== which || !state || given("state") !== state) return problem("failed");
  if (given("iss") && !provider.issuers.includes(given("iss")!)) return problem("failed");
  const code = given("code");
  if (!code) return problem(given("error") === "access_denied" ? "cancelled" : "failed");
  if (!(await players(env).mayTry(request.headers.get("cf-connecting-ip") ?? "local"))) return problem("busy");
  try {
    const at = standIn(env);
    const body = new URLSearchParams({ grant_type: "authorization_code", code, redirect_uri: returnTo(site, which!), client_id: env[provider.id]!, client_secret: env[provider.secret]!, code_verifier: verifier });
    const response = await fetch(at(provider.token), { method: "POST", body, headers: { accept: "application/json" }, signal: AbortSignal.timeout(WAIT_MS) });
    if (!response.ok) {
      // Says what is wrong with the setup, such as "invalid_client", and nothing about the player.
      console.error(`${provider.name} refused a sign-in: ${response.status} ${(await response.text()).slice(0, 300)}`);
      return problem("failed");
    }
    const subject = await provider.subject(await response.json(), { id: env[provider.id]!, nonce: await sha256(state), at });
    if (!subject) return problem("failed");
    const { token, made } = await players(env).signIn(which!, subject);
    const back = made ? `/ratings/?welcome=${from}` : BACK[from];
    return goTo(`${site}${back ?? BACK.ratings}`, [over, cookie(site, "account", token, SIGNED_IN_SECONDS)]);
  } catch (error) {
    console.error(`a sign-in with ${provider.name} failed`, error);
    return problem("failed");
  }
}

/** The public list, from the edge's cache while it is fresh. */
export async function ratingsRoute(url: URL, env: Env, ctx: ExecutionContext): Promise<Response> {
  const site = siteOf(env, url);
  if (!(await accountsOn(env, site))) return answer({ error: "there are no ratings" }, 404);
  const key = new Request(`${site}/api/ratings`);
  const cache = (caches as unknown as { default: Cache }).default;
  const hit = await cache.match(key);
  if (hit) return hit;
  const seconds = env.ACCOUNTS ? 1 : LIST_SECONDS;
  const response = Response.json({ players: await players(env).ranked(), after: LISTED_AFTER }, { headers: { "cache-control": `public, max-age=${seconds}` } });
  ctx.waitUntil(cache.put(key, response.clone()));
  return response;
}
