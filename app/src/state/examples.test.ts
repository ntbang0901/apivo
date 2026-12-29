import { beforeEach, describe, expect, it } from 'vitest';
import type { RequestDoc } from '@/engine/api';
import { fakeEngine } from '../../tests/engine';
import { exampleOf as example } from '../../tests/examples';
import { fillWorld } from '../../tests/world';
import { blankRequest } from './blank';
import { docOf, newRequest } from './docs';
import { editExample, exampleOf, itemOf, ownerOf } from './examples';

const request = (some: Partial<RequestDoc>) => ({
  kind: 'request' as const,
  ...blankRequest(some),
});
const list = [example('ok', { name: 'Còn hàng 🐸' }), example('lỗi', { name: 'Hết hàng' })];

beforeEach(() => {
  fakeEngine();
  fillWorld([
    { id: 'gốc', open: true, doc: request({ examples: list }) },
    {
      id: 'theo',
      open: true,
      doc: request({ examples: list, link: { to: 'gốc', own: ['address'] } }),
    },
  ]);
});

describe('an example in its own tab', () => {
  it('a linked request only shows examples; the original holds them', () => {
    expect(ownerOf('ok')).toBe('gốc');
    expect(itemOf({ type: 'example', id: 'lỗi' })).toBe('gốc');
    expect(ownerOf('none')).toBeNull();
  });

  it('editing an example edits the unsaved version of the request holding it, others unchanged', () => {
    editExample('lỗi', ({ response }) => ({ response: { ...response, body: '{"mã": 9}' } }));
    const open = docOf('gốc');
    expect(open?.dirty).toBe(true);
    expect(exampleOf('lỗi')).toMatchObject({
      request: 'gốc',
      index: 1,
      example: { name: 'Hết hàng', response: { status: 200, body: '{"mã": 9}' } },
    });
    expect(exampleOf('ok')?.example).toEqual(list[0]);
    expect(docOf('theo')?.dirty).toBe(false);
  });

  it("a draft copied from a request has its own examples and does not touch the original's", () => {
    const id = newRequest(request({ url: '/x', examples: list }));
    const { doc } = docOf(id) ?? {};
    const own = doc?.kind === 'request' ? doc.examples : [];
    expect(own.map(({ name }) => name)).toEqual(['Còn hàng 🐸', 'Hết hàng']);
    expect(own.map(({ id: one }) => one)).not.toContain('ok');
    expect(ownerOf(own[0]?.id ?? '')).toBe(id);
  });
});
