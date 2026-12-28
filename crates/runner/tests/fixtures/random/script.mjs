// pm.* statements. Each fits on one line, so shrinking a case can delete them one at a time.
import { body, url } from './request.mjs';
import { NAMES, anyName, plain, template, value } from './values.mjs';

const js = JSON.stringify;
const STORES = ['environment', 'globals', 'collectionVariables', 'variables'];
const LITERALS = [
  '1', '0', '-2.5', 'NaN', "'abc'", "''", "'Tiếng Việt'", 'true', 'false', 'null', 'undefined',
  '[1, 2, 3]', '[]', "['a', 'b']", '{ a: 1, b: { c: [1, 2] } }', '{}', '[{ a: 1 }, { a: 2 }]',
];
const PRINTED = [
  ...LITERALS, 'Infinity', '-0', '1e21', '0.1 + 0.2', '10n ** 20n', 'new Date(0)', '/a+/gi',
  "new Map([['a', 1], [{ b: 1 }, [2]]])", "new Set([1, 'x'])", "new Error('chỉ in ra')",
  "Object.assign(new TypeError('có thêm'), { code: 7 })", '[undefined, null, NaN]', '{ a: undefined, b: null }', '[, 1]',
  'new Uint8Array([1, 255])', "Buffer.from('ổ').toString('hex')", "'a\\nb\\t\\u0000'", '[1, [2, [3, [4, [5, [6]]]]]]',
  'Object.create(null)', 'new (class Riêng { x = 1; #y = 2; get z() { return 3; } })()', '[new Date(0), /x/]',
  "'😀'.length", 'Number(5)', "'x'.repeat(300)", 'new String("s")',
];
const CHECKS = [
  ...LITERALS.flatMap((it) => [`to.eql(${it})`, `to.equal(${it})`]),
  'to.be.true', 'to.be.false', 'to.be.null', 'to.be.undefined', 'to.be.NaN', 'to.exist', 'to.be.ok', 'to.be.empty',
  "to.be.a('string')", "to.be.an('array')", "to.be.an('object')", "to.be.a('number')", 'to.be.above(1)', 'to.be.below(1)',
  'to.be.at.least(1)', 'to.be.at.most(1)', 'to.be.within(0, 2)', 'to.be.closeTo(1, 0.5)', "to.include('a')", 'to.include(1)',
  'to.deep.include({ a: 1 })', "to.have.property('a')", "to.have.property('a', 2)", "to.have.nested.property('b.c[1]', 2)",
  'to.have.lengthOf(3)', 'to.have.length.above(1)', 'to.match(/^a/)', 'to.be.oneOf([1, 2])', 'to.have.members([3, 2, 1])',
  'to.include.members([1])', 'to.have.ordered.members([1, 2])', "to.have.keys('a', 'b')", "to.have.any.keys('a', 'z')",
  'to.contain.all.keys({ a: 1 })', 'to.satisfy((it) => it > 0)', 'to.be.instanceOf(Array)', 'to.be.finite', 'to.throw()',
  "to.have.string('b')", 'to.deep.equal([1, 2])', "to.be.a('string').and.include('b')",
  "to.have.property('a').that.is.a('number')",
];
const THROWN = [
  "throw new Error('cố ý');", "throw new TypeError('sai kiểu');", 'undefined.x;', 'chua_khai_bao;', "JSON.parse('{hỏng');",
  'null.x();', "setTimeout(() => { throw new Error('trong timer'); }, 1);",
];

const LIST_READS = [
  'count()', 'all().length', 'idx(0)?.key', "get('X-A')", "one('X-A')?.value", "has('X-A')", "has('x-a', '1')",
  "indexOf('X-A')", 'map((it) => it.key)', 'filter((it) => it.value).length', 'find((it) => it.key)?.value', 'toObject()',
  'toObject(true)', 'toObject(false, true)', 'toString()', "reduce((text, it) => text + it.key, '')", 'members.length',
  'toJSON().length',
];
const REQUEST_READS = [
  'pm.request.url.toString()', 'pm.request.url.getPath()', 'pm.request.url.getQueryString()', 'pm.request.url.getHost()',
  'pm.request.url.query.toObject()', 'pm.request.method', 'pm.request.url', 'pm.request.body', 'pm.request.toJSON()',
];
const COOKIE_READS = [
  'pm.cookies.toObject()', "pm.cookies.get('c1')", "pm.cookies.has('c2')", "postman.getResponseCookie('c1')?.value",
];
// An echoed request carries random IDs added by the reference, so only the stable parts are read.
const ECHO_READS = ['pm.response.json().target', 'pm.response.json().method', "pm.response.headers.get('content-type')"];
const OWN_READS = [
  'pm.response.text()', 'pm.response.json()', 'pm.response.responseSize', 'pm.response.headers.toObject()',
  'pm.response.size()', "pm.response.headers.get('content-length')", 'pm.response.reason()', 'responseBody', 'responseHeaders',
  'pm.response.dataURI()', 'pm.response.contentInfo()', 'pm.response.encoding()', 'xml2Json(responseBody)',
  "cheerio.load(responseBody)('b').text()", "postman.getResponseHeader('x-r')",
];
const ECHO_CLAIMS = [
  'to.have.status(200)', "to.have.status('OK')", 'to.have.status(404)', 'to.be.ok', 'to.be.success', 'to.be.error',
  'to.be.clientError', 'to.be.notFound', 'to.be.json', "to.have.header('Content-Type')",
  "to.have.header('content-type', 'application/json')", "to.have.jsonBody('method')", "to.not.have.header('X-R')",
];
const OWN_CLAIMS = [
  ...ECHO_CLAIMS, 'to.be.html', 'to.have.jsonBody()', "to.have.jsonBody('a')", "to.have.jsonBody('a.b[0]', 1)",
  'to.have.body()', "to.have.body('chữ')", 'to.have.body(/a/)', 'to.be.withBody',
  "to.have.jsonSchema({ type: 'object', required: ['a'], properties: { a: { type: 'number' } } })",
];

const JAR_CALLS = [
  ['set', "'j1'", "'v1'"], ['set', "{ name: 'j2', value: 'v2', path: '/' }"], ['get', "'c1'"], ['getAll'], ['unset', "'c1'"],
  ['clear'],
];

/** A statement reading or writing a property list such as pm.request.headers. */
function listed(r, place, canWrite) {
  // s1post deliberately differs on names that differ only in case, so each name is always written one way.
  const pair = () => js({ key: r.pick(['X-A', 'X-S', 'a']), value: plain(r, 'word') });
  const writes = [
    () => `add(${pair()})`, () => `upsert(${pair()})`, () => `populate([${pair()}])`,
    () => "remove('X-A')", () => "remove((it) => it.value === '0')", () => 'clear()',
  ];
  if (canWrite && r.chance(0.5)) return `${place}.${r.pick(writes)()};`;
  // The reference overflows the stack when turning form-data into text.
  const reads = place.endsWith('formdata') ? LIST_READS.filter((it) => it !== 'toString()') : LIST_READS;
  return `console.log(${place}.${r.pick(reads)});`;
}

/** Statements valid in both kinds of script and at every level. */
function common(r, world) {
  const store = () => r.pick(STORES);
  const any = () => r.pick([...STORES, 'iterationData']);
  const key = () => js(anyName(r).key);
  const old = (does) => `postman.${does}${r.pick(['Environment', 'Global'])}Variable`;
  const target = () => js(`__BASE__/con?a=${plain(r, 'word')}`);
  const set = (write) => {
    const { kind, key } = anyName(r);
    return write(js(key), js(value(r, kind)));
  };
  // The scope holding the server address must not be cleared.
  const cleared = STORES.filter((it) => it !== world.kept && it !== 'variables');
  return [
    [3, () => `console.log(pm.${any()}.get(${key()}));`],
    [3, () => set((key, value) => `pm.${store()}.set(${key}, ${value});`)],
    [1, () => `pm.${store()}.unset(${key()});`],
    [1, () => `console.log(pm.${any()}.has(${key()}));`],
    [1, () => `console.log(pm.${any()}.toObject());`],
    [2, () => `console.log(pm.${any()}.replaceIn(${js(template(r, 'text'))}));`],
    [0.5, () => `console.log(pm.variables.replaceIn(${js({ a: template(r, 'text'), b: [1, template(r, 'line')] })}));`],
    [0.3, () => `pm.${r.pick(cleared)}.clear();`],
    [2, () => {
      const level = r.oneOf([[6, 'log'], [1, 'info'], [1, 'warn'], [1, 'error']]);
      return `console.${level}(${r.list(1, 3, () => r.pick(PRINTED)).join(', ')});`;
    }],
    [0.5, 'console.log(pm.info.eventName, pm.info.iteration, pm.info.iterationCount, pm.info.requestName);'],
    [0.5, 'console.log(pm.execution.location, pm.execution.location.current);'],
    [4, () => `pm.test(${js(r.pick(['đúng', 'sai', 'a b', '']) + r.below(9))}, () => ${check(r)});`],
    [0.5, () => `pm.test('nhiều', () => { ${check(r)}; ${check(r)}; });`],
    // s1post deliberately differs on assertions failing inside async functions or timers, so these always pass.
    [0.3, () => {
      const passes = `pm.expect(${r.pick(LITERALS)}).to.not.equal('khác')`;
      return `pm.test('có done', (done) => setTimeout(() => { ${passes}; done(); }, 1));`;
    }],
    [0.3, () => `pm.test('async', async () => { await null; pm.expect(${r.pick(LITERALS)}).to.not.equal('khác'); });`],
    [0.3, () => `pm.test.skip('bỏ qua', () => ${check(r)});`],
    [0.3, "pm.test('ném', () => { throw new RangeError('cố ý'); });"],
    [0.3, "setTimeout(() => console.log('trong timer'), 0);"],
    [0.3, "await new Promise((go) => setTimeout(go, 1)); console.log('chờ xong');"],
    [0.3, "Promise.resolve().then(() => console.log('trong then')); console.log('trước then');"],
    [0.3, () => r.pick(THROWN)],
    [0.5, () => `pm.sendRequest(${target()}, (error, reply) => console.log(error, reply?.code, reply?.json().target));`],
    [0.3, () => `{ const reply = await pm.sendRequest(${target()}); console.log(reply.code, reply.json().target); }`],
    [0.4, () => {
      const [does, ...given] = r.pick(JAR_CALLS);
      const call = `${does}(${["'__BASE__'", ...given].join(', ')}, (...them) => go(console.log(...them)))`;
      return `await new Promise((go) => pm.cookies.jar().${call});`;
    }],
    [0.3, () => {
      const request = `{ url: "__BASE__/con", method: 'POST', header: { 'X-S': 'con' }, body: ${js(body(r, world) ?? undefined)} }`;
      return `pm.sendRequest(${request}, (error, reply) => console.log(error, reply?.json().method));`;
    }],
    [0.5, () => set((key, value) => `${old('set')}(${key}, ${value});`)],
    [0.5, () => `console.log(${old('get')}(${key()}), environment[${key()}], globals[${key()}], data[${key()}], iteration);`],
    [0.3, () => `${old('clear')}(${key()});`],
    [0.2, "console.log(_.map([{ a: 1 }, { a: 2 }], 'a'), CryptoJS.MD5('ổ').toString(), require('lodash').chunk([1, 2, 3], 2));"],
  ];
}

function check(r) {
  const actual = r.oneOf([[4, () => r.pick(LITERALS)], [1, () => `pm.variables.get(${js(anyName(r).key)})`]]);
  const note = r.chance(0.1) ? ", 'lời nhắn'" : '';
  return `pm.expect(${actual}${note}).${r.chance(0.15) ? 'not.' : ''}${r.pick(CHECKS)}`;
}

/** Statements editing or reading the request, only before it is sent. */
function beforeSending(r, world) {
  const word = () => js(template(r, 'word'));
  const line = () => js(template(r, 'line'));
  const adds = ['headers.add', 'headers.upsert', 'addHeader', 'upsertHeader'];
  return [
    [1, () => `pm.request.${r.pick(adds)}({ key: ${js(r.pick(['X-A', 'X-S']))}, value: ${line()} });`],
    [0.2, () => r.pick(["pm.request.removeHeader('X-A');", "pm.request.headers.add('X-S: chu');"])],
    [1.5, () => listed(r, 'pm.request.headers', true)],
    [0.7, () => `if (pm.request.url.query?.upsert) ${listed(r, 'pm.request.url.query', true)}`],
    [0.4, () => `if (pm.request.body?.urlencoded?.upsert) ${listed(r, 'pm.request.body.urlencoded', true)}`],
    [0.4, () => `if (pm.request.body?.formdata?.upsert) ${listed(r, 'pm.request.body.formdata', true)}`],
    [1, () => `console.log(${r.pick(REQUEST_READS)});`],
    [0.7, () => `pm.request.url.query.${r.pick(['add', 'upsert'])}({ key: ${word()}, value: ${word()} });`],
    // Once pm.request.url is assigned a string or object, neither side has these two methods; only the error text differs.
    [0.4, () => {
      const params = r.pick(["'z=1&y'", "[{ key: 'z', value: '2' }]"]);
      return `if (pm.request.url.addQueryParams) pm.request.addQueryParams(${params});`;
    }],
    [0.4, () => `if (pm.request.url.removeQueryParams) pm.request.removeQueryParams(${word()});`],
    [0.3, () => `pm.request.url.variables.upsert({ key: 'id', value: ${word()} });`],
    [0.5, () => `pm.request.method = ${js(r.pick(['GET', 'POST', 'put']))};`],
    [0.7, () => `pm.request.body = ${js(body(r, world))};`],
    [0.4, () => `pm.request.body.update(${js(body(r, world) ?? 'chữ')});`],
    [0.4, () => `if (pm.request.body?.mode === 'raw') pm.request.body.raw = ${js(template(r, 'text'))};`],
    [0.3, () => `pm.request.auth = { type: 'bearer', bearer: [{ key: 'token', value: ${word()} }] };`],
  ];
}

/** Statements reading the response. `own` means this case set the reply itself. */
function afterSending(r, own) {
  // An echoed path may still hold a {{variable}}; storing it into that variable doubles the text on each substitution.
  const kept = () => (own ? r.pick(['text()', "headers.get('X-R')"]) : "json().target.replaceAll('{', '(')");
  return [
    [3, () => `console.log(${r.pick(own ? OWN_READS : ECHO_READS)});`],
    [3, () => `pm.test('phản hồi ${r.below(9)}', () => pm.response.${r.pick(own ? OWN_CLAIMS : ECHO_CLAIMS)});`],
    [1, 'console.log(pm.response.code, pm.response.status, responseCode.code, responseCode.name);'],
    [1, "console.log(pm.request.url.toString(), pm.request.method, pm.request.headers.get('X-A'));"],
    [0.5, 'console.log(pm.request.body);'],
    ...(own ? [[1, () => listed(r, 'pm.response.headers', false)]] : []),
    [1, () => `console.log(${r.pick(COOKIE_READS)});`],
    [1, () => `tests[${js(`cũ ${r.below(3)}`)}] = ${r.pick(['true', 'false', 'responseCode.code === 200', '1', "''"])};`],
    [1, () => `pm.${r.pick(STORES)}.set(${js(r.pick(NAMES.text))}, pm.response.${kept()});`],
  ];
}

// With two asynchronous statements in a script, or one next to skipRequest, which finishes first is chance, so only the
// first is kept.
const isAsync = (line) => /setTimeout|sendRequest|Promise|skipRequest/.test(line);
const oneAsync = (lines) => lines.filter((line, at) => !isAsync(line) || lines.findIndex(isAsync) === at);

/** Statements only for a request's own script, since folder and collection scripts run for many requests. */
function ofRequest(r, world, { isTest, fixed, next }) {
  const goal = () => r.oneOf([[5, () => (next.length ? r.pick(next) : null)], [1, null], [0.5, 'không có request này']]);
  const jump = [1, () => `${r.pick(['pm.execution', 'postman'])}.setNextRequest(${js(goal())});`];
  if (isTest) return [jump];
  return [jump, [0.7, () => {
    const to = js(url(r, world, fixed));
    return r.chance(0.7) ? `pm.request.url = ${to};` : `if (pm.request.url.update) pm.request.url.update(${to});`;
  }]];
}

/** `listen` is prerequest or test; `next` holds the names of the later requests and is given only for a request's own script. */
export function script(r, world, { listen, own, fixed, next }) {
  const isTest = listen === 'test';
  const table = [
    ...common(r, world),
    ...(isTest ? afterSending(r, own).map(([weight, make]) => [weight * 2, make]) : beforeSending(r, world)),
    ...(next ? ofRequest(r, world, { isTest, fixed, next }) : []),
    ...(isTest ? [] : [[0.3, () => `if (pm.info.iteration === ${r.below(2)}) pm.execution.skipRequest();`]]),
  ];
  const exec = oneAsync(r.list(1, 5, () => r.oneOf(table)));
  return {
    listen,
    script: { exec: r.chance(0.9) ? exec : exec.join('\n'), ...r.maybe(0.5, () => ({ type: 'text/javascript' })) },
    ...r.maybe(0.03, () => ({ disabled: true })),
  };
}
