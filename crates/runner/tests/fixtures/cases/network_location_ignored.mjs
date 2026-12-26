// Location mà không được đi theo.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.response.text());');
const goes = (value) => ({ status: 302, headers: value === undefined ? [] : [['Location', value]], body: 'đã chuyển' });
const arrived = { body: 'đến nơi' };

/** Mỗi Location là một request riêng, đều bắt đầu từ /x/y/<số>?z=1. */
const each = (locations, targets = []) => ({
  replies: { ...Object.fromEntries(targets.map((path) => [path, arrived])), ...Object.fromEntries(locations.map((value, at) => [`/x/y/${at}`, goes(value)])) },
  collection: { event: [show], item: locations.map((value, at) => ({ name: `"${value}"`, request: { method: 'GET', url: `__BASE__/x/y/${at}?z=1` } })) },
});

export default [
  { name: 'trống hoặc thiếu Location thì dừng ở đó', ...each(['', undefined, '   ']) },
  {
    name: 'Location ngoài 3xx thì không đi theo',
    replies: {
      '/a': { status: 200, headers: [['Location', '/b']], body: 'a' },
      '/c': { status: 201, headers: [['location', '/b']], body: 'c' },
      '/d': { status: 400, headers: [['location', '/b']], body: 'd' },
    },
    collection: { event: [show], item: ['a', 'c', 'd'].map((path) => ({ name: path, request: `__BASE__/${path}` })) },
  },
];
