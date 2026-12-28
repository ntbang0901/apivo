// Parts of pm.request.url in test scripts: a URL without path, with #, with disabled params and path variables.
import { script } from '../helpers.mjs';

const { exec } = script(
  'test',
  'const { url } = pm.request;',
  'console.log(url.toString(), url.getPath(), url.getQueryString(), url.hash, url.query.count(), url.variables.count());',
  'console.log(url.toJSON());',
).script;
const see = (name, url) => ({
  name,
  environment: { x: 'á b' },
  collection: { item: [{ name: 'A', event: [script('test', ...exec)], request: { method: 'GET', url } }] },
});

export default [
  see('no path', '__BASE__'),
  see('accented text in path, query and after #', '__BASE__/ổ?q=a b&t=%20&r=x+y#c d'),
  see('disabled path variables and params', {
    raw: '__BASE__/:id/b?x={{x}}&tat=1',
    host: ['__BASE__'],
    path: [':id', 'b'],
    query: [{ key: 'x', value: '{{x}}' }, { key: 'tat', value: '1', disabled: true }, { key: 'rong', value: '' }, { key: 'khong', value: null }],
    variable: [{ key: 'id', value: '{{x}}' }],
  }),
  see('uppercase address that cannot connect', 'HTTP://LocalHost:1/A?B'),
];
