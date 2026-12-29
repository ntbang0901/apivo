import type { CheckDoc } from '@/engine/api';
import { t } from '@/i18n';

export type Subject =
  | 'status'
  | 'time'
  | 'size'
  | 'header'
  | 'cookie'
  | 'body'
  | 'json'
  | 'xpath'
  | 'css'
  | 'schema'
  | 'example';

const SUBJECTS: Record<Subject, () => string> = {
  status: () => t('Status code'),
  time: () => t('Time (ms)'),
  size: () => t('Body size (bytes)'),
  header: () => 'Header',
  cookie: () => 'Cookie',
  body: () => t('Whole body'),
  json: () => 'JSONPath',
  xpath: () => 'XPath',
  css: () => t('CSS selector'),
  schema: () => 'JSON Schema',
  example: () => t('Same as saved example'),
};

const NUMBER = ['equals', 'notEquals', 'greater', 'less', 'between'];
const TEXT = [
  'equals',
  'notEquals',
  'contains',
  'notContains',
  'matches',
  'startsWith',
  'endsWith',
  'exists',
  'notExists',
  'empty',
  'notEmpty',
  'length',
  'greater',
  'less',
  'between',
];
const FOUND = [...TEXT, 'every', 'some'];
const VALUE = [...FOUND, 'type'];

/** Must match the operators the engine can generate code for. */
const OPS: Record<Subject, string[]> = {
  status: NUMBER,
  time: ['less', 'greater', 'between', 'equals', 'notEquals'],
  size: ['less', 'greater', 'between', 'equals', 'notEquals'],
  header: ['exists', ...TEXT.filter((op) => op !== 'exists')],
  cookie: ['exists', ...TEXT.filter((op) => op !== 'exists')],
  body: ['contains', ...TEXT.filter((op) => op !== 'contains')],
  json: ['equals', ...VALUE.filter((op) => op !== 'equals')],
  xpath: ['exists', ...FOUND.filter((op) => op !== 'exists')],
  css: ['exists', ...FOUND.filter((op) => op !== 'exists')],
  schema: ['matches'],
  example: ['matches'],
};

const OP_NAMES: Record<string, () => string> = {
  equals: () => t('equals'),
  notEquals: () => t('is not'),
  greater: () => t('greater than'),
  less: () => t('less than'),
  between: () => t('between'),
  contains: () => t('contains'),
  notContains: () => t("doesn't contain"),
  matches: () => t('matches regex'),
  startsWith: () => t('starts with'),
  endsWith: () => t('ends with'),
  type: () => t('has type'),
  exists: () => t('exists'),
  notExists: () => t("doesn't exist"),
  empty: () => t('is empty'),
  notEmpty: () => t('is not empty'),
  length: () => t('has length'),
  every: () => t('every item equals'),
  some: () => t('some item equals'),
};

export const opName = (op: string): string => OP_NAMES[op]?.() ?? op;

export const isSubject = (check: string): check is Subject => check in SUBJECTS;

/**
 * A row written by a newer app version: it can only be viewed and deleted, since editing would break its
 * meaning.
 */
export const isForeign = ({ check, is }: CheckDoc): boolean =>
  !isSubject(check) || (is !== '' && !OPS[check].includes(is));

export const subjectOptions = (withExample: boolean) =>
  (Object.keys(SUBJECTS) as Subject[])
    .filter((value) => withExample || value !== 'example')
    .map((value) => ({ value, label: SUBJECTS[value]() }));

export const opOptions = (subject: Subject) =>
  OPS[subject].map((value) => ({ value, label: opName(value) }));

export const typeOptions = () => [
  { value: 'string', label: t('string') },
  { value: 'number', label: t('number') },
  { value: 'integer', label: t('integer') },
  { value: 'boolean', label: t('boolean') },
  { value: 'object', label: 'object' },
  { value: 'array', label: t('array') },
  { value: 'null', label: 'null' },
];

/** A subject is needed: header name, path, selector. */
export const needsPath = (check: string): boolean =>
  ['header', 'cookie', 'json', 'xpath', 'css', 'schema'].includes(check);

export const needsValue = (op: string): boolean =>
  !['exists', 'notExists', 'empty', 'notEmpty'].includes(op);

const DEFAULT_VALUES: Partial<Record<Subject, string>> = { status: '200', time: '500' };

/** Changing the subject can make the old operator and value meaningless. */
export function withSubject(row: CheckDoc, check: Subject, status: string): CheckDoc {
  const is = OPS[check][0] ?? '';
  const value = check === 'status' ? status : (DEFAULT_VALUES[check] ?? '');
  const keepsPath = needsPath(row.check) && needsPath(check) && row.check === 'json';
  return { ...row, check, is, value, path: keepsPath ? row.path : '' };
}

export function withOp(row: CheckDoc, is: string): CheckDoc {
  const value = valueText(row);
  if (!needsValue(is)) return { ...row, is, value: '' };
  if (is === 'type') return { ...row, is, value: 'string' };
  // Types and ranges are not values that can carry over to another operator.
  if (row.is === 'type') return { ...row, is, value: '' };
  return { ...row, is, value: is === 'between' || row.is !== 'between' ? value : '' };
}

/** The expected value as text, even when the file holds a number. */
export function valueText({ value }: CheckDoc): string {
  if (value === null || value === undefined) return '';
  return typeof value === 'string' ? value : JSON.stringify(value);
}
