// One request: URL, headers, body, auth and send settings. Deliberate differences from the reference are never generated.
import { plain, template } from './values.mjs';

/** Files placed in the working directory, for form-data and file bodies. */
export const FILES = { 'a.txt': 'nội dung a', 'b.json': '{"b": 1}', 'ảnh.png': 'không phải ảnh thật', 'trống.csv': '' };

const PATH_PIECES = [
  'a', 'b c', 'ổ', '%20', '%', '[1]', '.', '..', '', 'x.json', 'a+b', 'a,b;c', '~', '"q"', "it's", 'a|b', 'a&b=c', '@x', '😀',
  'a:b', '*',
];
const ODD_URLS = [
  '//a', '/?', '?', '#', '/a?#', '/a??b', '/a?b?c', '/a?&&b', '/a?=1', '/a?b==', '/a ', '/a;b=1?c', '\\a\\b', '/a#b?c=1',
  '/a?b#c#d', '/a/../b/./c', '/a//b///', '/a?b=%2', '/a?b=1&b=2&b', '/a?[x]=1&y[]=2', '/a?b=http://x/y?z=1#t', '/a:b/:c:d',
  '/::id', '/a?b=:id', '/a%2Fb%2fc', '/%7e%41', '/a\tb\nc', '/a?b=1 2+3', '/{a}/<b>', '/a?b=`c`|d\\e^f', '/{{}}', '/{{ }}',
  '/a?b={{base}}', '/a=b&c', '/@a', '/a@b:c', '?a@b', '#a@b',
];
const HEADER_NAMES = [
  'X-A', 'x-b', 'X-C', 'Accept', 'Authorization', 'User-Agent', 'Referer', 'Cache-Control', 'If-None-Match', 'Accept-Encoding',
  'Origin', '',
];
const TYPES = [
  'application/json', 'text/plain; charset=utf-8', 'application/x-www-form-urlencoded', 'application/xml', 'multipart/form-data',
];
const METHODS = [
  [6, 'GET'], [6, 'POST'], [2, 'PUT'], [2, 'PATCH'], [2, 'DELETE'], [1, 'HEAD'], [1, 'OPTIONS'], [0.5, 'PURGE'], [0.5, 'COPY'],
  [0.5, 'post'], [0.5, 'FOO'],
];

const off = (r, rate = 0.15) => r.maybe(rate, () => ({ disabled: true }));

/** `fixed` is a path with its own reply in `replies`; for any other path the server echoes the request. */
export function url(r, world, fixed) {
  // On a redirect the reference puts the `#` part and the userinfo into Referer; s1post drops both.
  const kind = world.plainUrls || world.moved.includes(fixed) ? 'word' : 'text';
  if (!fixed && !world.plainUrls && r.chance(0.07)) return `${r.pick(['{{base}}', '__BASE__'])}${r.pick(ODD_URLS)}`;
  const word = () => template(r, kind);
  const piece = () => (world.plainUrls ? plain(r, 'word') : r.pick(PATH_PIECES));
  const segment = () => r.oneOf([[4, piece], [2, word], [1, ':id'], [0.5, ':id.json'], [0.3, ':']]);
  const path = fixed ? [fixed.slice(1)] : r.list(0, 3, segment);
  const query = r.list(0, 3, () => ({ key: word(), ...r.maybe(0.85, () => ({ value: r.oneOf([[9, word], [1, ''], [0.5, null]]) })) }));
  const hash = fixed ? undefined : r.maybe(0.1, word);
  const base = r.pick(fixed ? world.bases.filter((text) => !/@|root/.test(text)) : world.bases);
  const text = (pairs) => pairs.map(({ key, value }) => ((value ?? undefined) === undefined ? key : `${key}=${value}`)).join('&');
  const raw = [
    base, path.length ? `/${path.join('/')}` : '', query.length ? `?${text(query)}` : '', hash === undefined ? '' : `#${hash}`,
  ].join('');
  if (r.chance(0.5)) return raw;
  const variable = r.list(0, 2, () => ({ key: 'id', value: r.oneOf([[8, word], [1, ''], [1, null]]), ...off(r) }));
  const apart = { protocol: 'http', host: r.pick([['127', '0', '0', '1'], '127.0.0.1']), port: '{{port}}' };
  return {
    raw,
    ...(world.split && r.chance(0.3) ? apart : { host: r.chance(0.5) ? [base] : base }),
    ...(path.length && { path: r.chance(0.8) ? path : path.join('/') }),
    ...(query.length && { query: query.map((pair) => ({ ...pair, ...off(r) })) }),
    ...(hash !== undefined && { hash }),
    ...(variable.length && { variable }),
  };
}

function headers(r) {
  if (r.chance(0.05)) return r.list(0, 3, () => `${r.pick(['X-A', 'x-b', 'X-C'])}: ${template(r, 'line')}`).join('\n');
  const list = r.list(0, 3, () => ({ key: r.pick(HEADER_NAMES), value: template(r, 'line'), ...off(r) }));
  if (r.chance(0.2)) list.push({ key: r.pick(['Content-Type', 'content-type']), value: r.pick(TYPES), ...off(r) });
  // One Cookie header only, with a name the server does not set: s1post deliberately differs in both cases.
  if (r.chance(0.1)) list.push({ key: 'Cookie', value: `go_tay=${plain(r, 'word')}`, ...off(r) });
  return list;
}

const JSON_TEXTS = [
  '{"a": 1}', '{"a": {{w1}}, "b": "{{t1}}"} // cuối', '/* đầu */ [1, 2]', '{"u": "http://x/y", "s": "/* không phải chú thích */"}',
  '{\n  // một dòng\n  "a": "{{chữ}}",\n  "b": [{{w2}}]\n}', '{"a": "\\"// b"}', '{"hỏng": ',
];
const GRAPHQL_VARIABLES = ['{"x": "{{t1}}"}', '{"n": {{w1}}}', '', '{hỏng', { x: '{{w2}}', y: [1] }];

export function body(r, world) {
  // The reference reads a file once, so a redirect that keeps the body makes it hang until the timeout.
  const files = !world.moved.length;
  const text = () => template(r, 'text');
  const pair = () => ({ key: text(), ...r.maybe(0.9, () => ({ value: r.oneOf([[9, text], [1, ''], [0.5, null]]) })), ...off(r) });
  const file = () => r.pick(Object.keys(FILES));
  const part = () => ({
    key: template(r, 'word'),
    ...r.oneOf([
      [3, () => ({ type: 'text', value: text() })],
      [0.5, () => ({ value: text() })],
      [0.3, { type: 'text', value: null }],
      [files ? 2 : 0, () => ({ type: 'file', src: r.oneOf([[3, file], [1, () => r.list(0, 2, file)], [0.5, null]]) })],
    ]),
    ...r.maybe(0.2, () => ({ contentType: r.pick(TYPES) })),
    ...off(r),
  });
  const graphql = () => ({
    query: `query Q { a(x: "${text()}") }`,
    ...r.maybe(0.7, () => ({ variables: r.pick(GRAPHQL_VARIABLES) })),
    ...r.maybe(0.3, () => ({ operationName: 'Q' })),
  });
  const made = r.oneOf([
    [2, () => ({ mode: 'raw', raw: text() })],
    [2, () => ({ mode: 'raw', raw: r.pick(JSON_TEXTS), options: { raw: { language: 'json' } } })],
    [1, () => ({ mode: 'raw', raw: text(), options: { raw: { language: r.pick(['text', 'xml', 'html', 'javascript']) } } })],
    [2, () => ({ mode: 'urlencoded', urlencoded: r.list(0, 4, pair) })],
    [0.3, () => ({ mode: 'urlencoded', urlencoded: `a=${template(r, 'word')}&b=2%20c&d` })],
    // With the Content-Type header off, form-data's random boundary stays in the body, which cannot be compared.
    [world.typeOff ? 0 : 2, () => ({ mode: 'formdata', formdata: r.list(0, 3, part) })],
    [files ? 1 : 0, () => ({ mode: 'file', file: r.pick([{ src: 'a.txt' }, { src: 'ảnh.png' }, { src: null }, {}]) })],
    [1, () => ({ mode: 'graphql', graphql: graphql() })],
    [0.3, null],
    [0.3, {}],
  ]);
  return made && r.chance(0.05) ? { ...made, disabled: true } : made;
}

export function auth(r) {
  const word = () => template(r, 'word');
  // Collection format 2.0 writes a plain object here, 2.1 writes a list.
  const old = r.chance(0.2);
  const list = (values) => (old ? values : Object.entries(values).map(([key, value]) => ({ key, value, type: 'string' })));
  const made = r.oneOf([
    [1, () => ({ type: 'noauth' })],
    [2, () => ({ type: 'basic', username: word(), ...r.maybe(0.8, () => ({ password: template(r, 'text') })) })],
    [2, () => ({ type: 'bearer', token: word() })],
    [2, () => ({
      type: 'apikey', key: r.pick(['X-Key', 'k']), value: word(), ...r.maybe(0.7, () => ({ in: r.pick(['header', 'query']) })),
    })],
    [1, () => ({
      type: 'oauth2',
      accessToken: word(),
      ...r.maybe(0.5, () => ({ addTokenTo: r.pick(['header', 'queryParams']) })),
      ...r.maybe(0.3, () => ({ headerPrefix: r.pick(['', 'Token', 'Token ']) })),
    })],
  ]);
  const { type, ...values } = made;
  return type === 'noauth' ? made : { type, [type]: list(values) };
}

const forRedirects = (r) => [
  ['followRedirects', false], ['maxRedirects', r.below(3)], ['followOriginalHttpMethod', true],
  ['removeRefererHeaderOnRedirect', true], ['strictSSL', false],
];
const some = (r, options) => Object.fromEntries(r.list(1, 2, () => r.pick(options)));

/** Run-wide settings. At this level the reference accepts only some of the per-request settings. */
export const runSettings = (r) => some(r, forRedirects(r));

/** `protocolProfileBehavior`. */
export function settings(r, world) {
  // content-length stays on: the reference still sends the body, and the server cannot tell where it ends.
  const systemHeaders = [
    'accept', 'cache-control', 'host', 'accept-encoding', 'connection', 'user-agent', ...(world.typeOff ? ['content-type'] : []),
  ];
  return some(r, [
    ...forRedirects(r), ['disableBodyPruning', true], ['followAuthorizationHeader', true], ['disableCookies', true],
    ['disabledSystemHeaders', { [r.pick(systemHeaders)]: true }],
    // s1post deliberately differs on an unencoded URL with spaces, so encoding is off only when the URL is all plain words.
    ...(world.plainUrls ? [['disableUrlEncoding', r.chance(0.8)]] : []),
  ]);
}

export function request(r, world, fixed) {
  const at = url(r, world, fixed);
  if (typeof at === 'string' && r.chance(0.1)) return at;
  return {
    method: r.oneOf(METHODS),
    url: at,
    ...r.maybe(0.7, () => ({ header: headers(r) })),
    ...r.maybe(0.6, () => ({ body: body(r, world) })),
    ...r.maybe(0.2, () => ({ auth: auth(r) })),
  };
}
