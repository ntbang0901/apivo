import { describe, expect, it } from 'vitest';
import type { ParentLevel } from '@/engine/api';
import { blankField, blankSettings } from './blank';
import { inheritedAuth, inheritedHeaders, inheritedSetting } from './inherited';

const level = (name: string, extra: Partial<ParentLevel> = {}): ParentLevel => ({
  id: name,
  kind: 'folder',
  name,
  headers: [],
  auth: null,
  scripts: { beforeRequest: '', afterResponse: '' },
  checks: [],
  settings: blankSettings(),
  ...extra,
});
const header = (name: string, value: string, enabled = true) =>
  blankField({ name, value, enabled });

describe('những gì nhận từ cấp trên', () => {
  it('xác thực lấy ở cấp gần nhất có đặt, kể cả khi cấp đó chọn không xác thực', () => {
    const levels = [
      level('a'),
      level('b', { auth: { type: 'none' } }),
      level('c', { auth: { type: 'basic' } }),
    ];
    expect(inheritedAuth(levels)?.from.name).toBe('b');
    expect(inheritedAuth([level('a')])).toBeNull();
  });

  it('header của cấp dưới thay cho cấp trên, và dòng đang tắt cũng chặn header của cấp trên', () => {
    const levels = [
      level('folder', { headers: [header('X-A', 'folder'), header('X-B', '', false)] }),
      level('collection', {
        headers: [header('x-a', 'collection'), header('X-B', 'collection'), header('X-C', 'c')],
      }),
    ];
    const own = [header('X-c', 'request', false), header('X-D', 'request')];
    const found = inheritedHeaders(levels, own);
    expect(found.map(({ value, from }) => [value.name, from.name])).toEqual([['X-A', 'folder']]);
  });

  it('cài đặt lấy ở cấp gần nhất, rồi tới cài đặt chung', () => {
    const app = { ...blankSettings(), verifyTls: true, maxRedirects: 10 };
    const levels = [level('a'), level('b', { settings: { ...blankSettings(), verifyTls: false } })];
    expect(inheritedSetting(levels, app, 'verifyTls')).toMatchObject({
      value: false,
      from: { name: 'b' },
    });
    expect(inheritedSetting(levels, app, 'maxRedirects')).toEqual({ value: 10, from: null });
  });
});
