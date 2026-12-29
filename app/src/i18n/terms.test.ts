import { describe, expect, it } from 'vitest';
import { FEATURES } from '@/features';
import { ENGINE } from './engine/vietnamese';
import { vietnamese as shared } from './vi';

const pairs: (readonly [string, string])[] = [
  ...[shared, ...FEATURES.map(({ vietnamese }) => vietnamese ?? {})].flatMap(Object.entries),
  ...ENGINE,
];

/** Names of things a developer knows in English. Translated, nobody finds them. */
const TRANSLATED =
  /(?<!\p{L})(két|biến|môi trường|bộ sưu tập|tiêu đề HTTP|biến toàn cục|variable toàn cục)(?!\p{L})(?! (mất|đổi))/iu;
/** "Check again" is an everyday verb. A tab, a table or a label called "Checks" is a name. */
const NAMED_CHECKS = /^kiểm tra$|(?<!\p{L})(tab|bảng|mục) kiểm tra(?!\p{L})/iu;

/** When the English sentence has one of these, so does the Vietnamese one. */
const KEPT = [
  'assertion',
  'branch',
  'certificate',
  'commit',
  'console',
  'dataset',
  'endpoint',
  'environment',
  'example',
  'grant type',
  'iteration',
  'merg',
  'mock',
  'monitor',
  'payload',
  'post-response',
  'pre-request',
  'pull',
  'push',
  'quer',
  'redirect',
  'run configuration',
  'schema',
  'snippet',
  'stream',
  'terminal',
  'tests?\\b',
  'timeout',
  'token',
  'vault',
  'workspace',
].map((term) => new RegExp(`\\b${term}`, 'i'));

const FOR_EXAMPLE = /\bfor example\b|^example:/gi;

describe('the Vietnamese interface', () => {
  it('keeps technical terms in English', () => {
    // The button that runs a check is the verb, which stays Vietnamese.
    const written = pairs.filter(([english]) => english !== 'Check').map(([, text]) => text);
    expect(written.length).toBeGreaterThan(5000);
    expect(written.filter((text) => TRANSLATED.test(text) || NAMED_CHECKS.test(text))).toEqual([]);
  });

  it('names a thing the way the English sentence does', () => {
    const renamed = pairs.filter(([english, vietnamese]) =>
      KEPT.some((term) => term.test(english.replace(FOR_EXAMPLE, '')) && !term.test(vietnamese)),
    );
    expect(renamed).toEqual([]);
  });
});
