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
    name: 'tests[...]: passed by truthiness, reassigning takes the last value, listed after pm.test, not carried to the next request',
    collection: {
      item: [
        get('json', {
          test: [
            "tests['mã 200'] = responseCode.code === 200; tests['có tên'] = responseBody.has('Hoa'); tests['nhanh'] = responseTime < 60000;",
            "tests['số 0'] = 0; tests['chuỗi'] = 'x'; tests['rỗng'] = ''; tests['thiếu'] = undefined; tests['đổi ý'] = true;",
            "pm.test('kiểu mới', () => {}); tests['đổi ý'] = false;",
          ],
        }),
        get('xml', { test: "console.log(Object.keys(tests)); tests['trước lỗi'] = true; throw new Error('hỏng');" }),
      ],
    },
    replies,
  },
  {
    name: 'responseBody, responseCode, getResponseHeader, getResponseCookie, xml2Json',
    collection: {
      item: [
        get('json', {
          prerequest: 'console.log(typeof responseBody, typeof responseCode, typeof tests, iteration, data);',
          test: [
            "console.log(JSON.parse(responseBody).id, responseCode.code, responseCode.name, typeof responseTime, responseHeaders['X-Id']);",
            "console.log(postman.getResponseHeader('x-id'), postman.getResponseCookie('sid').value, responseCookies.map(({ name, value }) => [name, value]));",
          ],
        }),
        get('xml', { test: 'console.log(responseCode.code, xml2Json(responseBody), xml2Json("<hỏng"));' }),
      ],
    },
    replies,
  },
  {
    name: 'postman.set, get, clear variables; direct environment and globals edits are not saved',
    environment: { cũ: '1' },
    globals: { cũ: '2' },
    collection: {
      item: [
        get(
          'a',
          {
            prerequest: [
              "postman.setEnvironmentVariable('số', 5); postman.setGlobalVariable('đối tượng', { a: 1 });",
              "console.log(environment.số, typeof postman.getEnvironmentVariable('số'), postman.getGlobalVariable('đối tượng'), environment.cũ, environment.thiếu);",
            ],
            test: ["postman.clearEnvironmentVariable('cũ'); environment.gán = 'x'; globals.gán = 'y';", "console.log(environment.cũ, pm.environment.get('gán'), pm.globals.get('gán'));"],
          },
          '__BASE__/a?n={{số}}',
        ),
        get('b', { test: ['console.log(environment, globals); postman.clearGlobalVariables(); console.log(globals, pm.globals.toObject());'] }),
        get('c', { test: ['postman.clearEnvironmentVariables(); console.log(environment, globals);'] }),
      ],
    },
  },
  {
    name: 'data and iteration across several iterations; editing data has no effect',
    data: [{ ten: 'Hoa', so: 1 }, { ten: 'Lan', so: 2 }],
    collection: {
      item: [
        get(
          'a',
          { prerequest: "console.log(iteration, data.ten, data['so'] + 1); data.ten = 'sửa'; data.moi = 1;", test: "console.log(data, pm.iterationData.get('ten'));" },
          '__BASE__/a?ten={{ten}}&moi={{moi}}',
        ),
      ],
    },
  },
  {
    name: 'lodash, CryptoJS, cheerio, tv4 used by bare name, and the old type coercion of first-generation collections',
    collection: {
      item: [
        get('json', {
          test: [
            "const body = JSON.parse(responseBody); console.log(_.pluck(body.items, 'gia'), _.sortBy(body.items, 'gia')[0].gia, _.contains([1, 2], 2));",
            "console.log(CryptoJS.MD5('a').toString(), CryptoJS.HmacSHA256('a', 'k').toString(CryptoJS.enc.Base64), btoa('abc'), atob('YWJj'));",
            "tests['schema'] = tv4.validate(body, { required: ['id'], properties: { id: { type: 'integer' } } }); tests['schema sai'] = tv4.validate(body, { required: ['khong_co'] });",
          ],
        }),
        get('xml', { test: "const $ = cheerio.load(responseBody, { xmlMode: true }); console.log($('a').length, $('a').first().attr('x'));" }),
      ],
    },
    replies,
  },
  {
    name: 'setGlobalVariable and setEnvironmentVariable keep false, 0 and empty string, the rest become strings',
    collection: {
      item: [
        get('a', {
          test: [
            "const values = { a: false, b: 0, c: '', d: 1, e: true, f: null, g: undefined, h: [1, 2] };",
            'for (const [key, value] of Object.entries(values)) { postman.setGlobalVariable(key, value); postman.setEnvironmentVariable(key, value); }',
            "for (const key of Object.keys(values)) console.log(key, pm.globals.get(key), environment[key], pm.environment.get(key) ? 'bật' : 'tắt');",
          ],
        }),
      ],
    },
  },
];
