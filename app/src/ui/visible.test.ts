import { expect, test } from 'vitest';
import { visible } from './visible';

test('characters that hide or turn text around are written as codes', () => {
  expect(visible('rm \u202Egpj.exe')).toBe('rm ⟨U+202E⟩gpj.exe');
  expect(visible('a\u200Bb\u0007\r')).toBe('a⟨U+200B⟩b⟨U+0007⟩⟨U+000D⟩');
  expect(visible('line\n\tnext')).toBe('line\n\tnext');
});

test('emoji joined into one stay as they are', () => {
  expect(visible('👨‍👩‍👧 tiếng Việt 🏳️‍🌈')).toBe('👨‍👩‍👧 tiếng Việt 🏳️‍🌈');
  expect(visible('ad\u200Dmin')).toBe('ad⟨U+200D⟩min');
});
