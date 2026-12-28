// Auth types sent without waiting for a challenge: inheritance, variables, typed headers alongside, script edits.
import { script } from '../helpers.mjs';

const auth = (type, values) => ({ type, [type]: Object.entries(values).map(([key, value]) => ({ key, value })) });
const after = (...lines) => script('test', ...lines);
const get = (name, own, ...event) => ({ name, event, request: { method: 'GET', url: '__BASE__/a?q=1', ...own } });

export default [
  {
    name: 'after sending, pm.request.url includes params auth added',
    collection: {
      event: [after('console.log(pm.request.url.toString(), pm.request.url.query.toObject());')],
      item: [
        get('A', { auth: auth('apikey', { key: 'k', value: 'v', in: 'query' }) }),
        get('B', { auth: auth('oauth2', { accessToken: 'tok', addTokenTo: 'queryParams' }) }),
      ],
    },
  },
];
