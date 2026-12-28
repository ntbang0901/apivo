import { afterEach, describe, expect, it } from 'vitest';
import { addVietnamese, sentence, setLanguage, t } from '.';

afterEach(() => setLanguage('en'));

describe('text on screen', () => {
  it('fills placeholders and leaves the ones without a value', () => {
    expect(t('Delete {name} and {other}', { name: '$&' })).toBe('Delete $& and {other}');
  });

  it('keeps double braces for user variables and fills a variable name inside triple braces', () => {
    expect(t('Type {{name}} or {{{name}}}', { name: 'token' })).toBe('Type {{name}} or {{token}}');
  });

  it('picks the singular or the plural by the number', () => {
    const say = (count: number) => t('{count} {count:cat|cats}', { count });
    expect([0, 1, 2].map(say)).toEqual(['0 cats', '1 cat', '2 cats']);
    addVietnamese({ '{count} {count:cat|cats}': '{count} con mèo' });
    setLanguage('vi');
    expect(say(2)).toBe('2 con mèo');
  });

  it('uses the sense hint only to pick the translation and never shows it', () => {
    addVietnamese({ 'Shell§of a fruit': 'Vỏ quả', 'Shell§of a snail': 'Vỏ ốc' });
    const all = () => [t('Shell§of a fruit'), t('Shell§of a snail'), t('Shell§untranslated')];
    expect(all()).toEqual(['Shell', 'Shell', 'Shell']);
    setLanguage('vi');
    expect(all()).toEqual(['Vỏ quả', 'Vỏ ốc', 'Shell']);
  });

  it('capitalises the first word of a message, but not machine names', () => {
    expect(sentence('could not write the file')).toBe('Could not write the file');
    expect(sentence('timed out, try again')).toBe('Timed out, try again');
    expect(sentence('đã hết giờ, thử lại')).toBe('Đã hết giờ, thử lại');
    expect(sentence('request.send: url is missing')).toBe('request.send: url is missing');
    expect(sentence('/tmp/a cannot be opened')).toBe('/tmp/a cannot be opened');
  });
});
