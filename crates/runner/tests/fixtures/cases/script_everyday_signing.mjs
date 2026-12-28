// Signing, hashing and encryption with CryptoJS, after common payment gateway and internal API samples.
import { run } from '../helpers.mjs';

const json = (value, headers = []) => ({ headers: [['Content-Type', 'application/json'], ...headers], body: value });

const raw = (text, header = []) => ({ method: 'POST', url: '__BASE__/a', header, body: { mode: 'raw', raw: text } });

/* eslint-disable no-undef */
export default [
  // Sign the request
  run('HMAC SHA256 signature over body and time', {
    environment: { secret: 'bí mật', ts: '1700000000000', id: 7 },
    request: raw('{"id": {{id}}, "ten": "Đặng"}', [{ key: 'X-Sign', value: '{{sign}}' }]),
    pre: () => {
      const payload = pm.variables.replaceIn(pm.request.body.raw);
      const text = [pm.request.method, pm.request.url.getPath(), pm.environment.get('ts'), payload].join('\n');
      pm.environment.set('sign', CryptoJS.HmacSHA256(text, pm.environment.get('secret')).toString(CryptoJS.enc.Hex));
    },
  }),
  run('payment gateway style signature: sort parameters, URL encode, SHA512', {
    request: { method: 'GET', url: '__BASE__/a?vnp_Amount=1000000&vnp_OrderInfo=Thanh toan don hang&vnp_TxnRef=5&vnp_SecureHash={{hash}}' },
    pre: () => {
      const params = {};
      pm.request.url.query.each((p) => { if (p.key !== 'vnp_SecureHash') params[p.key] = p.value; });
      const sorted = Object.keys(params).sort().map((k) => k + '=' + encodeURIComponent(params[k]).replace(/%20/g, '+')).join('&');
      pm.variables.set('hash', CryptoJS.HmacSHA512(sorted, 'SECRETKEY').toString());
      console.log(sorted);
    },
  }),
  run('e-wallet style signature, then rewrite the body', {
    request: raw(''),
    pre: () => {
      const order = { partnerCode: 'P', accessKey: 'ak', requestId: 'r1', amount: '50000', orderId: 'o1', orderInfo: 'mua hàng', extraData: '' };
      const text = Object.entries(order).map(([k, v]) => k + '=' + v).join('&');
      order.signature = CryptoJS.HmacSHA256(text, 'sk').toString(CryptoJS.enc.Hex);
      pm.request.body.raw = JSON.stringify(order);
      pm.request.headers.upsert({ key: 'Content-Type', value: 'application/json' });
    },
  }),
  run('sign with a base64 key, base64 signature', {
    pre: () => {
      const key = CryptoJS.enc.Base64.parse('c2VjcmV0LWtleS0xMjM=');
      const sign = CryptoJS.enc.Base64.stringify(CryptoJS.HmacSHA256('GET\n\n\nx-ms-date:Fri, 26 Jun 2015 23:39:12 GMT\n/acc/', key));
      pm.request.headers.add({ key: 'Authorization', value: 'SharedKey acc:' + sign });
    },
  }),
  run('assemble a three-part HS256 token', {
    pre: () => {
      const url64 = (words) => CryptoJS.enc.Base64.stringify(words).replace(/=+$/, '').replace(/\+/g, '-').replace(/\//g, '_');
      const part = (o) => url64(CryptoJS.enc.Utf8.parse(JSON.stringify(o)));
      const head = part({ alg: 'HS256', typ: 'JWT' }) + '.' + part({ sub: 'Nguyễn', iat: 1700000000, exp: 1700003600 });
      const token = head + '.' + url64(CryptoJS.HmacSHA256(head, 'k'));
      console.log(token.length, CryptoJS.MD5(token).toString());
    },
  }),
  run('WSSE: PasswordDigest', {
    pre: () => {
      const nonce = 'abc123', created = '2024-01-01T00:00:00Z';
      const digest = CryptoJS.enc.Base64.stringify(CryptoJS.SHA1(nonce + created + 'pw'));
      pm.request.headers.add({ key: 'X-WSSE', value: 'UsernameToken Username="u", PasswordDigest="' + digest + '", Nonce="' + btoa(nonce) + '", Created="' + created + '"' });
    },
  }),
  run('AES: encrypt the body, decrypt the response', {
    reply: json({ data: 'Rz8HEbLCi0VbNJaPmCVzTg==' }),
    request: raw('{"so": 1}'),
    pre: () => {
      const key = CryptoJS.enc.Utf8.parse('0123456789abcdef'), iv = CryptoJS.enc.Utf8.parse('fedcba9876543210');
      const sealed = CryptoJS.AES.encrypt(pm.request.body.raw, key, { iv, mode: CryptoJS.mode.CBC, padding: CryptoJS.pad.Pkcs7 });
      pm.request.body.raw = JSON.stringify({ data: sealed.toString(), hex: sealed.ciphertext.toString() });
    },
    test: () => {
      const key = CryptoJS.enc.Utf8.parse('0123456789abcdef');
      const made = CryptoJS.AES.encrypt('chào bạn', key, { mode: CryptoJS.mode.ECB }).toString();
      console.log(made, CryptoJS.AES.decrypt(made, key, { mode: CryptoJS.mode.ECB }).toString(CryptoJS.enc.Utf8));
      const wrong = CryptoJS.AES.decrypt(pm.response.json().data, key, { mode: CryptoJS.mode.ECB });
      try { console.log(JSON.stringify(wrong.toString(CryptoJS.enc.Utf8))); } catch (e) { console.log(e.message); }
    },
  }),
  run('CryptoJS: other hashes', {
    test: () => {
      console.log(['MD5', 'SHA1', 'SHA224', 'SHA256', 'SHA384', 'SHA512', 'SHA3', 'RIPEMD160'].map((n) => CryptoJS[n]('Tiếng Việt').toString()));
      console.log(CryptoJS.PBKDF2('pw', 'salt', { keySize: 256 / 32, iterations: 50 }).toString());
      console.log(CryptoJS.PBKDF2('pw', 'salt', { keySize: 4, iterations: 10, hasher: CryptoJS.algo.SHA256 }).toString());
      console.log(CryptoJS.TripleDES.encrypt('x', CryptoJS.enc.Hex.parse('0123456789abcdef0123456789abcdef0123456789abcdef'), { iv: CryptoJS.enc.Hex.parse('0011223344556677') }).toString());
      console.log(CryptoJS.DES.encrypt('x', CryptoJS.enc.Hex.parse('0123456789abcdef'), { mode: CryptoJS.mode.ECB }).ciphertext.toString(), CryptoJS.RC4.encrypt('x', CryptoJS.enc.Hex.parse('0123')).ciphertext.toString());
      console.log(CryptoJS.enc.Latin1.stringify(CryptoJS.enc.Hex.parse('414243')), CryptoJS.enc.Utf16.parse('ab').toString(), CryptoJS.lib.WordArray.create([1, 2], 6).toString());
      const h = CryptoJS.algo.HMAC.create(CryptoJS.algo.SHA256, 'k'); h.update('a'); h.update('b'); console.log(h.finalize().toString());
    },
  }),
  run('CryptoJS: decrypt a password-encrypted string', {
    test: () => {
      const sealed = CryptoJS.AES.encrypt(JSON.stringify({ a: 'đ' }), 'pass').toString();
      console.log(sealed.startsWith('U2FsdGVkX1'), JSON.parse(CryptoJS.AES.decrypt(sealed, 'pass').toString(CryptoJS.enc.Utf8)));
    },
  }),
  run('hand-built Basic auth with non-ASCII characters', {
    environment: { user: 'an', pass: 'mật:khẩu' },
    pre: () => {
      const pair = pm.environment.get('user') + ':' + pm.environment.get('pass');
      pm.request.headers.add({ key: 'Authorization', value: 'Basic ' + btoa(unescape(encodeURIComponent(pair))) });
      console.log(CryptoJS.enc.Base64.stringify(CryptoJS.enc.Utf8.parse(pair)), Buffer.from(pair).toString('base64'));
    },
  }),
  run('hash of a urlencoded body', {
    environment: { v: '1 2' },
    request: { method: 'POST', url: '__BASE__/a', body: { mode: 'urlencoded', urlencoded: [{ key: 'b', value: '{{v}}' }, { key: 'a', value: 'đ' }, { key: 'sign', value: '{{sign}}' }, { key: 'off', value: 'x', disabled: true }] } },
    pre: () => {
      const names = [], fields = {};
      pm.request.body.urlencoded.each((f) => { names.push(f.key); if (!f.disabled && f.key !== 'sign') fields[f.key] = pm.variables.replaceIn(f.value); });
      const text = _.map(_.sortBy(_.pairs(fields), 0), (p) => p.join('=')).join('&');
      pm.variables.set('sign', CryptoJS.MD5(text + '&key=K').toString().toUpperCase());
      console.log(names, text, pm.request.body.urlencoded.all().length);
    },
  }),
];
