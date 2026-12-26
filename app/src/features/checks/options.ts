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
  status: () => t('Mã trạng thái'),
  time: () => t('Thời gian (ms)'),
  size: () => t('Cỡ body (byte)'),
  header: () => 'Header',
  cookie: () => 'Cookie',
  body: () => t('Cả body'),
  json: () => 'JSONPath',
  xpath: () => 'XPath',
  css: () => t('Bộ chọn CSS'),
  schema: () => 'JSON Schema',
  example: () => t('Giống ví dụ đã lưu'),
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

/** Phải khớp với những phép mà phần ruột sinh code được. */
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
  equals: () => t('bằng'),
  notEquals: () => t('khác'),
  greater: () => t('lớn hơn'),
  less: () => t('nhỏ hơn'),
  between: () => t('trong khoảng'),
  contains: () => t('chứa'),
  notContains: () => t('không chứa'),
  matches: () => t('khớp biểu thức'),
  startsWith: () => t('bắt đầu bằng'),
  endsWith: () => t('kết thúc bằng'),
  type: () => t('có kiểu'),
  exists: () => t('có'),
  notExists: () => t('không có§phép so'),
  empty: () => t('trống§phép so'),
  notEmpty: () => t('không trống'),
  length: () => t('có độ dài'),
  every: () => t('mọi phần tử bằng'),
  some: () => t('có phần tử bằng'),
};

export const opName = (op: string): string => OP_NAMES[op]?.() ?? op;

export const isSubject = (check: string): check is Subject => check in SUBJECTS;

/** Dòng do bản app mới hơn ghi: chỉ xem và xóa được, sửa thì làm hỏng ý nghĩa của nó. */
export const isForeign = ({ check, is }: CheckDoc): boolean =>
  !isSubject(check) || (is !== '' && !OPS[check].includes(is));

export const subjectOptions = (withExample: boolean) =>
  (Object.keys(SUBJECTS) as Subject[])
    .filter((value) => withExample || value !== 'example')
    .map((value) => ({ value, label: SUBJECTS[value]() }));

export const opOptions = (subject: Subject) =>
  OPS[subject].map((value) => ({ value, label: opName(value) }));

export const typeOptions = () => [
  { value: 'string', label: t('chuỗi') },
  { value: 'number', label: t('số') },
  { value: 'integer', label: t('số nguyên') },
  { value: 'boolean', label: t('đúng hoặc sai') },
  { value: 'object', label: 'object' },
  { value: 'array', label: t('mảng') },
  { value: 'null', label: 'null' },
];

/** Cần ghi chỗ xem: tên header, đường dẫn, bộ chọn. */
export const needsPath = (check: string): boolean =>
  ['header', 'cookie', 'json', 'xpath', 'css', 'schema'].includes(check);

export const needsValue = (op: string): boolean =>
  !['exists', 'notExists', 'empty', 'notEmpty'].includes(op);

const DEFAULT_VALUES: Partial<Record<Subject, string>> = { status: '200', time: '500' };

/** Đổi chỗ xem thì phép so và giá trị cũ có thể không còn nghĩa. */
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
  // Kiểu và khoảng không phải là một giá trị để mang sang phép so khác.
  if (row.is === 'type') return { ...row, is, value: '' };
  return { ...row, is, value: is === 'between' || row.is !== 'between' ? value : '' };
}

/** Giá trị mong đợi dưới dạng chữ, kể cả khi file ghi số. */
export function valueText({ value }: CheckDoc): string {
  if (value === null || value === undefined) return '';
  return typeof value === 'string' ? value : JSON.stringify(value);
}
