import type { ComparedAnswers, DifferenceKind } from '@/engine/api';
import { formatNumber, t } from '@/i18n';

/** One line of the difference list. */
export interface Difference {
  kind: DifferenceKind;
  /** Where: a JSON path, a header name, or a line number. */
  place: string;
  /** `true` when `place` is machine text, such as a path. */
  isCode: boolean;
  words: string;
  /** Adding it to the ignore list stops it counting. Empty when it cannot be ignored. */
  ignores: string[];
  /** Where clicking goes. */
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

/** A short sentence on how the right differs from the left. */
export function wordsFor({ kind, left, right }: Values): string {
  if (kind === 'order') return t('Order changed');
  if (kind === 'added') return t('Added {value}', { value: right ?? '' });
  if (kind === 'removed') return t('Removed {value}', { value: left ?? '' });
  return t('{left} became {right}', { left: left ?? '', right: right ?? '' });
}

export function differencesOf({ status, headers, changes }: ComparedAnswers): Difference[] {
  const list: Difference[] = [];
  if (status) {
    const [left, right] = status;
    list.push({
      kind: 'changed',
      place: t('Status code'),
      isCode: false,
      words: wordsFor({ kind: 'changed', left: String(left), right: String(right) }),
      ignores: ['status'],
      target: { type: 'status' },
    });
  }
  for (const { name, kind, left, right, ignored, secret } of headers) {
    if (ignored) continue;
    const value = (text: string | null) => text && (secret ? '****' : text);
    list.push({
      kind,
      place: t('Header {name}', { name }),
      isCode: false,
      words:
        secret && kind === 'changed'
          ? t('The value changed')
          : wordsFor({ kind, left: value(left), right: value(right) }),
      ignores: [`header:${name}`],
      target: { type: 'header', name },
    });
  }
  for (const change of changes) {
    const { kind, path, pattern, leftLine, rightLine } = change;
    const line = rightLine ?? leftLine;
    list.push({
      kind,
      place: path || t('Line {line}', { line: line === null ? '' : formatNumber(line) }),
      isCode: path !== '',
      words: wordsFor(change),
      ignores: path ? [...new Set([path, pattern])] : [],
      target: { type: 'body', left: leftLine, right: rightLine },
    });
  }
  return list;
}
