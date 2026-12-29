import {
  blankBody,
  blankCollection,
  blankEnvironment,
  blankField,
  blankFolder,
  blankRequest,
} from '../../src/state/blank';
import type { TestWorkspace } from './app';

/** Sample data like a real project: one collection with folders, a few requests and three environments. */
export async function fillSample({ add, call }: TestWorkspace, server: string) {
  const variable = (name: string, value: string, secret = false) => ({
    name,
    value: secret ? null : value,
    description: '',
    secret,
    enabled: true,
  });
  const collection = await add({
    kind: 'collection',
    ...blankCollection('API cửa hàng'),
    description: 'Mọi API của cửa hàng sách.',
    headers: [blankField({ name: 'X-Client', value: 's1post' })],
    auth: { type: 'bearer', token: '{{token}}' },
    variables: [variable('host', server), variable('page', '1')],
  });
  const books = await add({ kind: 'folder', ...blankFolder('Sách') }, { parent: collection });
  const list = await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Danh sách sách',
        url: '{{host}}/books',
        params: [
          blankField({ name: 'page', value: '{{page}}', description: 'Trang đang xem' }),
          blankField({ name: 'size', value: '20' }),
          blankField({ name: 'debug', value: '1', enabled: false }),
        ],
        scripts: {
          beforeRequest: '',
          afterResponse: [
            "pm.test('Trả về 200', () => pm.response.to.have.status(200));",
            "pm.test('Có ít nhất một cuốn', () => {",
            '  pm.expect(pm.response.json().items).to.not.be.empty;',
            '});',
            "pm.test('Giá đầu tiên là 1', () => pm.expect(pm.response.json().items[0].price).to.eql(1));",
          ].join('\n'),
        },
      }),
    },
    { parent: books },
  );
  const create = await add(
    {
      kind: 'request',
      ...blankRequest({
        name: 'Thêm sách',
        method: 'POST',
        url: '{{host}}/books',
        body: {
          ...blankBody(),
          type: 'json',
          text: '{\n  "title": "Nhật ký trong tù",\n  "price": {{price}},\n  "tags": ["thơ"]\n}',
        },
      }),
    },
    { parent: books },
  );
  for (const [method, name] of [
    ['PUT', 'Sửa sách'],
    ['PATCH', 'Đổi giá'],
    ['DELETE', 'Xóa sách'],
  ] as const) {
    await add(
      { kind: 'request', ...blankRequest({ name, method, url: '{{host}}/books/:id' }) },
      { parent: books },
    );
  }
  const login = await add(
    { kind: 'request', ...blankRequest({ name: 'Đăng nhập', url: '{{host}}/login' }) },
    { parent: collection },
  );
  const environment = async (name: string, color: string, extended: string | null = null) =>
    add({
      kind: 'environment',
      ...blankEnvironment(name),
      color,
      extends: extended,
      variables: [variable('price', '99000'), variable('token', '', true)],
    });
  const local = await environment('Máy tôi', '#2a9957');
  const production = await environment('Production', '#e5484d', local);
  await call('variables.set', { scope: local, name: 'token', value: 'bi-mat-1', secret: true });
  return { collection, books, list, create, login, local, production };
}
