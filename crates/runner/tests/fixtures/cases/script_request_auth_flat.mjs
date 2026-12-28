// Pre-request scripts edit auth: in place, replaced, removed, and auth inherited from the collection.
import { script } from '../helpers.mjs';
const edit = (name, code, auth) => ({
  name,
  event: [script('prerequest', ...[code].flat())],
  request: { method: 'GET', url: '__BASE__/a', ...(auth && { auth }) },
});

export default [
  {
    name: 'authorizeUsing takes an object with type and details on one level',
    collection: {
      item: [
        edit('basic', "pm.request.authorizeUsing({ type: 'basic', username: 'u', password: 'p' });"),
        edit('bearer', "pm.request.authorizeUsing({ type: 'bearer', token: 't' });"),
        edit('apikey', "pm.request.authorizeUsing({ type: 'apikey', key: 'X-Key', value: 'v', in: 'header' });"),
      ],
    },
  },
];
