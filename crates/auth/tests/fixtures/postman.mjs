// Sends each request through postman-runtime as a black box, with every host pointing at a recording server
// on 127.0.0.1. That way any domain and port can be signed without calling the Internet.
//
// The clock is frozen, crypto.randomBytes returns fixed bytes and Math.random runs from a fixed number, so that
// running again gives the same old files.
// The ORACLE environment variable is a folder with node_modules containing postman-runtime 7.57.0.
import net from 'node:net';
import tls from 'node:tls';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
const FROZEN = Number(process.env.FROZEN ?? 1700000000000);
const RealDate = Date;
globalThis.Date = class extends RealDate { constructor(...a) { if (a.length) super(...a); else super(FROZEN); } static now() { return FROZEN; } };
const { createRequire } = await import('node:module');
const crypto = (await import('node:crypto')).default;
export const RANDOM = 'k3yb0ardc4tN0nce';
crypto.randomBytes = (n, done) => {
  const bytes = Buffer.from(RANDOM.repeat(Math.ceil(n / RANDOM.length)).slice(0, n));
  return done ? done(null, bytes) : bytes;
};
let seed;
Math.random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
const require = createRequire(process.env.ORACLE + '/package.json');
const runtime = require('postman-runtime');
const sdk = require('postman-collection');
let current = null;
const work = mkdtempSync(join(tmpdir(), 's1post-auth-'));
execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-keyout', join(work, 'key.pem'), '-out', join(work, 'cert.pem'), '-days', '2', '-subj', '/CN=test'], { stdio: 'ignore' });
const selfSigned = { key: readFileSync(join(work, 'key.pem')), cert: readFileSync(join(work, 'cert.pem')) };
rmSync(work, { recursive: true });
const tlsServer = tls.createServer({ key: selfSigned.key, cert: selfSigned.cert }, s => serve(s));
tlsServer.on('tlsClientError', () => {});
const server = net.createServer(sock => {
  sock.on('error', () => {});
  sock.once('data', first => {
    sock.pause(); sock.unshift(first);
    if (first[0] === 0x16) { tlsServer.emit('connection', sock); }
    else { serve(sock); sock.resume(); }
  });
});
function serve(sock) {
  let buf = Buffer.alloc(0);
  sock.on('error', () => {});
  sock.on('data', c => { buf = Buffer.concat([buf, c]); pump(); });
  function pump() {
    for (;;) {
      const end = buf.indexOf('\r\n\r\n'); if (end < 0) return;
      const [line, ...rest] = buf.subarray(0, end).toString('latin1').split('\r\n');
      const headers = rest.map(l => { const i = l.indexOf(':'); return [l.slice(0, i), l.slice(i + 1).replace(/^ /, '')]; });
      const n = Number(headers.find(h => h[0].toLowerCase() === 'content-length')?.[1] ?? 0);
      if (buf.length < end + 4 + n) return;
      const body = buf.subarray(end + 4, end + 4 + n); buf = buf.subarray(end + 4 + n);
      const [method, target] = line.split(' ');
      const i = current.requests.length;
      current.requests.push({ method, target, headers, body: body.toString('base64') });
      const reply = current.replies?.[Math.min(i, current.replies.length - 1)] ?? { status: 200 };
      const rb = Buffer.from(reply.body ?? '');
      sock.write('HTTP/1.1 ' + (reply.status ?? 200) + ' X\r\n' + (reply.headers ?? []).map(([k, v]) => k + ': ' + v + '\r\n').join('') + 'Content-Length: ' + rb.length + '\r\n\r\n');
      if (method !== 'HEAD') sock.write(rb);
    }
  }
}
const realConnect = net.Socket.prototype.connect;
await new Promise(r => server.listen(0, '127.0.0.1', r));
const port = server.address().port;
net.Socket.prototype.connect = function (...a) {
  const o = Array.isArray(a[0]) ? a[0][0] : a[0];
  if (o && typeof o === 'object') { o.host = '127.0.0.1'; o.port = port; delete o.lookup; }
  return realConnect.apply(this, a);
};
const kv = o => Object.entries(o ?? {}).map(([key, value]) => ({ key, value }));
export async function send(request, auth, replies, behavior) {
  current = { requests: [], replies };
  seed = 20231114;
  const rec = current;
  const console_ = [];
  const collection = new sdk.Collection({ item: [{ name: 'x', request: { ...request, auth: auth ? { type: auth.type, [auth.type]: auth.raw ?? kv(auth.params) } : { type: 'noauth' } }, protocolProfileBehavior: { strictSSL: false, ...behavior } }] });
  let error = null;
  // The app enables useWhatWGUrlParser. Without it, special characters in URLs are encoded differently.
  await new Promise((res, rej) => new runtime.Runner().run(collection, { timeout: { global: 20000, request: 8000 }, fileResolver: require('fs'), requester: { useWhatWGUrlParser: true } }, (e, run) => {
    if (e) return rej(e);
    run.start({ request: (e) => { if (e) error = String(e.message ?? e); }, console: (c, level, ...m) => console_.push([level, ...m.map(x => x?.message ?? x)]), exception: (c, e) => console_.push(['exception', e?.message]), done: () => res() });
  }));
  return { requests: rec.requests, console: console_, error };
}
