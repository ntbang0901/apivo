// Regenerates postman/*.json, the real results of postman-runtime 7.57.0 for each case in cases.mjs:
//   ORACLE=<folder with node_modules containing postman-runtime> node generate.mjs [type names...]
//
// Each case has: the request before signing (taken from a send with noauth), the auth parameters, and what
// was really sent. Headers added automatically (Host, User-Agent...) are taken out.
import { writeFileSync } from 'node:fs';
import { cases } from './cases.mjs';
import { hideKeys, openRsa } from './keys.mjs';
import { send } from './postman.mjs';

const AUTO = /^(host|user-agent|accept|cache-control|postman-token|accept-encoding|connection|content-length)$/i;
// cnonce is checked first because Digest also has the server's nonce.
const NONCES = [/cnonce="([^"]+)"/, /nonce="([^"]+)"/, /oauth_nonce=(?:"|%22)?(\w+)/];

function wireUrl(typed, target) {
  const [, scheme, port] = /^(https?):\/\/(?:[^/@]*@)?(?:\[[^\]]*\]|[^/:?#]*)(?::(\d+))?/.exec(typed);
  const cut = target.indexOf('?');
  return {
    scheme, port: port ? Number(port) : null,
    host: new URL(typed).hostname.replace(/^\[|\]$/g, ''),
    path: cut < 0 ? target : target.slice(0, cut),
    query: cut < 0 ? null : target.slice(cut + 1),
  };
}

/** JWTs are stored decoded so they can be read when comparing. Only HMAC signatures are kept, because RSA and EC signatures vary with the key. */
function readable(sent, params) {
  const text = JSON.stringify([sent.target, sent.headers]);
  const token = /eyJ[\w-]*\.[\w-]*\.[\w-]*/.exec(text)?.[0];
  if (token) {
    const [header, payload] = token.split('.').map(part => Buffer.from(part, 'base64url').toString());
    const signature = header.includes('"alg":"HS') ? token.split('.')[2] : undefined;
    const [target, headers] = JSON.parse(text.replace(token, '{{jwt}}'));
    return { ...sent, target, headers, jwt: { header, payload, signature } };
  }
  if (/^RSA/.test(params.signatureMethod)) {
    const open = (_, signature) => 'oauth_signature="{{rsa:' + openRsa(decodeURIComponent(signature)) + '}}"';
    return { ...sent, headers: sent.headers.map(([k, v]) => [k, v.replace(/oauth_signature="([^"]+)"/, open)]) };
  }
  return sent;
}

const wanted = process.argv.slice(2);
for (const [kind, list] of Object.entries(cases)) {
  if (wanted.length && !wanted.includes(kind)) continue;
  const out = [];
  for (const { id, request, params, replies } of list) {
    const plain = (await send(request, null, null)).requests[0];
    const typed = (request.header ?? []).map(h => h.key.toLowerCase());
    const signedHeaders = plain.headers.filter(([k]) => typed.includes(k.toLowerCase()));
    const type = plain.headers.find(([k]) => k.toLowerCase() === 'content-type');
    // Content-Type for a JSON body is set before signing, for other kinds after signing.
    // Only oauth1 needs to know whether the body is urlencoded, so it is always included.
    const early = request.body?.options?.raw?.language === 'json' || kind === 'oauth1';
    if (type && early && !typed.includes('content-type')) signedHeaders.push(type);
    const auto = type && !early && !typed.includes('content-type');
    const signed = await send(request, { type: kind, params }, replies);
    if (signed.error) throw new Error(id + ': ' + signed.error);
    const sent = signed.requests.map(r => ({
      target: r.target,
      headers: r.headers.filter(([k]) => typed.includes(k.toLowerCase()) ? k.toLowerCase() !== 'host' : !AUTO.test(k) && !(auto && /^content-type$/i.test(k))),
      body: r.body === plain.body ? undefined : r.body,
    }));
    const last = sent.at(-1);
    const text = JSON.stringify([last.headers.map(h => h[1]), last.target]).replaceAll('\\"', '"') + Buffer.from(last.body ?? '', 'base64');
    const nonce = NONCES.map(pattern => pattern.exec(text)?.[1]).find(Boolean);
    out.push({
      id, auth: { kind, params: hideKeys(params) },
      request: { method: request.method, url: wireUrl(request.url, plain.target), headers: signedHeaders, body: plain.body },
      replies, nonce, sent: sent.map(one => readable(one, params)),
      warning: signed.console.map(c => c[1]).join('; ') || undefined,
    });
  }
  writeFileSync(new URL('./postman/' + kind + '.json', import.meta.url), '[\n' + out.map(c => JSON.stringify(c)).join(',\n') + '\n]\n');
  console.log(kind, out.length);
}
process.exit(0);
