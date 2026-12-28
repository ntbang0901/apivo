// Pre-request scripts edit url, query, headers, method; the request on the wire must match.
import { script } from '../helpers.mjs';

const edit = (name, code, request) => ({ name, event: [script('prerequest', ...[code].flat())], request });
const header = Object.entries({ 'X-One': '1', 'X-Two': '2', 'X-Three': '3' }).map(([key, value]) => ({ key, value }));

export default [
  {
    name: 'enable and disable headers with upsert and disabled',
    collection: {
      item: [
        edit('tắt', "pm.request.headers.upsert({ key: 'X-One', value: '1', disabled: true });", { method: 'GET', url: '__BASE__/a', header }),
        edit('bật', "pm.request.headers.upsert({ key: 'X-Off', value: '2', disabled: false });", {
          method: 'GET',
          url: '__BASE__/a',
          header: [{ key: 'X-Off', value: '1', disabled: true }],
        }),
      ],
    },
  },
  {
    name: 'header and query lists: insert at 0, assign pm.request.header, null values, assimilate with strings',
    collection: {
      item: [
        edit('header insert', "pm.request.headers.insert({ key: 'X-Dau', value: '0' }, 0);", { method: 'GET', url: '__BASE__/a', header }),
        edit('query insert', "pm.request.url.query.insert({ key: 'dau', value: '0' }, 0);", '__BASE__/a?a=1&b=2'),
        edit('gán header', "pm.request.header = [{ key: 'X-Moi', value: '1' }];", { method: 'GET', url: '__BASE__/a', header }),
        edit('null', "pm.request.headers.add({ key: 'X-Null', value: null });", '__BASE__/a'),
        edit('assimilate', "pm.request.url.query.assimilate('c=4');", '__BASE__/a?a=1'),
      ],
    },
  },
  {
    name: 'a script adds a header differing only in case from a typed one',
    collection: { item: [edit('add', "pm.request.headers.add({ key: 'x-one', value: 'moi' });", { method: 'GET', url: '__BASE__/a', header })] },
  },
];
