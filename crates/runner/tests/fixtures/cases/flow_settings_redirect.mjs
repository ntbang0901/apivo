// protocolProfileBehavior on collection, folder, request and run-wide settings: which level wins.
// Most cases use disableBodyPruning since it only adds or removes a body, involving no other request.
const settings = (values) => (values === undefined ? {} : { protocolProfileBehavior: values });
const visit = (name, url, values, method = 'GET') => ({ name, request: { method, url: `__BASE__${url}`, ...(method === 'POST' && { body: { mode: 'raw', raw: 'x' } }) }, ...settings(values) });
const folder = (name, item, values) => ({ name, item, ...settings(values) });
const redirect = (to, status = 302) => ({ status, headers: [['Location', to]] });

export default [
  {
    name: 'followRedirects off on the collection, on again on the request',
    replies: { '/di': redirect('/toi') },
    collection: { ...settings({ followRedirects: false }), item: [visit('A', '/di'), visit('B', '/di', { followRedirects: true })] },
  },
  {
    name: 'run-wide settings lose to settings in the collection',
    settings: { followRedirects: false },
    replies: { '/di': redirect('/toi') },
    collection: { item: [visit('A', '/di'), folder('F', [visit('B', '/di')], { followRedirects: true }), visit('C', '/di', {})] },
  },
  {
    name: 'just enough maxRedirects arrives, one fewer fails',
    why: 'Postman sets no code for this error',
    ours: ({ networkErrors }) => networkErrors.forEach((error) => { error.code = 'ERR_TOO_MANY_REDIRECTS'; }),
    replies: { '/1': redirect('/2'), '/2': redirect('/het') },
    collection: { ...settings({ maxRedirects: 1 }), item: [visit('A', '/1'), visit('B', '/1', { maxRedirects: 2 }), visit('C', '/1', { maxRedirects: 0 })] },
  },
  {
    name: 'followOriginalHttpMethod and removeRefererHeaderOnRedirect set on a folder',
    replies: { '/a': redirect('/toi') },
    collection: {
      item: [visit('A', '/a', undefined, 'POST'), folder('F', [visit('B', '/a', undefined, 'POST')], { followOriginalHttpMethod: true, removeRefererHeaderOnRedirect: true })],
    },
  },
];
