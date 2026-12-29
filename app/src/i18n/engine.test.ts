import { afterEach, describe, expect, it } from 'vitest';
import { EngineError } from '@/engine/client';
import { fromEngine, sentence, setLanguage, t } from '.';
import { ENGINE } from './engine/vietnamese';

afterEach(() => setLanguage('en'));

const inVietnamese = (message: string) => {
  setLanguage('vi');
  return fromEngine(message);
};

describe('messages from the engine', () => {
  it('stay as the engine wrote them in English', () => {
    expect(fromEngine('the name cannot be empty')).toBe('the name cannot be empty');
  });

  it('are translated when the app is in Vietnamese, and capitalised like any other', () => {
    expect(inVietnamese('the name cannot be empty')).toBe('tên không được để trống');
    expect(sentence('the name cannot be empty')).toBe('Tên không được để trống');
  });

  it('keep what the engine filled in', () => {
    expect(inVietnamese('the vault already has an item named "Khóa A"')).toBe(
      'Vault đã có mục tên "Khóa A"',
    );
    expect(inVietnamese('no request is named "Sign in and list orders"')).toBe(
      'không có request nào tên "Sign in and list orders"',
    );
  });

  it('translate a cause that is itself a known message', () => {
    expect(inVietnamese('could not open file /tmp/a.csv: permission denied')).toBe(
      'không mở được file /tmp/a.csv: không có quyền đọc',
    );
  });

  it('stay wholly English when a part of them is unknown, never half and half', () => {
    const half = 'could not open file /tmp/a: the disk caught fire';
    expect(inVietnamese(half)).toBe(half);
    expect(inVietnamese('a sentence nobody wrote down')).toBe('a sentence nobody wrote down');
  });

  it('stay as they are, at once, when a server filled them with a flood of text', () => {
    const flood = `could not open file ${'"x": , '.repeat(100_000)}`;
    const start = performance.now();
    expect(inVietnamese(flood)).toBe(flood);
    expect(inVietnamese('could not open file /a: '.repeat(40))).toContain('không mở được file');
    expect(performance.now() - start).toBeLessThan(500);
  });

  it('leave text the interface already translated alone', () => {
    setLanguage('vi');
    expect(sentence(t('Save'))).toBe(t('Save'));
  });

  it('are each still written that way by the engine', () => {
    const files = import.meta.glob<string>('../../../crates/*/src/**/*.rs', {
      query: '?raw',
      import: 'default',
      eager: true,
    });
    const rust = Object.values(files)
      .join('\n')
      .replace(/\\\n\s*/g, '')
      .replace(/\\"/g, '"');
    const gone = ENGINE.filter(
      ([en]) => !rust.includes(en.replace(/^\{(message)?\}(?=[ .,;:])/, '')),
    );
    expect(ENGINE.length).toBeGreaterThan(500);
    expect(gone.map(([en]) => en)).toEqual([]);
  });
});

it('are translated on an error the engine throws', () => {
  setLanguage('vi');
  const error = new EngineError({
    code: 'invalid',
    message: 'the name cannot be empty',
    detail: null,
  });
  expect(error.message).toBe('tên không được để trống');
});
