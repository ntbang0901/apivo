import { afterEach, expect, test, vi } from 'vitest';
import { EngineError } from './client';
import { httpTransport, lines } from './http';

test('the address of a visualizer page does not carry the token', () => {
  const transport = httpTransport('mã');
  expect(transport.blobUrl('response/a')).toBe('/blob/response/a?token=mã');
  expect(transport.blobUrl('visualizer/a')).toBe('/blob/visualizer/a');
});

afterEach(() => vi.unstubAllGlobals());

function reply(body: unknown, status = 200) {
  const send = vi.fn(async () => new Response(JSON.stringify(body), { status }));
  vi.stubGlobal('fetch', send);
  return send;
}

test('gửi tên phương thức, tham số và mã vào cửa', async () => {
  const send = reply({ ok: { id: '1' } });
  const result = await httpTransport('ma').call('w', 'item.read', { id: '1' });
  expect(result).toEqual({ id: '1' });
  const [url, init] = send.mock.calls[0] as unknown as [string, RequestInit];
  expect(url).toBe('/rpc');
  expect(init.headers).toMatchObject({ authorization: 'Bearer ma' });
  expect(JSON.parse(String(init.body))).toEqual({
    workspace: 'w',
    method: 'item.read',
    params: { id: '1' },
  });
});

test('lỗi của phần ruột giữ nguyên mã và chi tiết', async () => {
  reply({ error: { code: 'conflict', message: 'file đã đổi', detail: { id: 'a' } } });
  const error = await httpTransport('ma')
    .call(null, 'item.save', {})
    .catch((error: unknown) => error);
  expect(error).toBeInstanceOf(EngineError);
  expect(error).toMatchObject({ code: 'conflict', message: 'file đã đổi', detail: { id: 'a' } });
});

test('mã vào cửa cũ được nói rõ', async () => {
  reply({}, 401);
  await expect(httpTransport('cu').call(null, 'app.info', {})).rejects.toThrow(
    'This access code is out of date',
  );
});

test('một dòng bị cắt giữa chữ có dấu vẫn đọc đúng', async () => {
  const bytes = new TextEncoder().encode('{"a":"đổi"}\n{"b":1}\n');
  const cut = 7;
  const body = new ReadableStream<Uint8Array>({
    start(controller) {
      controller.enqueue(bytes.slice(0, cut));
      controller.enqueue(bytes.slice(cut));
      controller.close();
    },
  });
  const seen: string[] = [];
  for await (const line of lines(body)) seen.push(line);
  expect(seen).toEqual(['{"a":"đổi"}', '{"b":1}']);
});
