// Script chạy sau khi gửi nhìn pm.request và biến request kiểu cũ: phải thấy đúng cái đã gửi, đã thay biến.
import { script } from '../helpers.mjs';

const see = (name, code, request, ...before) => ({
  name,
  event: [...(before.length ? [script('prerequest', ...before)] : []), script('test', ...[code].flat())],
  request,
});
const url = [
  'const { url } = pm.request;',
  'console.log(url.toString());',
  'console.log(url.path, url.getPath(), url.getQueryString(), url.query.map(({ key, value }) => [key, value]));',
  'console.log(request.url);',
];
const host = { host: ['{{base}}'] };
const environment = { base: '__BASE__', x: 'Hoa Lê' };

export default [
  {
    name: 'url không có gì phải mã hóa',
    environment,
    collection: { item: [see('a', url, '__BASE__/a/b?q=1&r='), see('b', url, '{{base}}/a?q={{base}}')] },
  },
  {
    name: 'url có biến đường dẫn và ô query đang tắt',
    environment,
    collection: {
      item: [
        see('a', url, {
          method: 'GET',
          url: {
            raw: '{{base}}/nguoi/:id?q=1',
            ...host,
            path: ['nguoi', ':id'],
            query: [{ key: 'q', value: '1' }, { key: 'tat', value: '2', disabled: true }],
            variable: [{ key: 'id', value: '7' }],
          },
        }),
      ],
    },
  },
  {
    name: 'method, header đã gõ và body sau khi thay biến',
    environment,
    collection: {
      item: [
        see(
          'raw',
          [
            "console.log(pm.request.method, pm.request.headers.get('X-Ten'), pm.request.headers.has('X-Tat'), pm.request.body.mode, pm.request.body.raw);",
            "console.log(request.method, request.name, request.headers['X-Ten'], request.data);",
          ],
          {
            method: 'POST',
            url: '__BASE__/a',
            header: [{ key: 'X-Ten', value: 't-{{thu}}' }, { key: 'X-Tat', value: '1', disabled: true }],
            body: { mode: 'raw', raw: '{"ten": "{{x}}"}', options: { raw: { language: 'json' } } },
          },
          "pm.variables.set('thu', 'hai');",
        ),
        see('urlencoded', 'console.log(pm.request.body.urlencoded.toObject(), String(pm.request.body), request.data);', {
          method: 'POST',
          url: '__BASE__/a',
          body: { mode: 'urlencoded', urlencoded: [{ key: 'a', value: '{{x}}' }, { key: 'b', value: '1', disabled: true }] },
        }),
        see('formdata', 'console.log(pm.request.body.formdata.map(({ key, value }) => [key, value]), request.data);', {
          method: 'POST',
          url: '__BASE__/a',
          body: { mode: 'formdata', formdata: [{ key: 'a', value: '{{x}}', type: 'text' }, { key: 'a', value: 'hai', type: 'text' }] },
        }),
      ],
    },
  },
  {
    name: 'script thấy cả Content-Type tự thêm cho urlencoded và form-data',
    why: 'Postman thiếu đúng header này trong pm.request.headers dù trên dây có gửi',
    ours: ({ console }) => {
      console[0][1] = 'application/x-www-form-urlencoded';
      console[1][1] = 'multipart/form-data';
    },
    collection: {
      item: ['urlencoded', 'formdata'].map((mode) =>
        see(mode, "console.log(pm.request.headers.get('Content-Type')?.split(';')[0]);", {
          method: 'POST',
          url: '__BASE__/a',
          body: { mode, [mode]: [{ key: 'a', value: '1', type: 'text' }] },
        }),
      ),
    },
  },
  {
    name: 'script sau khi gửi sửa pm.request thì không đổi request nào, và gửi lại được chính pm.request',
    environment,
    collection: {
      auth: { type: 'bearer', bearer: [{ key: 'token', value: 'chung' }] },
      item: [
        see(
          'a',
          [
            "pm.sendRequest(pm.request, (error, response) => { console.log(error, response.code); });",
            "pm.request.method = 'DELETE'; pm.request.url = '__BASE__/khac';",
          ],
          { method: 'POST', url: '{{base}}/a?q=1', header: [{ key: 'X-Base', value: '{{base}}' }], body: { mode: 'raw', raw: '{{x}}' } },
        ),
        see('b', 'console.log(pm.request.method, pm.request.url.getPath());', '__BASE__/b'),
      ],
    },
  },
];
