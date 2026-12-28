// Post-response scripts look at pm.request and the legacy request variable: they must see what was sent, substituted.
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
    name: 'url with variables, accents, spaces, brackets: scripts see the encoded form as on the wire',
    environment,
    collection: {
      item: [
        see('biến', url, '{{base}}/{{x}}?q={{x}}'),
        see('gõ thẳng', url, '__BASE__/đường dẫn?q="x"&r=<y>&s=a+b&t=%20'),
      ],
    },
  },
  {
    name: 'an API key added to the query is in the url too',
    collection: {
      auth: { type: 'apikey', apikey: [{ key: 'key', value: 'k' }, { key: 'value', value: 'khoa-gia' }, { key: 'in', value: 'query' }] },
      item: [see('a', url, '__BASE__/a?q=1')],
    },
  },
];
