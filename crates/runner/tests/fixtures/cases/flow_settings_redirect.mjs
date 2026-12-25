// protocolProfileBehavior đặt ở collection, folder, request và ở cài đặt cho cả lần chạy: cấp nào thắng.
// Phần lớn ca dùng disableBodyPruning vì nó chỉ thêm bớt body, không kéo theo request nào khác.
const settings = (values) => (values === undefined ? {} : { protocolProfileBehavior: values });
const visit = (name, url, values, method = 'GET') => ({ name, request: { method, url: `__BASE__${url}`, ...(method === 'POST' && { body: { mode: 'raw', raw: 'x' } }) }, ...settings(values) });
const folder = (name, item, values) => ({ name, item, ...settings(values) });
const redirect = (to, status = 302) => ({ status, headers: [['Location', to]] });

export default [
  {
    name: 'followRedirects tắt ở collection, bật lại ở request',
    replies: { '/di': redirect('/toi') },
    collection: { ...settings({ followRedirects: false }), item: [visit('A', '/di'), visit('B', '/di', { followRedirects: true })] },
  },
  {
    name: 'cài đặt cho cả lần chạy thua cài đặt trong collection',
    settings: { followRedirects: false },
    replies: { '/di': redirect('/toi') },
    collection: { item: [visit('A', '/di'), folder('F', [visit('B', '/di')], { followRedirects: true }), visit('C', '/di', {})] },
  },
  {
    name: 'maxRedirects vừa đủ thì tới nơi, thiếu một lần là lỗi',
    why: 'Postman không đặt mã cho lỗi này',
    ours: ({ networkErrors }) => networkErrors.forEach((error) => { error.code = 'ERR_TOO_MANY_REDIRECTS'; }),
    replies: { '/1': redirect('/2'), '/2': redirect('/het') },
    collection: { ...settings({ maxRedirects: 1 }), item: [visit('A', '/1'), visit('B', '/1', { maxRedirects: 2 }), visit('C', '/1', { maxRedirects: 0 })] },
  },
  {
    name: 'followOriginalHttpMethod và removeRefererHeaderOnRedirect đặt ở folder',
    replies: { '/a': redirect('/toi') },
    collection: {
      item: [visit('A', '/a', undefined, 'POST'), folder('F', [visit('B', '/a', undefined, 'POST')], { followOriginalHttpMethod: true, removeRefererHeaderOnRedirect: true })],
    },
  },
];
