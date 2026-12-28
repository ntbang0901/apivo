import type { MockDoc, MockScenario } from '@/engine/api';
import { t } from '@/i18n';

/** Phần ruột nhận tên dài tới 100, trừ chỗ cho số thêm vào khi trùng. */
const LONGEST = 90;

/** Kịch bản mà mock đang dùng, hoặc sẽ dùng khi chạy. */
export const activeScenario = (doc: MockDoc, running?: string): MockScenario | undefined =>
  doc.scenarios.find((one) => one.name === running) ??
  doc.scenarios.find((one) => one.default) ??
  doc.scenarios[0];

/** Tên kịch bản đi được trong header: "Kho chậm" thành "kho-cham". */
export const scenarioName = (typed: string): string =>
  typed
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .replace(/[đĐ]/g, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9_]+/g, '-')
    .slice(0, LONGEST)
    .replace(/^-+|-+$/g, '');

/** Lời dưới ô gõ tên: tên trên đĩa khác với chữ người dùng gõ. */
export const nameHint = (typed: string, file?: (name: string) => string): string => {
  const name = scenarioName(typed);
  if (!name) return t('Lowercase letters, digits, - and _. Anything else is converted for you.');
  return file
    ? t('Becomes the file {file}', { file: file(name) })
    : t('Name used in calls: {name}', { name });
};

export const needsLetter = (typed: string): string | null =>
  scenarioName(typed) ? null : t('Use at least one letter or digit');
