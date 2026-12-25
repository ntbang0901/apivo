import { indentOf } from '@/editor/indent';
import type { BodyDoc, BodyKind } from '@/engine/api';
import { call } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { t } from '@/i18n';
import { docOf, editDoc } from '@/state/docs';
import { useSettings } from '@/state/settings';

const FORMATTED = ['json'] as const;
type Formatted = (typeof FORMATTED)[number];

const isFormatted = (type: BodyKind): type is Formatted => FORMATTED.some((one) => one === type);

export const canFormat = ({ type, text }: BodyDoc): boolean =>
  isFormatted(type) && text.trim() !== '';

const bodyOf = (id: string): BodyDoc | null => {
  const doc = docOf(id)?.doc;
  return doc?.kind === 'request' ? doc.body : null;
};

/** Sai cú pháp thì giữ nguyên chữ người dùng gõ và chỉ ra chỗ sai. */
export async function formatBody(id: string): Promise<void> {
  const body = bodyOf(id);
  if (!body || !isFormatted(body.type)) return;
  const { text, type: kind } = body;
  const indent = indentOf(useSettings.getState().editor);
  const pretty = await attempt(t('Chưa làm đẹp được'), () =>
    call('text.format', { text, kind, indent }),
  );
  const isStale = bodyOf(id)?.text !== text;
  if (pretty === null || isStale) return;
  editDoc<'request'>(id, (now) => ({ body: { ...now.body, text: pretty } }));
}
