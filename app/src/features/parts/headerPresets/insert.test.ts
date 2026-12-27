import { expect, it } from 'vitest';
import type { Field } from '@/engine/api';
import { insertPreset, isWrittenSecret } from './insert';

const row = (name: string, value: string, enabled = true): Field => ({
  name,
  value,
  description: '',
  enabled,
});

it('header trùng tên, không kể hoa thường, được thay tại chỗ, còn lại thêm xuống cuối', () => {
  const rows = [row('accept', 'text/html', false), row('X-Giữ', '1')];
  const preset = [row('Accept', 'application/json'), row('X-Team', 'kho 📦'), row('x-giữ', '1')];
  const done = insertPreset(rows, preset);
  expect(done.rows).toEqual([
    row('accept', 'application/json'),
    row('X-Giữ', '1'),
    row('X-Team', 'kho 📦'),
  ]);
  expect([done.added, done.changed]).toEqual([['X-Team'], ['accept']]);
});

it('hai dòng cùng tên trong mẫu không đè lên nhau', () => {
  const preset = [row('Cookie', 'a=1'), row('Cookie', 'b=2')];
  expect(insertPreset([row('Cookie', 'cu=1')], preset).rows).toEqual(preset);
});

it('hoàn tác chỉ bỏ những gì vừa chèn, dòng người dùng sửa sau đó thì giữ', () => {
  const rows = [row('Accept', 'text/html')];
  const done = insertPreset(rows, [row('Accept', 'application/json'), row('X-Team', '1')]);
  const [accept, team] = done.rows;
  if (!accept || !team) throw new Error('thiếu dòng');
  const extra = row('X-Mới', '2');
  expect(done.undo([accept, team, extra])).toEqual([...rows, extra]);
  const edited = { ...team, value: 'đã sửa' };
  expect(done.undo([accept, edited])).toEqual([...rows, edited]);
});

it('token ghi thẳng thì phải nhắc, viết bằng biến thì không', () => {
  expect(isWrittenSecret(row('Authorization', 'Bearer abc'))).toBe(true);
  expect(isWrittenSecret(row('X-API-Key', 'abc'))).toBe(true);
  expect(isWrittenSecret(row('Authorization', 'Bearer {{token}}'))).toBe(false);
  expect(isWrittenSecret(row('Accept', 'application/json'))).toBe(false);
});
