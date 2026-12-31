import type { SpecChange, SpecPart, SpecWhat } from '@/engine/api';
import { t } from '@/i18n';

/** Parts named one by one are counted; the others are one thing a request has or has not. */
function noun(area: SpecPart['area'], count: number): string {
  switch (area) {
    case 'param':
      return t('{count} {count:parameter|parameters}', { count });
    case 'pathParam':
      return t('{count} path {count:variable|variables}', { count });
    case 'header':
      return t('{count} {count:header|headers}', { count });
    case 'bodyKey':
      return t('{count} body {count:field|fields}', { count });
    case 'example':
      return t('{count} {count:example|examples}', { count });
    case 'name':
      return t('Name');
    case 'description':
      return t('Description');
    case 'url':
      return t('URL');
    case 'auth':
      return t('Authorization');
    case 'body':
      return t('Body');
    case 'savedBodies':
      return t('Saved bodies');
  }
}

function told(what: SpecWhat, subject: string): string {
  switch (what) {
    case 'added':
      return t('{subject} added', { subject });
    case 'removed':
      return t('{subject} removed', { subject });
    case 'changed':
      return t('{subject} changed', { subject });
    case 'required':
      return t('{subject} now required', { subject });
  }
}

const capital = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);

/** One short line: what differs in the parts, those alike counted together. */
export function summary(parts: SpecPart[]): string {
  const counted = new Map<string, { area: SpecPart['area']; what: SpecWhat; count: number }>();
  for (const { area, what } of parts) {
    const key = `${area} ${what}`;
    const found = counted.get(key);
    if (found) found.count += 1;
    else counted.set(key, { area, what, count: 1 });
  }
  return capital(
    [...counted.values()].map((one) => told(one.what, noun(one.area, one.count))).join(', '),
  );
}

/** The line under a row of the list. */
export function sentenceOf(change: SpecChange): string {
  switch (change.kind) {
    case 'new':
      return change.folders.length
        ? t('New in {folder}', { folder: change.folders.join(' / ') })
        : t('New request');
    case 'gone':
      return t('Not in the specification');
    case 'match':
      return t('Choose a match');
    default:
      return summary(change.parts);
  }
}

/** Why the change is listed where it is. */
export function reasonOf(change: SpecChange): string {
  switch (change.kind) {
    case 'decision':
      return t('You and the specification both changed this.');
    case 'new':
      return t('The specification has an operation the collection does not.');
    case 'gone':
      return t('The specification no longer has this operation. The request is not deleted.');
    case 'match':
      return t('More than one request may be this operation.');
    case 'update':
      return change.sample
        ? t('Only sample data or documentation changed.')
        : t('The specification changed and you did not.');
  }
}
