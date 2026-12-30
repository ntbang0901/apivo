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

  it('keep names with spaces that stand outside quotes', () => {
    expect(inVietnamese('undeclared variables: token, đơn giá')).toBe(
      'variable chưa khai báo: token, đơn giá',
    );
    expect(sentence('unanswered: OTP code')).toBe('Chưa trả lời: OTP code');
    expect(inVietnamese('no dataset is named New customers')).toBe(
      'không có dataset nào tên New customers',
    );
  });

  it('fill in Vietnamese exactly what the engine fills in English', () => {
    const holes = (text: string) =>
      [
        ...new Set([...text.matchAll(/\{\{|\}\}|\{([^{}]*)\}/g)].flatMap(([, one]) => one ?? [])),
      ].toSorted();
    // An unnamed hole may move, and then its place in the English sentence is written out.
    const wrong = ENGINE.filter(
      ([english, vietnamese]) =>
        !vietnamese.match(/\{\d\}/) && holes(english).join() !== holes(vietnamese).join(),
    );
    expect(wrong).toEqual([]);
  });

  it('translate a cause that is itself a known message', () => {
    expect(inVietnamese('could not open file /tmp/a.csv: permission denied')).toBe(
      'không mở được file /tmp/a.csv: không có quyền đọc',
    );
  });

  it('say in Vietnamese why the nightly backup of a server failed', () => {
    const lost =
      'no backup was made: the stored file ab12 is missing. Used by: Shop / c1, Shop / c2';
    expect(inVietnamese(`the last automatic backup failed: ${lost}`)).toBe(
      'lần tự sao lưu gần nhất bị lỗi: không tạo được bản sao lưu: ' +
        'file lưu trên server ab12 bị mất. Nơi dùng: Shop / c1, Shop / c2',
    );
  });

  it('read braces the engine filled in, and where a file edited by hand went wrong', () => {
    expect(inVietnamese('a quote is never closed (line 2, column 7)')).toBe(
      'có dấu nháy chưa đóng (dòng 2, cột 7)',
    );
    expect(inVietnamese('a value starting with {{ must be quoted')).toBe(
      'giá trị bắt đầu bằng {{ phải đặt trong dấu nháy',
    );
    expect(
      inVietnamese(
        'some {{#…}} variables have no equivalent and were left as text; fix them by hand',
      ),
    ).toBe('còn variable {{#…}} chưa có thứ tương ứng nên giữ nguyên chữ, hãy sửa tay');
    const unknown = 'the parser gave up here (line 2, column 7)';
    expect(inVietnamese(unknown)).toBe(unknown);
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

it('cover what a sync server refuses', () => {
  setLanguage('vi');
  for (const said of [
    'wrong two-factor code',
    'there is no account named minh',
    'the name must be 1 to 200 characters',
    'cannot write /tmp/audit.csv: permission denied',
    'you cannot give a role that reaches further than your own',
    'this is not a reset link. Copy the whole link from the mail',
    'there is already an account named linh; login names ignore letter case',
    'the team limits keys to 30 days at most',
    'a key name must be 1 to 200 characters',
    "only the key's owner can rotate its token",
    'that two-factor code is wrong or already used',
    'too many tries; wait 7 seconds, then try again',
  ]) {
    expect(inVietnamese(said), said).not.toBe(said);
  }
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
