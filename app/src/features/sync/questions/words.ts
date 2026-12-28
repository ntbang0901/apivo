import type { AnswerWith, QuestionView, SpotView } from '@/engine/api';
import { nameIn } from '@/features/parts/changes/describe';
import { t } from '@/i18n';
import { formatAgo } from '@/i18n/ago';
import { partName } from '@/shell/partNames';
import { nodeOf } from '@/state/tree';
import { fieldName } from '../words';

export const DONE: Record<AnswerWith, () => string> = {
  mine: () => t('Đã giữ bản đang dùng'),
  theirs: () => t('Đã lấy bản kia'),
  picked: () => t('Đã ghép theo từng chỗ bạn chọn'),
  merged: () => t('Đã ghép theo bản bạn sửa'),
  both: () => t('Đã giữ cả hai bản'),
};

function ownerOf(who: QuestionView['currentBy']): string | null {
  if (who.who === 'you') return t('của bạn');
  return who.who === 'person' ? t('của {name}', { name: who.name }) : null;
}

export const mySide = ({ currentBy, currentAt }: QuestionView): string =>
  [t('Bản đang dùng'), ownerOf(currentBy), currentAt === null ? null : formatAgo(currentAt)]
    .filter(Boolean)
    .join(' · ');

export function otherName({ otherBy: who }: QuestionView): string {
  if (who.who === 'you') return t('Bản của bạn');
  if (who.who === 'person') return t('Bản của {name}', { name: who.name });
  return who.who === 'had' ? t('Bản máy này từng có') : t('Bản kia');
}

export const theirSide = (question: QuestionView): string =>
  `${otherName(question)} · ${formatAgo(question.at)}`;

/** "URL", "Headers › X-Auth", "Scripts › Trước khi gửi". */
export function spotTitle({ part, inner, row }: SpotView): string {
  // `text` là chữ của body hay của tin, tên đó không nói thêm được gì.
  const within = inner && inner !== 'text' ? nameIn(part, inner) : null;
  const line = row && (nodeOf(row)?.name || row);
  return [fieldName(part), within, line].filter(Boolean).join(' › ');
}

const DETAILS: Record<string, () => string> = {
  type: () => t('Loại'),
  description: () => t('Mô tả'),
  secret: () => t('Bí mật'),
};

export const detailName = (key: string): string => DETAILS[key]?.() ?? partName(key);

/** Trường chỉ giữ ID của một mục thì hiện tên mục đó. */
export const spotText = (text: string): string => nodeOf(text)?.name || text;
