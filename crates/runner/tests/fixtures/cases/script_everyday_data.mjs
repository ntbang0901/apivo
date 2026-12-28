// Reads data from responses, files and variables, then edits the body before sending.
import { run } from '../helpers.mjs';

const json = (value, headers = []) => ({ headers: [['Content-Type', 'application/json'], ...headers], body: value });
const xml = (text) => ({ headers: [['Content-Type', 'text/xml; charset=utf-8']], body: text });
const html = (text) => ({ headers: [['Content-Type', 'text/html; charset=utf-8']], body: text });

const raw = (text, header = []) => ({ method: 'POST', url: '__BASE__/a', header, body: { mode: 'raw', raw: text } });

/* eslint-disable no-undef */
export default [
  // Read the response
  run('SOAP with xml2Json', {
    reply: xml('<?xml version="1.0" encoding="utf-8"?><soap:Envelope xmlns:soap="http://schemas.xmlsoap.org/soap/envelope/"><soap:Body><GetPriceResponse xmlns="http://x/"><Price currency="VND">15000</Price><Item><Name>Táo &amp; Lê</Name></Item><Item><Name>Cam</Name></Item><Empty/></GetPriceResponse></soap:Body></soap:Envelope>'),
    test: () => {
      const j = xml2Json(responseBody);
      console.log(JSON.stringify(j));
      pm.test('giá', () => { pm.expect(j['soap:Envelope']['soap:Body'].GetPriceResponse.Price._).to.eql('15000'); });
      pm.test('hai món', () => { pm.expect(j['soap:Envelope']['soap:Body'].GetPriceResponse.Item).to.have.lengthOf(2); });
    },
  }),
  run('XML with xml2js, callback and options', {
    reply: xml('<list total="2"><user id="1"><name>An</name></user><user id="2"><name> Bình </name></user><!-- ghi chú --><note><![CDATA[<b>x</b>]]></note></list>'),
    test: () => {
      const { parseString, Parser, Builder } = require('xml2js');
      parseString(pm.response.text(), (err, result) => console.log(err, JSON.stringify(result)));
      parseString(pm.response.text(), { explicitArray: false, mergeAttrs: true, trim: true }, (err, result) => console.log(JSON.stringify(result)));
      new Parser({ explicitArray: false, ignoreAttrs: true, tagNameProcessors: [(n) => n.toUpperCase()] }).parseString('<a><b>1</b></a>', (e, r) => console.log(JSON.stringify(r)));
      console.log(new Builder({ headless: true }).buildObject({ root: { $: { id: 1 }, item: ['a', 'b<'] } }));
      parseString('<a><b></a>', (err) => console.log(err !== null));
    },
  }),
  run('take a hidden token from an HTML page with cheerio', {
    reply: html('<!doctype html><html><head><meta name="csrf-token" content="T&amp;1"><title>Trang</title></head><body><form><input type="hidden" name="_token" value="abc"><input name="q"></form><table id="t"><tr><th>Mã</th><th>Giá</th></tr><tr><td>A1</td><td>10</td></tr><tr><td>B2</td><td>20</td></tr></table><ul><li class="x">1</li><li>2</li></ul></body></html>'),
    test: () => {
      const $ = cheerio.load(pm.response.text());
      pm.environment.set('csrf', $('meta[name="csrf-token"]').attr('content'));
      const rows = $('#t tr').slice(1).map((i, tr) => ({ ma: $(tr).find('td').eq(0).text(), gia: Number($(tr).find('td').eq(1).text()) })).get();
      console.log($('input[name=_token]').val(), rows, $('title').text(), $('li.x').next().text(), $('li').length, $('ul').html(), $('form').serializeArray());
      pm.test('có hai dòng', () => pm.expect(rows).to.have.lengthOf(2));
    },
    after: [{ name: 'B', request: { method: 'POST', url: '__BASE__/b', header: [{ key: 'X-CSRF', value: '{{csrf}}' }] } }],
  }),
  run('take a value from HTML with a regular expression', {
    reply: html('<input name="SAMLResponse" value="PHNhbWw+" /><a href="/go?code=123&amp;state=xyz">go</a>'),
    test: () => {
      const saml = pm.response.text().match(/name="SAMLResponse" value="(.+?)"/)[1];
      const [, code, state] = /code=(\d+)&amp;state=(\w+)/.exec(responseBody);
      pm.collectionVariables.set('saml', saml);
      console.log(saml, code, state, atob(saml));
    },
  }),
  run('the new id is in the Location header', {
    reply: { status: 201, headers: [['Location', 'http://x/users/42?x=1#y']], body: '' },
    test: () => {
      const id = pm.response.headers.get('location').split('/').pop().split('?')[0];
      pm.environment.set('userId', id);
      pm.test('201', () => { pm.response.to.have.status(201); pm.response.to.have.header('Location'); pm.expect(pm.response.text()).to.equal(''); });
      console.log(postman.getResponseHeader('Location'), responseHeaders.Location);
    },
    after: [{ name: 'B', request: '__BASE__/users/{{userId}}' }],
  }),
  run('CSV with a header, semicolons, double quotes', {
    reply: { headers: [['Content-Type', 'text/csv; charset=utf-8']], body: 'ma;ten;gia\r\n1;"Táo; đỏ";10,5\r\n2;"Lê ""xanh""";\r\n' },
    test: () => {
      const parse = require('csv-parse/lib/sync');
      const rows = parse(pm.response.text(), { columns: true, delimiter: ';', skip_empty_lines: true });
      console.log(rows, rows.reduce((sum, r) => sum + Number(r.gia.replace(',', '.') || 0), 0));
      console.log(pm.response.text().split(/\r?\n/).filter(Boolean).slice(1).map((l) => l.split(';')[0]));
    },
  }),
  run('an image in the response', {
    reply: { headers: [['Content-Type', 'image/png']], bodyBase64: 'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==' },
    test: () => {
      const bytes = Buffer.from(pm.response.stream);
      console.log(bytes.length, bytes.slice(1, 4).toString(), bytes.toString('hex', 0, 8), pm.response.size().body, pm.response.headers.get('Content-Type'));
      console.log(CryptoJS.MD5(CryptoJS.lib.WordArray.create(new Uint8Array(pm.response.stream))).toString().length);
    },
  }),
  run('GraphQL: read variables and check errors', {
    newman: 'Newman 6.2.3 does not allow redeclaring data',
    reply: json({ data: { user: null }, errors: [{ message: 'không thấy', path: ['user'], extensions: { code: 'NOT_FOUND' } }] }),
    request: { method: 'POST', url: '__BASE__/a', body: { mode: 'graphql', graphql: { query: 'query ($id: ID!) { user(id: $id) { ten } }', variables: '{ "id": "1" }' } } },
    test: () => {
      const { data, errors } = pm.response.json();
      console.log(JSON.parse(pm.request.body.graphql.variables).id, pm.request.body.graphql.query.length);
      pm.test('không có lỗi', () => { pm.expect(errors, JSON.stringify(errors)).to.be.undefined; });
      pm.test('có mã lỗi', () => { pm.expect(errors[0]).to.have.nested.property('extensions.code', 'NOT_FOUND'); pm.expect(data.user).to.be.null; });
    },
  }),
  run('read a data file in a script', {
    data: [{ user: 'an', tuoi: 20, ok: true }, { user: 'bình', tuoi: 17, ok: false }],
    request: '__BASE__/a?u={{user}}',
    test: () => {
      console.log(data.user, data.tuoi, typeof data.ok, iteration, pm.info.iteration, pm.info.iterationCount, pm.iterationData.toJSON && typeof pm.iterationData.toJSON());
      pm.test('người thứ ' + (pm.info.iteration + 1) + ': ' + pm.iterationData.get('user'), () => { pm.expect(pm.iterationData.get('tuoi')).to.be.above(18); });
    },
  }),
  run('strip comments from a JSON body before sending', {
    environment: { n: 5 },
    request: raw('{\n  // tên\n  "url": "http://x/y", /* giữa\n dòng */ "n": {{n}}\n}'),
    pre: () => {
      const text = pm.request.body.raw.replace(/\\"|"(?:\\"|[^"])*"|(\/\/.*|\/\*[\s\S]*?\*\/)/g, (m, g) => (g ? '' : m));
      const done = pm.variables.replaceIn(text);
      pm.request.body.update({ mode: 'raw', raw: JSON.stringify(JSON.parse(done)), options: { raw: { language: 'json' } } });
    },
  }),
  run('drop empty fields from the body', {
    environment: { ten: 'An', email: '' },
    request: raw('{"ten":"{{ten}}","email":"{{email}}","so":null,"con":{"a":""}}'),
    pre: () => {
      const clean = (o) => _.transform(o, (r, v, k) => { const next = _.isPlainObject(v) ? clean(v) : v; if (!(next === '' || next === null || (_.isPlainObject(next) && _.isEmpty(next)))) r[k] = next; });
      pm.request.body.raw = JSON.stringify(clean(JSON.parse(pm.variables.replaceIn(pm.request.body.raw))));
    },
  }),
  run('canonical JSON: sort nested keys then hash', {
    test: () => {
      const sort = (v) => (Array.isArray(v) ? v.map(sort) : v && typeof v === 'object' ? Object.keys(v).sort().reduce((o, k) => { o[k] = sort(v[k]); return o; }, {}) : v);
      const text = JSON.stringify(sort({ b: [3, { z: 1, a: 'é' }], a: null, 10: 'x', 9: 'y' }));
      console.log(text, CryptoJS.SHA256(text).toString());
    },
  }),
  run('object variables: read, edit, write back', {
    environment: { gio: '{"hang":[{"id":1,"sl":2}]}' },
    test: () => {
      const cart = JSON.parse(pm.environment.get('gio'));
      cart.hang.push({ id: 2, sl: 1 });
      pm.environment.set('gio', JSON.stringify(cart));
      pm.environment.set('tong', cart.hang.reduce((s, x) => s + x.sl, 0));
      Object.entries(pm.environment.toObject()).forEach(([k, v]) => console.log(k, typeof v, v));
      pm.environment.values.each((v) => console.log(v.key, v.value));
    },
    after: [{ name: 'B', request: raw('{"gio": {{gio}}, "tong": {{tong}}}') }],
  }),
];
