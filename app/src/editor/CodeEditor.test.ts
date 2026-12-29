import { describe, expect, it } from 'vitest';
import { smallestChange } from './CodeEditor';

describe('smallestChange', () => {
  const apply = (old: string, next: string) => {
    const change = smallestChange(old, next);
    return change ? old.slice(0, change.from) + change.insert + old.slice(change.to) : old;
  };

  it.each([
    ['', 'abc'],
    ['abc', ''],
    ['abc', 'abXc'],
    ['aaa', 'aaaa'],
    ['aaaa', 'aa'],
    ['{"a":1}', '{\n  "a": 1\n}'],
    ['giống nhau', 'giống nhau'],
  ])('turns %j into %j', (old, next) => {
    expect(apply(old, next)).toBe(next);
  });

  it('only the differing stretch is touched', () => {
    expect(smallestChange('một hai ba', 'một BA ba')).toEqual({ from: 4, to: 7, insert: 'BA' });
  });
});
