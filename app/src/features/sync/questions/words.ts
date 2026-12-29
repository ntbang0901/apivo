import type { AnswerWith, QuestionView, SpotView } from '@/engine/api';
import { nameIn } from '@/features/parts/changes/describe';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { partName } from '@/shell/partNames';
import { nodeOf } from '@/state/tree';
import { fieldName } from '../words';

export const DONE: Record<AnswerWith, () => string> = {
  mine: () => t('Kept the current version'),
  theirs: () => t('Used the other version'),
  picked: () => t('Merged your choices'),
  merged: () => t('Saved your merged version'),
  both: () => t('Kept both versions'),
};

function ownerOf(who: QuestionView['currentBy']): string | null {
  if (who.who === 'you') return t('yours');
  return who.who === 'person' ? t('{name}’s', { name: who.name }) : null;
}

export const mySide = ({ currentBy, currentAt }: QuestionView): string =>
  [t('Current version'), ownerOf(currentBy), currentAt === null ? null : formatAgo(currentAt)]
    .filter(Boolean)
    .join(' · ');

export function otherName({ otherBy: who }: QuestionView): string {
  if (who.who === 'you') return t('Your version');
  if (who.who === 'person') return t('{name}’s version', { name: who.name });
  return who.who === 'had' ? t('Earlier version from this machine') : t('Other version');
}

export const theirSide = (question: QuestionView): string =>
  `${otherName(question)} · ${formatAgo(question.at)}`;

/** "URL", "Headers › X-Auth", "Scripts › Pre-request". */
export function spotTitle({ part, inner, row }: SpotView): string {
  // `text` is body or message text, a name that adds nothing.
  const within = inner && inner !== 'text' ? nameIn(part, inner) : null;
  const line = row && (nodeOf(row)?.name || row);
  return [fieldName(part), within, line].filter(Boolean).join(' › ');
}

const DETAILS: Record<string, () => string> = {
  type: () => t('Type'),
  description: () => t('Description'),
  secret: () => t('Secret'),
};

export const detailName = (key: string): string => DETAILS[key]?.() ?? partName(key);

/** A field holding only an item's ID shows that item's name. */
export const spotText = (text: string): string => nodeOf(text)?.name || text;
