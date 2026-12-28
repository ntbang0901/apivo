// The pre-pm style: tests[...], postman.*, responseBody, request, data, iteration and libraries by bare name.
import { script } from '../helpers.mjs';

const get = (name, events, request = `__BASE__/${name}`) => ({
  name,
  event: Object.entries(events).map(([listen, code]) => script(listen, ...[code].flat())),
  request,
});
const json = { headers: [['Content-Type', 'application/json; charset=utf-8'], ['X-Id', '7'], ['Set-Cookie', 'sid=abc; Path=/']], body: '{"id":7,"name":"Hoa","items":[{"gia":3},{"gia":1}]}' };
const xml = { status: 404, reason: 'Not Found', headers: [['Content-Type', 'text/xml']], body: '<r><a x="1">1</a><a>2</a><b/></r>' };
const replies = { '/json': json, '/xml': xml };

export default [
  {
    name: 'methods SugarJS adds to arrays, strings, numbers and dates',
    collection: {
      item: [
        get('json', {
          test: [
            'const { items } = JSON.parse(responseBody);',
            "pm.test('mảng', () => { pm.expect(items.last().gia).to.equal(1); pm.expect(items.first().gia).to.equal(3); pm.expect([1, 1, 2].unique()).to.eql([1, 2]); pm.expect([1, 2].sum()).to.equal(3); });",
            "pm.test('chuỗi', () => { pm.expect('hoa'.capitalize()).to.equal('Hoa'); pm.expect('  '.isBlank()).to.equal(true); });",
            "pm.test('số', () => pm.expect((5).pad(3)).to.equal('005'));",
            "pm.test('ngày', () => { pm.expect(new Date(2020, 0, 31).format('{yyyy}-{MM}-{dd}')).to.equal('2020-01-31'); pm.expect(new Date(2020, 0, 31).addDays(1).getDate()).to.equal(1); });",
          ],
        }),
      ],
    },
    replies,
  },
  {
    name: 'SugarJS methods taking field names, date text, objects and strings in assertions',
    collection: {
      item: [
        get('json', {
          test: [
            'const { items } = JSON.parse(responseBody);',
            "console.log(items.sum('gia'), items.min('gia'), items.sortBy('gia'), items.groupBy('gia'), [1, [2]].flatten().add(3));",
            "console.log(new Date(2020, 0, 31).advance('1 month').format('{d} {Month} {yyyy}'), Date.create('2020-05-06 10:30').format('{12hr}:{mm}{tt}'));",
            "console.log((1234567.891).format(2), 'xin chào'.truncate(3), '{a}'.assign({ a: 'x' }), Object.merge({ a: 1 }, { b: 2 }), 'hi'.encodeBase64());",
            "pm.test('to trên chuỗi', () => { pm.response.text().to.exist; });",
          ],
        }),
      ],
    },
    replies,
  },
  {
    name: 'same-named functions written by the script are kept, before and after SugarJS is used',
    collection: {
      item: [
        get('json', {
          test: [
            "Array.prototype.last = function () { return 'của tôi'; };",
            "if (!Array.prototype.khac) Array.prototype.khac = () => 'khác';",
            "const list = [1, 2]; list.first = 'riêng';",
            'console.log(list.last(), list.khac(), list.first, [3].first(), Object.keys(list), [1, 2].last(), [1, 2].map((x) => x * 2));',
            "String.prototype.first = () => 'đè sau'; console.log('abc'.first(), 'abc'.last());",
            'const seen = []; for (const key in [1]) seen.push(key); console.log(seen);',
          ],
        }),
      ],
    },
    replies,
  },
  {
    name: 'later scripts see SugarJS methods an earlier script overrode or used',
    collection: {
      item: [
        get('json', {
          prerequest: "console.log([1, 2].last()); Array.prototype.first = () => 'đè'; String.prototype.capitalize = () => 'đè';",
          test: "console.log([1, 2].first(), 'hoa'.capitalize(), [1, 2].last(), [3, 1].sortBy(), Object.keys([1]));",
        }),
        get('xml', { test: "console.log([1, 2].first(), 'hoa'.capitalize(), [2, 3].sum(), 'a b'.words(), [1, 2].map((x) => x + 1));" }),
      ],
    },
    replies,
  },
  {
    name: 'assign pm.request.url an object with an array query, then add params',
    collection: {
      item: [
        get('json', {
          prerequest: "pm.request.url = { protocol: 'http', host: pm.request.url.host, port: pm.request.url.port, path: ['a'], query: [{ key: 'x', value: '1' }] }; pm.request.url.query.add({ key: 'y', value: '2' });",
        }),
      ],
    },
  },
];
