import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { ENGINE } from './engine/vietnamese';
import { vietnamese as shared } from './vi';

const written = [
  ...[shared, ...FEATURES.map(({ vietnamese }) => vietnamese ?? {})].flatMap(Object.entries),
  ...ENGINE,
]
  // The button that runs a check is the verb, which stays Vietnamese.
  .filter(([english]) => english !== 'Check')
  .map(([, vietnamese]) => String(vietnamese));

/** Names of things a developer knows in English. Translated, nobody finds them. */
const TRANSLATED =
  /(?<!\p{L})(két|môi trường|bộ sưu tập|tiêu đề HTTP|biến toàn cục|variable toàn cục)(?!\p{L})/iu;
/** "Check again" is an everyday verb. A tab, a table or a label called "Checks" is a name. */
const NAMED_CHECKS = /^kiểm tra$|(?<!\p{L})(tab|bảng|mục) kiểm tra(?!\p{L})/iu;

describe('the Vietnamese interface', () => {
  it('keeps technical terms in English', () => {
    expect(written.length).toBeGreaterThan(5000);
    expect(written.filter((text) => TRANSLATED.test(text) || NAMED_CHECKS.test(text))).toEqual([]);
  });
});
