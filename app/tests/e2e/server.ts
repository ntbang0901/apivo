import { createServer, type IncomingMessage, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { deflateSync } from 'node:zlib';
import { bodyAt } from './bodies';

export interface TestServer {
  url: string;
  /** The requests received, in order. */
  received: { method: string; path: string; headers: Record<string, unknown>; body: string }[];
  /** Extra files to serve, by path. */
  files: Map<string, string>;
  /** Paths answering partway while the app still holds the connection. */
  open: Set<string>;
  stop(): Promise<void>;
}

const BOOKS = Array.from({ length: 24 }, (_, index) => ({
  id: 1000 + index,
  title: ['Dế Mèn phiêu lưu ký', 'Số đỏ', 'Tắt đèn', 'Chí Phèo'][index % 4],
  price: 45000 + index * 1500,
  inStock: index % 3 !== 0,
  tags: ['văn học', index % 2 ? 'thiếu nhi' : 'kinh điển'],
  author: { name: ['Tô Hoài', 'Vũ Trọng Phụng', 'Ngô Tất Tố', 'Nam Cao'][index % 4] },
}));

/** A small HTTP server for the app to send real requests to. */
export async function startServer(): Promise<TestServer> {
  const received: TestServer['received'] = [];
  const files: TestServer['files'] = new Map();
  const open: TestServer['open'] = new Set();
  const server = createServer(async (request, response) => {
    const chunks: Buffer[] = [];
    for await (const chunk of request) chunks.push(chunk as Buffer);
    const body = Buffer.concat(chunks).toString();
    const { method = '', url = '/', headers } = request;
    received.push({ method, path: url, headers, body });
    open.add(url);
    response.on('close', () => open.delete(url));
    const file = files.get(url);
    if (file !== undefined) return void response.end(file);
    const times = received.filter((one) => one.path === url).length;
    await answer(request, response, body, times);
  });
  await new Promise<void>((done) => server.listen(0, '127.0.0.1', done));
  return {
    url: `http://127.0.0.1:${(server.address() as AddressInfo).port}`,
    received,
    files,
    open,
    stop: () =>
      new Promise((done) => {
        server.close(() => done());
        server.closeAllConnections();
      }),
  };
}

function drip(response: ServerResponse, piece: (index: number) => string) {
  let index = 0;
  const push = () => response.write(piece(++index));
  push();
  const timer = setInterval(push, 200);
  response.on('close', () => clearInterval(timer));
}

async function answer(
  request: IncomingMessage,
  response: ServerResponse,
  body: string,
  /** How many times this path was called, this one included. */
  times: number,
) {
  const { pathname, searchParams } = new URL(request.url ?? '/', 'http://localhost');
  const send = (status: number, type: string, content: string | Buffer, headers = {}) =>
    response.writeHead(status, { 'content-type': type, ...headers }).end(content);
  const json = (status: number, value: unknown, headers = {}) =>
    send(status, 'application/json; charset=utf-8', JSON.stringify(value), headers);

  switch (pathname) {
    // Pushes an event every 200 ms, long enough that the test always stops before the end.
    case '/su-kien':
    case '/su-kien-tre':
      if (pathname === '/su-kien-tre') await new Promise((done) => setTimeout(done, 1500));
      response.writeHead(200, { 'content-type': 'text/event-stream' });
      return drip(response, (index) =>
        index % 3 === 0
          ? `event: giá\nid: ${index}\ndata: {"sach":"Số đỏ","gia":${45000 + index}}\n\n`
          : `data: tin số ${index}\n\n`,
      );
    // A single event, arriving late, then holding the connection silent forever.
    case '/mot-tin-tre':
      await new Promise((done) => setTimeout(done, 1500));
      response.writeHead(200, { 'content-type': 'text/event-stream' });
      return void response.write('data: tin duy nhất\n\n');
    // One JSON per line, never closing.
    case '/nhat-ky':
      response.writeHead(200, { 'content-type': 'application/x-ndjson' });
      return drip(response, (index) => `{"dong":${index},"viec":"nhập kho"}\n`);
    case '/books':
      if (request.method === 'POST') return json(201, { id: 2001, ...JSON.parse(body || '{}') });
      return json(200, { total: BOOKS.length, items: BOOKS }, { 'x-request-id': 'b7f1' });
    case '/echo':
      return json(200, {
        method: request.method,
        url: request.url,
        headers: request.headers,
        body,
      });
    // The next call differs from the first, to test comparing.
    case '/stock':
      return json(200, {
        checked: times,
        items: [
          { id: 1, name: 'Số đỏ', left: times === 1 ? 5 : 4 },
          { id: 2, name: 'Tắt đèn', left: 9 },
        ],
        note: times === 1 ? 'Vừa kiểm kho' : 'Đang bán chạy',
      });
    case '/login':
      return json(
        200,
        { token: 'abc123' },
        {
          'set-cookie': ['session=s-1; Path=/; HttpOnly', 'theme=dark; Path=/; Max-Age=3600'],
        },
      );
    // Exactly what the built-in check snippets expect.
    case '/dung-mau':
      return json(
        200,
        { id: 1, name: 'value', note: 'text' },
        { 'set-cookie': 'session=s-1; Path=/' },
      );
    case '/redirect':
      return send(302, 'text/plain', '', { location: '/books' });
    case '/go':
      return send(302, 'text/plain', '', { location: searchParams.get('to') ?? '/books' });
    case '/page':
      return send(
        200,
        'text/html; charset=utf-8',
        '<h1>Xin chào</h1><script>top.hacked = 1</script>',
      );
    case '/image':
      return send(200, 'image/png', gradient(160, 100));
    case '/slow':
      await new Promise((done) => setTimeout(done, Number(searchParams.get('ms') ?? 1000)));
      return json(200, { slow: true });
    case '/error':
      return json(500, { message: 'Hết hàng' });
    case '/needs-header':
      return request.headers['x-shop']
        ? json(200, { total: 24 })
        : json(401, { message: 'Missing header x-shop' });
    default: {
      const body = bodyAt(pathname, searchParams, `http://${request.headers.host}`);
      if (body) return send(200, body.type, body.content, body.headers);
      return json(404, { message: 'Không có đường dẫn này' });
    }
  }
}

/** A gradient PNG, to test image preview without a sample file. */
function gradient(width: number, height: number): Buffer {
  const rows = Buffer.alloc(height * (1 + width * 3));
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      rows.set([59 + x, 91 + y, 219], y * (1 + width * 3) + 1 + x * 3);
    }
  }
  const header = Buffer.alloc(13);
  header.writeUInt32BE(width, 0);
  header.writeUInt32BE(height, 4);
  header.set([8, 2, 0, 0, 0], 8);
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([
    signature,
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(rows)),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function chunk(type: string, data: Buffer): Buffer {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const content = Buffer.concat([Buffer.from(type), data]);
  const check = Buffer.alloc(4);
  check.writeUInt32BE(crc32(content));
  return Buffer.concat([length, content, check]);
}

function crc32(data: Buffer): number {
  let crc = ~0;
  for (const byte of data) {
    crc ^= byte;
    for (let bit = 0; bit < 8; bit++) crc = (crc >>> 1) ^ (crc & 1 ? 0xedb88320 : 0);
  }
  return ~crc >>> 0;
}
