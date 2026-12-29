import { beforeEach, describe, expect, it } from 'vitest';
import type { RequestDoc } from '@/engine/api';
import { blankField, blankRequest } from '@/state/blank';
import { docOf, editDoc, newRequest } from '@/state/docs';
import { fakeEngine } from '../../../tests/engine';
import { fillWorld } from '../../../tests/world';
import { fillAddress, fillEverything, hasOnlyAddress, isBlank, undoFill } from './fill';

const other = blankRequest({
  name: 'Tạo đơn',
  method: 'POST',
  url: '{{host}}/orders',
  params: [blankField({ name: 'nguồn', value: 'web' })],
  headers: [blankField({ name: 'X-Client', value: 'web' })],
  auth: { type: 'bearer', token: '{{token}}' },
  scripts: { beforeRequest: 'khác()', afterResponse: '' },
});
const now = (id: string) => docOf(id)?.doc as unknown as RequestDoc;

beforeEach(() => {
  fakeEngine();
  fillWorld();
});

describe('filling a request', () => {
  it('changing name and method is not composing yet, typing an address is', () => {
    expect(isBlank(blankRequest({ name: 'Đơn', method: 'PUT' }))).toBe(true);
    expect(isBlank(blankRequest({ url: 'a' }))).toBe(false);
    expect(hasOnlyAddress(blankRequest({ url: 'a', params: [blankField()] }))).toBe(true);
    expect(hasOnlyAddress(blankRequest({ url: 'a', description: 'Note' }))).toBe(false);
  });

  it('fills the whole request but keeps name and scripts, and undo restores it exactly', () => {
    const id = newRequest({ name: 'Của tôi', url: 'ord' });
    const before = now(id);
    fillEverything(id, other);
    expect(now(id)).toMatchObject({ name: 'Của tôi', url: '{{host}}/orders', auth: other.auth });
    expect(now(id).scripts.beforeRequest).toBe('');
    expect(undoFill(id)).toBe(true);
    expect(now(id)).toEqual(before);
    expect(undoFill(id)).toBe(false);
  });

  it('replacing only the address keeps headers, authorization and body', () => {
    const headers = [blankField({ name: 'X-Own', value: '1' })];
    const id = newRequest({ url: 'a.test', headers });
    fillAddress(id, other);
    expect(now(id)).toMatchObject({ method: 'POST', params: other.params, headers, auth: null });
  });

  it('after further edits the undo key leaves it alone, while the undo button still works', () => {
    const id = newRequest();
    const undo = fillEverything(id, other);
    editDoc<'request'>(id, { url: '{{host}}/orders/7' });
    expect(undoFill(id)).toBe(false);
    expect(now(id).url).toBe('{{host}}/orders/7');
    undo();
    expect(now(id).url).toBe('');
  });
});
