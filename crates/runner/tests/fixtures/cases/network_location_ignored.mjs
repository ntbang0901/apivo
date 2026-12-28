// Locations that must not be followed.
import { script } from '../helpers.mjs';

const show = script('test', 'console.log(pm.info.requestName, pm.response.text());');
const goes = (value) => ({ status: 302, headers: value === undefined ? [] : [['Location', value]], body: 'đã chuyển' });
const arrived = { body: 'đến nơi' };

/** Each Location is its own request, all starting from /x/y/<number>?z=1. */
const each = (locations, targets = []) => ({
  replies: { ...Object.fromEntries(targets.map((path) => [path, arrived])), ...Object.fromEntries(locations.map((value, at) => [`/x/y/${at}`, goes(value)])) },
  collection: { event: [show], item: locations.map((value, at) => ({ name: `"${value}"`, request: { method: 'GET', url: `__BASE__/x/y/${at}?z=1` } })) },
});

export default [
  { name: 'an empty or missing Location stops there', ...each(['', undefined, '   ']) },
  {
    name: 'Location outside 3xx is not followed',
    replies: {
      '/a': { status: 200, headers: [['Location', '/b']], body: 'a' },
      '/c': { status: 201, headers: [['location', '/b']], body: 'c' },
      '/d': { status: 400, headers: [['location', '/b']], body: 'd' },
    },
    collection: { event: [show], item: ['a', 'c', 'd'].map((path) => ({ name: path, request: `__BASE__/${path}` })) },
  },
];
