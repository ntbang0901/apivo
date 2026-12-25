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
const environment = { base: '__BASE__', x: 'Hoa Lê' };

export default [
  {
    name: 'url có biến, chữ có dấu, dấu cách, dấu ngoặc: script thấy bản đã mã hóa như trên dây',
    environment,
    collection: {
      item: [
        see('biến', url, '{{base}}/{{x}}?q={{x}}'),
        see('gõ thẳng', url, '__BASE__/đường dẫn?q="x"&r=<y>&s=a+b&t=%20'),
      ],
    },
  },
  {
    name: 'khóa API gắn vào query cũng nằm trong url',
    collection: {
      auth: { type: 'apikey', apikey: [{ key: 'key', value: 'k' }, { key: 'value', value: 'khoa-gia' }, { key: 'in', value: 'query' }] },
      item: [see('a', url, '__BASE__/a?q=1')],
    },
  },
];
