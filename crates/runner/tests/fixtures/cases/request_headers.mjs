// Typed headers, headers the app adds and how to turn them off.
import { script } from '../helpers.mjs';

const url = '__BASE__/a';
const h = (key, value, more) => ({ key, value, ...more });
const send = (headers, more) => ({ item: headers.map((header, at) => ({ name: `${at + 1}`, ...more, request: { method: 'GET', url, header } })) });
const hide = (names, request) => ({ name: names.join(' '), protocolProfileBehavior: { disabledSystemHeaders: Object.fromEntries(names.map((name) => [name, true])) }, request: { method: 'GET', url, ...request } });
// The comparison ignores User-Agent since the names differ, so a script reports what the server received.
const agent = script('test', "console.log(pm.response.json().headers.filter(([name]) => /^user-agent$/i.test(name)).map(([name, value]) => [name, value.replace(/^(PostmanRuntime|s1post).*/, 'tự thêm')]));");

export default [
  {
    name: 'disabled rows, empty key, empty value, null, missing',
    collection: send([
      [h('X-Tat', '1', { disabled: true }), h('X-B', '2', { disabled: false }), h('X-C', '3', { description: 'mô tả', type: 'text' })],
      [h('', '1'), h(null, '2'), h('X-B', '')],
      [{ key: 'X-A' }],
    ]),
  },
  {
    name: 'header name case is kept as typed',
    collection: send([[h('x-lower', '1'), h('X-UPPER', '2'), h('x_a.b', '3')]]),
  },
  {
    name: 'repeated names are all sent',
    collection: send([[h('X-A', '1'), h('X-A', '2'), h('X-B', '3')], [h('Accept', 'a/b'), h('Accept', 'c/d')]]),
  },
  {
    name: 'variables in names and values, empty and undeclared variables',
    environment: { n: 'Name', v: 'x: y', empty: '' },
    collection: send([[h('X-{{n}}', '{{v}} {{v}}'), h('{{empty}}', '1'), h('X-Empty', '{{empty}}'), h('X-None', '{{none}}')]]),
  },
  {
    name: 'values with colons, commas, quotes, tabs, long text',
    collection: send([[h('X-A', 'a: b, "c"; d=\'e\' \\ {f} [g]'), h('X-Tab', 'a\tb'), h('X-Long', 'abc'.repeat(700))]]),
  },
  {
    name: 'numeric and true values',
    collection: send([[h('X-A', 5), h('X-B', true), h('X-C', 1.5)]]),
  },
  {
    name: 'headers written as text, object, text array, empty, null',
    collection: send(['X-A: 1\nX-B: 2:3\r\nX-C:4', { 'X-A': '1', 'X-B': '2' }, ['X-A: 1', 'X-B: 2'], [], '', null]),
  },
  {
    name: 'a typed header the app also adds keeps the typed one',
    collection: send(
      [
        [h('Accept', 'text/html'), h('Accept-Encoding', 'identity'), h('Connection', 'close'), h('Cache-Control', 'max-age=0')],
        [h('accept', 'text/html'), h('accept-encoding', 'gzip'), h('connection', 'keep-alive'), h('cache-control', 'no-store')],
        [h('Accept', ''), h('Accept-Encoding', ''), h('Connection', ''), h('Cache-Control', '')],
        [h('Accept', 'text/html', { disabled: true }), h('Host', 'x.vn', { disabled: true })],
        [h('X-A', '1'), h('Host', 'api.vn'), h('X-B', '2')],
        [h('host', 'api.vn:81')],
      ],
    ),
  },
  {
    name: 'typed User-Agent',
    collection: send([[h('X-A', '1'), h('User-Agent', 'may/1.0')], [h('user-agent', 'may/1.0')], [h('User-Agent', '')], [h('User-Agent', 'x', { disabled: true })]], { event: [agent] }),
  },
  {
    name: 'typed Content-Type and Content-Length on a bodyless GET',
    collection: send([[h('Content-Type', 'application/json')], [h('Content-Length', '0')]]),
  },
  {
    name: 'a disabled Content-Type is still added by the app, an empty one is sent empty',
    collection: {
      item: [
        [{ mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } }, h('Content-Type', 'a/b', { disabled: true })],
        [{ mode: 'urlencoded', urlencoded: [h('a', '1')] }, h('Content-Type', 'a/b', { disabled: true })],
        [{ mode: 'formdata', formdata: [h('a', '1')] }, h('Content-Type', 'a/b', { disabled: true })],
        [{ mode: 'raw', raw: 'x' }, h('Content-Type', '')],
      ].map(([body, header], at) => ({ name: `${at + 1}`, request: { method: 'POST', url, header: [header], body } })),
    },
  },
  {
    name: 'typed Content-Length on POST, Expect',
    collection: {
      item: [
        { name: 'đúng độ dài', request: { method: 'POST', url, header: [h('content-length', '3')], body: { mode: 'raw', raw: 'abc' } } },
        { name: '0 và không body', request: { method: 'POST', url, header: [h('Content-Length', '0')] } },
        { name: 'Expect', request: { method: 'POST', url, header: [h('Expect', '100-continue')], body: { mode: 'raw', raw: 'abc' } } },
      ],
    },
  },
  {
    name: 'turn off added headers',
    collection: {
      item: [
        hide(['accept', 'cache-control']),
        hide(['accept-encoding', 'connection', 'postman-token']),
        hide(['accept'], { header: [h('Accept', 'a/b')] }),
        hide(['content-type'], { method: 'POST', body: { mode: 'raw', raw: 'x' } }),
        hide(['content-type'], { method: 'POST', body: { mode: 'raw', raw: '{}', options: { raw: { language: 'json' } } } }),
        hide(['content-type'], { method: 'POST', body: { mode: 'urlencoded', urlencoded: [h('a', '1')] } }),
        hide(['content-type'], { method: 'POST', body: { mode: 'graphql', graphql: { query: '{a}' } } }),
        { ...hide(['user-agent']), event: [agent] },
        { ...hide(['user-agent'], { header: [h('User-Agent', 'may/1.0')] }), event: [agent] },
        { name: 'đặt false', protocolProfileBehavior: { disabledSystemHeaders: { accept: false } }, request: url },
      ],
    },
  },
  {
    name: 'added headers turned off on the collection: a request setting them replaces the whole list',
    collection: {
      protocolProfileBehavior: { disabledSystemHeaders: { accept: true } },
      item: [{ name: 'thừa hưởng', request: url }, hide(['cache-control']), { ...hide([]), name: 'bộ trống' }],
    },
  },
  {
    name: 'a script adds, changes and removes headers',
    collection: {
      item: [
        {
          name: 'A',
          event: [script('prerequest', "pm.request.headers.add({ key: 'X-New', value: '{{v}}' }); pm.request.headers.upsert({ key: 'x-a', value: '2' }); pm.request.headers.remove('X-B'); pm.variables.set('v', 'từ biến'.length);")],
          request: { method: 'GET', url, header: [h('X-A', '1'), h('X-B', '1'), h('X-C', '1')] },
        },
      ],
    },
  },
  {
    name: 'a lowercase typed content-type keeps its spelling when the app changes the value',
    collection: {
      item: [
        { mode: 'urlencoded', urlencoded: [{ key: 'a', value: '1' }] },
        { mode: 'formdata', formdata: [{ key: 'a', value: '1', type: 'text' }] },
      ].map((body) => ({ name: body.mode, request: { method: 'POST', url: '__BASE__/a', header: [{ key: 'content-type', value: 'text/x' }, { key: 'X-A', value: '1' }], body } })),
    },
  },
];
