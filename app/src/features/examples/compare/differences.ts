import type { ComparedAnswers, DifferenceKind } from '@/engine/api';
import { formatNumber, t } from '@/i18n';

/** Một dòng trong danh sách chỗ khác. */
export interface Difference {
  key: string;
  kind: DifferenceKind;
  /** Chỗ nào: đường dẫn trong JSON, tên header, hay số dòng. */
  place: string;
  /** `true` khi `place` là chữ của máy, như đường dẫn. */
  isCode: boolean;
  words: string;
  /** Thêm vào danh sách bỏ qua thì chỗ này không tính nữa. Trống khi không bỏ qua được. */
  ignores: string[];
  /** Tới đâu khi bấm vào. */
  target:
    | { type: 'body'; left: number | null; right: number | null }
    | { type: 'header'; name: string }
    | { type: 'status' };
}

interface Values {
  kind: DifferenceKind;
  left: string | null;
  right: string | null;
}

/** Câu ngắn nói bên phải khác bên trái ra sao. */
export function wordsFor({ kind, left, right }: Values): string {
  if (kind === 'order') return t('Đổi thứ tự');
  if (kind === 'added') return t('Thêm {value}', { value: right ?? '' });
  if (kind === 'removed') return t('Không còn {value}', { value: left ?? '' });
  return t('{left} thành {right}', { left: left ?? '', right: right ?? '' });
}

export function differencesOf({ status, headers, changes }: ComparedAnswers): Difference[] {
  const list: Difference[] = [];
  if (status) {
    const [left, right] = status;
    list.push({
      key: 'status',
      kind: 'changed',
      place: t('Mã trạng thái'),
      isCode: false,
      words: wordsFor({ kind: 'changed', left: String(left), right: String(right) }),
      ignores: ['status'],
      target: { type: 'status' },
    });
  }
  headers.forEach(({ name, kind, left, right, ignored, secret }, index) => {
    if (ignored) return;
    const value = (text: string | null) => text && (secret ? '****' : text);
    list.push({
      key: `header ${index}`,
      kind,
      place: t('Header {name}', { name }),
      isCode: false,
      words: wordsFor({ kind, left: value(left), right: value(right) }),
      ignores: [`header:${name}`],
      target: { type: 'header', name },
    });
  });
  changes.forEach((change, index) => {
    const { kind, path, pattern, leftLine, rightLine } = change;
    const line = rightLine ?? leftLine;
    list.push({
      key: `body ${index}`,
      kind,
      place: path || t('Dòng {line}', { line: line === null ? '' : formatNumber(line) }),
      isCode: path !== '',
      words: wordsFor(change),
      ignores: path ? [...new Set([path, pattern])] : [],
      target: { type: 'body', left: leftLine, right: rightLine },
    });
  });
  return list;
}
