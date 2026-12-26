// protocolProfileBehavior đặt ở collection, folder, request và ở cài đặt cho cả lần chạy: cấp nào thắng.
// Phần lớn ca dùng disableBodyPruning vì nó chỉ thêm bớt body, không kéo theo request nào khác.
const PRUNE = { disableBodyPruning: false };
const KEEP = { disableBodyPruning: true };
const settings = (values) => (values === undefined ? {} : { protocolProfileBehavior: values });
/** GET có body: body chỉ được gửi khi bật disableBodyPruning. */
const get = (name, values) => ({ name, request: { method: 'GET', url: `__BASE__/${name}`, body: { mode: 'raw', raw: 'có body' } }, ...settings(values) });
const visit = (name, url, values, method = 'GET') => ({ name, request: { method, url: `__BASE__${url}`, ...(method === 'POST' && { body: { mode: 'raw', raw: 'x' } }) }, ...settings(values) });
const folder = (name, item, values) => ({ name, item, ...settings(values) });

export default [
  {
    name: 'request thắng folder, folder trong thắng folder ngoài, folder thắng collection',
    collection: {
      ...settings(KEEP),
      item: [
        get('A'),
        get('B', PRUNE),
        folder('F', [get('C'), get('D', KEEP), folder('G', [get('E'), get('H', PRUNE)], KEEP), folder('I', [get('K')])], PRUNE),
      ],
    },
  },
  {
    name: 'mỗi khóa kế thừa riêng',
    collection: {
      ...settings({ ...KEEP, disableUrlEncoding: true }),
      item: [
        folder('F', [{ ...get('A'), request: { ...get('A').request, url: '__BASE__/a?x=[1]"' } }], { disabledSystemHeaders: { 'cache-control': true } }),
        { ...get('B', { disableUrlEncoding: false }), request: { ...get('B').request, url: '__BASE__/b?x=[1]"' } },
      ],
    },
  },
  {
    name: 'disabledSystemHeaders của request thay hẳn của collection, không gộp',
    collection: {
      ...settings({ disabledSystemHeaders: { accept: true, 'cache-control': true } }),
      item: [get('A'), get('B', { disabledSystemHeaders: { 'accept-encoding': true } }), get('C', { disabledSystemHeaders: {} })],
    },
  },
  {
    name: 'tắt cookie ở folder thì trong folder không gửi và không lưu',
    replies: { '/dat': { headers: [['Set-Cookie', 'a=1; Path=/']] }, '/dat2': { headers: [['Set-Cookie', 'b=2; Path=/']] } },
    collection: { item: [visit('A', '/dat'), folder('F', [visit('B', '/dat2'), visit('C', '/c')], { disableCookies: true }), visit('D', '/d')] },
  },
  {
    name: 'khóa lạ và object rỗng không đổi gì',
    collection: { ...settings({ ...KEEP, khóaLạ: { a: 1 } }), item: [get('A', {}), folder('F', [get('B', { khóaKhác: [] })], {})] },
  },
  {
    name: 'null ở một khóa là tắt, protocolProfileBehavior null thì theo collection',
    collection: { ...settings(KEEP), item: [get('A', { disableBodyPruning: null }), { ...get('B'), protocolProfileBehavior: null }] },
  },
];
