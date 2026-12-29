import type { MockDoc, MockScenario } from '@/engine/api';
import { t } from '@/i18n';

/** The engine takes names up to 100, less room for the number added on clashes. */
const LONGEST = 90;

/** The scenario the mock is using, or will use when run. */
export const activeScenario = (doc: MockDoc, running?: string): MockScenario | undefined =>
  doc.scenarios.find((one) => one.name === running) ??
  doc.scenarios.find((one) => one.default) ??
  doc.scenarios[0];

/** A scenario name that can travel in a header: "Slow store" becomes "slow-store". */
export const scenarioName = (typed: string): string =>
  typed
    .normalize('NFD')
    .replace(/\p{M}/gu, '')
    .replace(/[đĐ]/g, 'd')
    .toLowerCase()
    .replace(/[^a-z0-9_]+/g, '-')
    .slice(0, LONGEST)
    .replace(/^-+|-+$/g, '');

/** The note under the name field: the name on disk differs from what was typed. */
export const nameHint = (typed: string, file?: (name: string) => string): string => {
  const name = scenarioName(typed);
  if (!name) return t('Lowercase letters, digits, - and _. Anything else is converted for you.');
  return file
    ? t('Becomes the file {file}', { file: file(name) })
    : t('Name used in calls: {name}', { name });
};

export const needsLetter = (typed: string): string | null =>
  scenarioName(typed) ? null : t('Use at least one letter or digit');
