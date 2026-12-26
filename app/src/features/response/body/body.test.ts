import { expect, test } from 'vitest';
import type { ResponseView } from '@/engine/api';
import { fakeEngine } from '../../../../tests/engine';
import { BodyText } from './bodyText';
import { headOf } from './save';

test('chữ dài được chia phần mà không tách đôi emoji hay dấu xuống dòng của Windows', async () => {
  const half = 'a'.repeat(1024 * 1024 - 1);
  for (const pair of ['🦗', '\r\n']) {
    const text = `${half}${pair}hết`;
    const body = BodyText.of('k', text);
    expect(await body.first(9)).toEqual([half + pair, 'hết']);
    expect(await body.whole()).toBe(text);
  }
  expect(BodyText.of('k', '')).toMatchObject({ parts: 0, length: 0 });
});

test('phần đọc hỏng thì lần sau đọc lại được', async () => {
  let isBroken = true;
  const { calls } = fakeEngine({
    'response.part': ({ index }) => {
      if (isBroken) throw new Error('đứt');
      return `phần ${index}`;
    },
  });
  const view = { id: 'a', contentType: '', jsonFirst: false };
  const body = BodyText.ofView('k', view, { parts: 1, length: 6 } as never);
  await expect(body.whole()).rejects.toThrow('đứt');
  isBroken = false;
  expect(await body.whole()).toBe('phần 0');
  expect(await body.part(0)).toBe('phần 0');
  expect(calls).toHaveLength(2);
});

test('header trùng với biến bí mật bị che khi ghi cả response ra file', () => {
  const header = (name: string, value: string, secret: boolean) => ({ name, value, secret });
  const response = {
    version: 'HTTP/2',
    status: 200,
    reason: '',
    headers: [header('X-Id', 'b7', false), header('X-Token', 'rat-kin', true)],
  } as unknown as ResponseView;
  const { head, hidden } = headOf(response);
  expect(head).toBe('HTTP/2 200\r\nX-Id: b7\r\nX-Token: ••••••••\r\n\r\n');
  expect(hidden).toBe(true);
});
