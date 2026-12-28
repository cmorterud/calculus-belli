// What a browser is told about the pages the Worker writes: the same as assets/web/_headers says of
// the website's files, which Cloudflare does not apply to a Worker's answers. A test compares them.

/** Only the site's own scripts and the two visitor counters run, only the site and they are
 *  connected to, and no other site can show a page of this one in a frame. */
export const SECURITY_HEADERS = {
  "content-security-policy": [
    "default-src 'self'",
    "script-src 'self' https://calculusbelli.com 'unsafe-inline' 'wasm-unsafe-eval' https://gc.zgo.at https://static.cloudflareinsights.com",
    "worker-src 'self' blob:",
    "connect-src 'self' https://calculusbelli.com wss://calculusbelli.com https://calculusbelli.goatcounter.com https://cloudflareinsights.com",
    "img-src 'self' data: blob: https://calculusbelli.goatcounter.com",
    "style-src 'self' 'unsafe-inline'",
    "object-src 'none'",
    "base-uri 'self'",
    "form-action 'self'",
    "frame-ancestors 'self'",
  ].join("; "),
  "x-content-type-options": "nosniff",
};
