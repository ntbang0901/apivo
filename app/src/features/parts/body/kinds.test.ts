import { describe, expect, it } from 'vitest';
import { blankBody, blankField } from '@/state/blank';
import { hasBody, isDropped } from './kinds';

describe('whether the body gets sent', () => {
  it('an empty body has nothing to report', () => {
    expect(hasBody({ ...blankBody(), type: 'none', text: 'chữ cũ' })).toBe(false);
    expect(hasBody({ ...blankBody(), type: 'json', text: '  ' })).toBe(false);
    expect(hasBody({ ...blankBody(), type: 'form', form: [] })).toBe(false);
  });

  it('only counts enabled rows', () => {
    const off = blankField({ name: 'a', enabled: false });
    expect(hasBody({ ...blankBody(), type: 'form', form: [off] })).toBe(false);
    expect(hasBody({ ...blankBody(), type: 'form', form: [off, blankField({ name: 'b' })] })).toBe(
      true,
    );
  });

  it('GET and HEAD drop the body unless the user says to send it', () => {
    const body = { ...blankBody(), type: 'json' as const, text: '{}' };
    expect(isDropped('GET', body, false)).toBe(true);
    expect(isDropped('head', body, false)).toBe(true);
    expect(isDropped('GET', body, true)).toBe(false);
    expect(isDropped('POST', body, false)).toBe(false);
    expect(isDropped('DELETE', body, false)).toBe(false);
  });
});
