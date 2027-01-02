// Stands in for Google and Discord, so that signing in can be tested, and tried by hand, without an account at
// either or a secret of theirs. It asks who to be, and answers as they do, checking what they check.
//
// By hand, with the site built into ../dist and accounts on (docs/online-play.md):
//
//   node test/pretend-sign-in.mjs        # then open http://127.0.0.1:8787/ratings/

import { createServer } from "node:http";
import { createHash, randomUUID } from "node:crypto";
import { spawn } from "node:child_process";
import { pathToFileURL } from "node:url";

/** What the relay is given to sign people in through this. */
export const SECRETS = { GOOGLE_CLIENT_ID: "google-id", GOOGLE_CLIENT_SECRET: "google-secret", DISCORD_CLIENT_ID: "discord-id", DISCORD_CLIENT_SECRET: "discord-secret" };
const base64url = (text) => Buffer.from(text).toString("base64url");

/** Starts it, and returns its address and how to stop it. `bend` may change an ID token's claims. */
export async function pretend(port = 0, bend = (claims) => claims) {
  const codes = new Map();
  const server = createServer(async (request, response) => {
    const url = new URL(request.url, "http://127.0.0.1");
    const say = (status, body) => response.writeHead(status, { "content-type": "application/json" }).end(JSON.stringify(body));
    const [, host, ...path] = url.pathname.split("/");
    const google = ["accounts.google.com", "oauth2.googleapis.com"].includes(host);
    const [id, secret] = google ? [SECRETS.GOOGLE_CLIENT_ID, SECRETS.GOOGLE_CLIENT_SECRET] : [SECRETS.DISCORD_CLIENT_ID, SECRETS.DISCORD_CLIENT_SECRET];
    const where = `${host}/${path.join("/")}`;
    if (where === "accounts.google.com/o/oauth2/v2/auth" || where === "discord.com/oauth2/authorize") {
      const ask = Object.fromEntries(url.searchParams);
      if (ask.client_id !== id || ask.response_type !== "code" || ask.scope !== (google ? "openid" : "identify")) return say(400, { error: "invalid_request" });
      const who = ask.who;
      if (!who) {
        const hidden = Object.entries(ask).map(([name, value]) => `<input type="hidden" name="${name}" value="${value}">`).join("");
        return response.writeHead(200, { "content-type": "text/html" }).end(`<h1>A pretend ${google ? "Google" : "Discord"}</h1><form>${hidden}<label>Sign in as <input name="who" value="ann"></label> <button>Go on</button></form>`);
      }
      const code = randomUUID();
      codes.set(code, { ...ask, who });
      const back = new URL(ask.redirect_uri);
      back.searchParams.set("code", code);
      back.searchParams.set("state", ask.state);
      back.searchParams.set("iss", google ? "https://accounts.google.com" : "https://discord.com");
      return response.writeHead(302, { location: back.href }).end();
    }
    if (where === "oauth2.googleapis.com/token" || where === "discord.com/api/oauth2/token") {
      let text = "";
      for await (const part of request) text += part;
      const given = Object.fromEntries(new URLSearchParams(text));
      const asked = codes.get(given.code);
      codes.delete(given.code);
      const right = asked && given.grant_type === "authorization_code" && given.client_id === id && given.client_secret === secret && given.redirect_uri === asked.redirect_uri && createHash("sha256").update(given.code_verifier).digest("base64url") === asked.code_challenge;
      if (!right) return say(400, { error: "invalid_grant" });
      if (!google) return say(200, { access_token: `for ${asked.who}`, token_type: "Bearer" });
      const claims = bend({ iss: "https://accounts.google.com", aud: id, sub: asked.who, nonce: asked.nonce, exp: Math.floor(Date.now() / 1000) + 3600 });
      return say(200, { access_token: "x", id_token: `${base64url("{}")}.${base64url(JSON.stringify(claims))}.signature` });
    }
    if (where === "discord.com/api/users/@me") {
      const who = /^Bearer for (.+)$/.exec(request.headers.authorization ?? "")?.[1];
      return who ? say(200, { id: who, username: "typed by them" }) : say(401, {});
    }
    say(404, { where });
  });
  await new Promise((resolve) => server.listen(port, "127.0.0.1", resolve));
  return { at: `http://127.0.0.1:${server.address().port}`, stop: () => server.close() };
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const { at } = await pretend();
  const vars = { ACCOUNTS: "on", SITE_ORIGIN: "http://127.0.0.1:8787", SIGN_IN_AT: at, ...SECRETS };
  spawn("npx", ["wrangler", "dev", "--port", "8787", "--ip", "127.0.0.1", ...Object.entries(vars).flatMap(([name, value]) => ["--var", `${name}:${value}`])], { stdio: "inherit" }).on("exit", () => process.exit());
}
