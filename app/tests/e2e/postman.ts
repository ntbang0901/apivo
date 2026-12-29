import { crc32 } from 'node:zlib';

/** A v2.1 collection as Postman exports it: folders, scripts, examples and a secret variable. */
export const shopCollection = (server: string, name = 'Cửa hàng 😀') => ({
  info: {
    _postman_id: '0f0a3f0e-6a53-4b57-8f0e-2f6f6a6d1c11',
    name,
    schema: 'https://schema.getpostman.com/json/collection/v2.1.0/collection.json',
  },
  variable: [
    { key: 'host', value: server },
    { key: 'khoa', value: 'gia-tri-that', type: 'secret' },
  ],
  item: [
    {
      name: 'Sách',
      item: [
        {
          name: 'Danh sách sách',
          request: {
            method: 'GET',
            header: [{ key: 'X-Khoa', value: '{{khoa}}' }],
            url: {
              raw: '{{host}}/books?page=1',
              host: ['{{host}}'],
              path: ['books'],
              query: [{ key: 'page', value: '1' }],
            },
          },
          event: [
            {
              listen: 'test',
              script: {
                type: 'text/javascript',
                exec: ["pm.test('Trả về 200', () => pm.response.to.have.status(200));"],
              },
            },
          ],
          response: [
            {
              name: 'Có hai cuốn',
              originalRequest: { method: 'GET', header: [], url: '{{host}}/books' },
              status: 'OK',
              code: 200,
              header: [{ key: 'Content-Type', value: 'application/json' }],
              body: '{"total": 2}',
            },
          ],
        },
      ],
    },
    {
      name: 'Đăng nhập',
      request: { method: 'POST', header: [], url: '{{host}}/login' },
      response: [],
    },
  ],
});

export const localEnvironment = (values: Record<string, string>, name = 'Máy tôi') => ({
  id: '5b0c9c7a-93d1-4a52-9d4b-0f7a3b1c2d3e',
  name,
  values: Object.entries(values).map(([key, value]) => ({ key, value, enabled: true })),
  _postman_variable_scope: 'environment',
});

/** An uncompressed ZIP, enough for the sample files. */
export function zip(files: Record<string, unknown>): Buffer {
  const parts: Buffer[] = [];
  const directory: Buffer[] = [];
  let at = 0;
  for (const [path, value] of Object.entries(files)) {
    const name = Buffer.from(path);
    const content = Buffer.from(typeof value === 'string' ? value : JSON.stringify(value));
    const facts = Buffer.alloc(26);
    facts.writeUInt16LE(20, 0);
    facts.writeUInt16LE(0x0800, 2);
    facts.writeUInt32LE(crc32(content), 10);
    facts.writeUInt32LE(content.length, 14);
    facts.writeUInt32LE(content.length, 18);
    facts.writeUInt16LE(name.length, 22);
    const place = Buffer.alloc(14);
    place.writeUInt32LE(at, 10);
    const entry = Buffer.concat([Buffer.from('PK\x03\x04'), facts, name, content]);
    directory.push(Buffer.from('PK\x01\x02\x14\x00'), facts, place, name);
    parts.push(entry);
    at += entry.length;
  }
  const list = Buffer.concat(directory);
  const end = Buffer.alloc(18);
  const count = Object.keys(files).length;
  end.writeUInt16LE(count, 4);
  end.writeUInt16LE(count, 6);
  end.writeUInt32LE(list.length, 8);
  end.writeUInt32LE(at, 12);
  return Buffer.concat([...parts, list, Buffer.from('PK\x05\x06'), end]);
}
