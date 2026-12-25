//// login_saves_token
//: reply: {"status":200,"headers":[["Content-Type","application/json; charset=utf-8"]],"body":"{\"access_token\":\"eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0IiwibmFtZSI6Ik5ndXnhu4VuIFbEg24gQSIsImV4cCI6MTkwMDAwMDAwMH0.c2ln\",\"expires_in\":3600,\"user\":{\"id\":42,\"name\":\"Nguyễn Văn A\"}}"}
//: environment: {"baseUrl":"http://x","token":""}
var jsonData = JSON.parse(responseBody);
tests["Status code is 200"] = responseCode.code === 200;
tests["Có token"] = jsonData.access_token !== undefined;
postman.setEnvironmentVariable("token", jsonData.access_token);
postman.setEnvironmentVariable("userId", jsonData.user.id);
postman.setGlobalVariable("tokenExpires", jsonData.expires_in);
const payload = JSON.parse(decodeURIComponent(escape(atob(jsonData.access_token.split('.')[1]))));
console.log(payload.name, new Date(payload.exp * 1000).toISOString());

//// login_modern
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"data\":{\"accessToken\":\"abc.def.ghi\",\"refreshToken\":\"r1\",\"roles\":[\"admin\",\"user\"]}}"}
pm.test("Đăng nhập thành công 🎉", function () {
    pm.response.to.have.status(200);
    pm.response.to.be.ok;
    pm.response.to.be.json;
    const { data } = pm.response.json();
    pm.expect(data).to.be.an('object').that.has.all.keys('accessToken', 'refreshToken', 'roles');
    pm.expect(data.accessToken).to.be.a('string').and.not.empty;
    pm.expect(data.roles).to.include.members(['admin']);
    pm.collectionVariables.set('accessToken', data.accessToken);
    pm.environment.set('roles', JSON.stringify(data.roles));
});
pm.test("Response time is less than 5000ms", () => { pm.expect(pm.response.responseTime).to.be.below(5000); });
pm.test("Content-Type is present", () => { pm.response.to.have.header("Content-Type"); });

//// hmac_signature
//: phase: "prerequest"
//: environment: {"apiKey":"key-1","apiSecret":"s3cr3t"}
//: request: {"method":"POST","url":"__BASE__/x?b=2&a=1","header":[{"key":"Content-Type","value":"application/json"}],"body":{"mode":"raw","raw":"{\"số lượng\": 5}"}}
const ts = '1700000000';
const body = pm.request.body.raw;
const path = pm.request.url.getPath();
const query = pm.request.url.query.all().sort((a, b) => a.key.localeCompare(b.key)).map(q => q.key + '=' + q.value).join('&');
const toSign = [pm.request.method, path, query, ts, CryptoJS.SHA256(body).toString(CryptoJS.enc.Hex)].join('\n');
const sig = CryptoJS.enc.Base64.stringify(CryptoJS.HmacSHA256(toSign, pm.environment.get('apiSecret')));
pm.request.headers.add({ key: 'X-Signature', value: sig });
pm.request.headers.upsert({ key: 'X-Timestamp', value: ts });
pm.environment.set('sig', sig);
console.log(toSign, sig);

//// hmac_wordarray_key
//: phase: "prerequest"
var key = CryptoJS.enc.Utf8.parse('mật khẩu');
var h = CryptoJS.HmacSHA512('dữ liệu', key);
console.log(h.toString(), h.words.length, h.sigBytes);
console.log(CryptoJS.HmacMD5('a', 'b') + '');
console.log(CryptoJS.algo.HMAC.create(CryptoJS.algo.SHA256, 'k').update('a').update('b').finalize().toString());

//// aws_like_nested_hmac
//: phase: "prerequest"
var kDate = CryptoJS.HmacSHA256('20230101', 'AWS4' + 'secret');
var kRegion = CryptoJS.HmacSHA256('us-east-1', kDate);
var kService = CryptoJS.HmacSHA256('s3', kRegion);
var kSigning = CryptoJS.HmacSHA256('aws4_request', kService);
console.log(CryptoJS.HmacSHA256('str', kSigning).toString(CryptoJS.enc.Hex));

//// aes_encrypt_body
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"raw","raw":"{\"pin\":\"1234\"}"}}
const key = CryptoJS.enc.Utf8.parse('0123456789abcdef'), iv = CryptoJS.enc.Utf8.parse('abcdef9876543210');
const enc = CryptoJS.AES.encrypt(pm.request.body.raw, key, { iv, mode: CryptoJS.mode.CBC, padding: CryptoJS.pad.Pkcs7 });
pm.request.body.update({ mode: 'raw', raw: JSON.stringify({ data: enc.toString() }), options: { raw: { language: 'json' } } });
console.log(enc.ciphertext.toString(CryptoJS.enc.Base64), enc.key.toString(), enc.iv.toString());
console.log(CryptoJS.AES.decrypt(enc.toString(), key, { iv }).toString(CryptoJS.enc.Utf8));

//// md5_sorted_params
//: phase: "prerequest"
//: request: {"method":"POST","url":"__BASE__/x","body":{"mode":"urlencoded","urlencoded":[{"key":"b","value":"2"},{"key":"a","value":"1"},{"key":"sign","value":""}]}}
var params = pm.request.body.urlencoded.toObject();
var s = Object.keys(params).filter(k => k !== 'sign').sort().map(k => k + '=' + params[k]).join('&') + '&key=xyz';
pm.request.body.urlencoded.upsert({ key: 'sign', value: CryptoJS.MD5(s).toString().toUpperCase() });
console.log(s, pm.request.body.toString());

//// iterate_list
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"items\":[{\"id\":1,\"price\":10.5,\"tags\":[\"a\"]},{\"id\":2,\"price\":0,\"tags\":[]},{\"id\":3,\"price\":-1,\"tags\":null}]}"}
const items = pm.response.json().items;
items.forEach((item, i) => {
  pm.test('item ' + (i + 1) + ' có giá hợp lệ', () => { pm.expect(item.price, 'giá của ' + item.id).to.be.at.least(0); });
  pm.test('item ' + (i + 1) + ' có tags', () => { pm.expect(item).to.have.property('tags').that.is.an('array'); });
});
for (const { id } of items) pm.expect(id).to.be.a('number');
pm.environment.set('ids', items.map(i => i.id).join(','));
pm.environment.set('firstItem', items[0]);

//// for_in_and_each
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"[{\"k\":\"x\"},{\"k\":\"y\"}]"}
var data = pm.response.json();
for (var i in data) { console.log(i, data[i].k); }
_.each(data, function (v, k) { console.log(k, v); });
_.forEach({ a: 1, b: 2 }, (v, k) => console.log(k, v));
var found = _.find(data, { k: 'y' }); console.log(found, _.findIndex(data, { k: 'y' }));

//// tv4_schema
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"name\":\"x\",\"age\":\"12\"}"}
var schema = { type: 'object', properties: { name: { type: 'string' }, age: { type: 'integer' } }, required: ['name', 'age'] };
var result = tv4.validateResult(pm.response.json(), schema);
console.log(result.valid, result.error.message, result.error.dataPath, result.missing);
pm.test('Schema is valid', function () { pm.expect(tv4.validate(pm.response.json(), schema)).to.be.true; });
tests['schema'] = tv4.validate({ name: 'a', age: 1 }, schema);

//// json_schema_assert
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"name\":\"x\",\"age\":\"12\",\"extra\":1}"}
const schema = { $schema: 'http://json-schema.org/draft-07/schema#', type: 'object', additionalProperties: false, properties: { name: { type: 'string', minLength: 2 }, age: { type: 'integer' } }, required: ['name', 'id'] };
pm.test('schema', () => pm.response.to.have.jsonSchema(schema));
pm.test('schema expect', () => pm.expect(pm.response.json()).to.have.jsonSchema({ type: 'object' }));
pm.test('schema not', () => pm.response.to.not.have.jsonSchema(schema));

//// ajv_manual
var Ajv = require('ajv'), ajv = new Ajv({ logger: console, allErrors: true }), schema = { properties: { alpha: { type: 'boolean' }, d: { format: 'date-time' } } };
pm.test('alpha is true', function () { pm.expect(ajv.validate(schema, { alpha: true })).to.be.true; });
pm.test('alpha is false', function () { pm.expect(ajv.validate(schema, { alpha: 123, d: 'x' }), JSON.stringify(ajv.errors)).to.be.true; });

//// pagination_done
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"next\":null}"}
if (!pm.response.json().next) { pm.execution.setNextRequest(null); }
pm.environment.clear();

//// send_request_chain
//: phase: "prerequest"
//: environment: {"clientId":"id","clientSecret":"sec ret&1"}
//: replies: {"/token":{"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"access_token\":\"T1\",\"expires_in\":60}"},"/me":{"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"id\":7}"}}
pm.sendRequest({
  url: '__BASE__/token', method: 'POST',
  header: { 'Accept': 'application/json', 'Content-Type': 'application/x-www-form-urlencoded' },
  body: { mode: 'urlencoded', urlencoded: [ { key: 'grant_type', value: 'client_credentials' }, { key: 'client_id', value: pm.environment.get('clientId') }, { key: 'client_secret', value: pm.environment.get('clientSecret') }, { key: 'x', value: 'n', disabled: true } ] }
}, function (err, res) {
  if (err) { console.log(err); return; }
  const token = res.json().access_token;
  pm.environment.set('token', token);
  pm.sendRequest({ url: '__BASE__/me', header: ['Authorization: Bearer ' + token, 'X-A: b:c'] }, (e2, r2) => {
    pm.test('me ok', () => { pm.expect(e2).to.equal(null); pm.expect(r2).to.have.property('code', 200); pm.expect(r2.json().id).to.eql(7); });
    pm.request.headers.add({ key: 'Authorization', value: 'Bearer ' + token });
  });
});

//// send_request_token_cache
//: phase: "prerequest"
//: environment: {"tokenExpiry":"1000","token":"old"}
//: replies: {"/token":{"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"token\":\"new\"}"}}
const expiry = pm.environment.get('tokenExpiry');
let refresh = true;
if (!expiry || !pm.environment.get('token')) console.log('Token or expiry date are missing');
else if (expiry <= new Date().getTime()) console.log('Token is expired');
else refresh = false;
if (refresh === true) {
  const echoPostRequest = { url: '__BASE__/token', method: 'POST', header: 'Content-Type:application/json', body: { mode: 'application/json', raw: JSON.stringify({ u: 1 }) } };
  pm.sendRequest(echoPostRequest, function (err, res) { console.log(err ? err : res.json()); if (err === null) { pm.environment.set('token', res.json().token); } });
}

//// send_request_loop_promises
//: phase: "prerequest"
//: replies: {"/i/1":{"status":200,"body":"1"},"/i/2":{"status":500,"body":"2"},"/i/3":{"status":204,"body":""}}
const urls = [1, 2, 3, 4].map(i => '__BASE__/i/' + i);
const rs = await Promise.all(urls.map(u => pm.sendRequest(u)));
console.log(rs.map(r => r.code + ':' + r.text()));
for (const u of urls) { const r = await pm.sendRequest(u); console.log(r.code); if (r.code === 500) break; }

//// send_request_formdata
//: phase: "prerequest"
//: replies: {"/f":{"status":200,"body":"ok"}}
await pm.sendRequest({ url: '__BASE__/f', method: 'POST', body: { mode: 'formdata', formdata: [{ key: 'tên', value: 'giá trị' }, { key: 'b', value: 1 }] } });
await pm.sendRequest({ url: '__BASE__/f', method: 'PUT', header: [{ key: 'A', value: '1' }, { key: 'A', value: '2' }], body: 'plain text' });
await pm.sendRequest({ url: '__BASE__/f', method: 'POST', body: { mode: 'graphql', graphql: { query: '{ a }', variables: '{}' } } });

//// xml_response
//: reply: {"status":200,"headers":[["Content-Type","text/xml"]],"body":"<?xml version=\"1.0\"?><soap:Envelope xmlns:soap=\"http://schemas.xmlsoap.org/soap/envelope/\"><soap:Body><GetUserResponse><User id=\"5\"><Name>Trần &amp; Lê</Name><Email/></User><User id=\"6\"><Name><![CDATA[<b>]]></Name></User></GetUserResponse></soap:Body></soap:Envelope>"}
var json = xml2Json(responseBody);
console.log(json);
const users = json['soap:Envelope']['soap:Body'].GetUserResponse.User;
pm.test('users', () => { pm.expect(users).to.have.lengthOf(2); pm.expect(users[0].Name).to.equal('Trần & Lê'); pm.expect(users[1].$.id).to.equal('6'); });

//// xml_broken
//: reply: {"status":500,"headers":[["Content-Type","text/html"]],"body":"<html><body>Lỗi<br></body>"}
try { console.log(xml2Json(responseBody)); } catch (e) { console.log(e.name, e.message); }

//// xml2js_options
const xml2js = require('xml2js');
const parser = new xml2js.Parser({ explicitArray: false, ignoreAttrs: true, tagNameProcessors: [xml2js.processors.stripPrefix] });
parser.parseString('<a:r xmlns:a="u"><a:i x="1">1</a:i><a:i>2</a:i></a:r>', (e, r) => console.log(e, r));
const p = await xml2js.parseStringPromise('<a><b>1</b></a>'); console.log(p);

//// csv_response
//: reply: {"status":200,"headers":[["Content-Type","text/csv; charset=utf-8"]],"body":"﻿id,tên,ghi chú\r\n1,\"Nguyễn, A\",\"dòng 1\ndòng 2\"\r\n2,B,\"nói \"\"chào\"\"\"\r\n"}
const parse = require('csv-parse/lib/sync');
const rows = parse(pm.response.text(), { columns: true, skip_empty_lines: true });
console.log(rows);
console.log(Object.keys(rows[0]).map(k => k.length));
pm.test('2 dòng', () => pm.expect(rows).to.have.length(2));

//// lodash3_chain
console.log(_([3, 1, 2]).sort().map(n => n * 2).value(), _.chain([1, 2, 3]).filter(n => n > 1).value(), _.sortByOrder([{ a: 1 }, { a: 3 }], ['a'], ['desc']), _.template('hi <%= u %>')({ u: 'x' }), _.padLeft('7', 3, '0'), _.size('abc'));

//// moment_in_expect
//: reply: {"status":200,"headers":[["Content-Type","application/json"]],"body":"{\"createdAt\":\"2024-05-01T00:00:00Z\"}"}
var moment = require('moment');
pm.test('ngày đúng định dạng', () => { pm.expect(moment(pm.response.json().createdAt, moment.ISO_8601, true).isValid()).to.be.true; pm.expect(moment.utc(pm.response.json().createdAt).year()).to.equal(2023); });

//// locale_strings
console.log((1234567.891).toLocaleString(), (0.5).toLocaleString(), (1e21).toLocaleString(), (-1234).toLocaleString('en-US'));
console.log(new Date(2024, 0, 5, 15, 4, 9).toLocaleDateString(), new Date(2024, 0, 5, 15, 4, 9).toLocaleTimeString(), new Date(2024, 0, 5, 0, 4, 9).toLocaleString());

//// locale_options
console.log((1234.5).toLocaleString('en-US', { minimumFractionDigits: 2 }), (1234.5).toLocaleString('en-US', { style: 'currency', currency: 'USD' }), (0.256).toLocaleString(undefined, { style: 'percent' }), (1234567).toLocaleString('vi-VN'), (1234567.5).toLocaleString('de-DE'));
console.log(new Date(2024, 0, 5).toLocaleDateString('en-GB'), new Date(2024, 0, 5).toLocaleDateString('vi-VN'), new Date(2024, 0, 5).toLocaleDateString('en-US', { month: 'long', day: 'numeric', year: 'numeric' }), new Date(2024, 0, 5).toLocaleDateString('en-US', { weekday: 'short' }));

//// locale_compare
console.log(['ế', 'a', 'z', 'Đ', 'd', 'B'].sort((a, b) => a.localeCompare(b)), 'a'.localeCompare('B'), 'a'.localeCompare('A'), 'résumé'.localeCompare('resume'), 'item10'.localeCompare('item9'), 'b'.localeCompare('a'));

//// lodash_everyday
const _l = require('lodash');
const users = [{ u: 'b', a: 36, on: true }, { u: 'f', a: 40, on: false }, { u: 'p', a: 1, on: true }];
console.log(_l.filter(users, 'on'), _l.sortBy(users, ['a']).map(x => x.u), _l.groupBy(users, 'on'), _l.keyBy(users, 'u').f.a);
console.log(_l.uniq([2, 1, 2]), _l.difference([2, 1], [2, 3]), _l.isEqual({ a: [1, { b: 2 }] }, { a: [1, { b: 2 }] }), _l.random(5, 5), _l.sumBy(users, 'a'));
console.log(_l.merge({ a: [{ b: 2 }] }, { a: [{ c: 3 }] }), _l.pick(users[0], ['u']), _l.omit(users[0], ['u']), _l.isEmpty({}), _l.kebabCase('Tên Người Dùng'));
console.log(_.where(users, { on: true }).length, _.trunc('một câu rất dài để cắt bớt đi nhé', 10), _.isEmpty(null), _.sum([1, 2]), _.includes([1], 1), _.uniq([1, 1]), _.random(1, 1));

//// moment_format
//: phase: "prerequest"
const moment = require('moment');
const t = moment.utc('2024-02-29T10:20:30');
pm.environment.set('d', t.format('DD/MM/YYYY HH:mm:ss'));
console.log(t.clone().add(1, 'year').format('YYYY-MM-DD'), t.clone().startOf('month').format(), t.clone().endOf('week').format('LLLL'), t.isBefore('2025-01-01'), t.diff(moment('2024-01-01'), 'days'));
console.log(moment('31/12/2023', 'DD/MM/YYYY').format('dddd, MMMM Do YYYY'), moment.utc('2024-01-01T00:00:00Z').unix(), moment('x').isValid(), moment.unix(0).utc().format('L LT'), moment.locale());
console.log(moment.utc('2024-01-01').fromNow(true) !== '', moment.duration(3661, 's').asMinutes(), t.toDate().getTime() === +t);
