import type { BodyDoc, BodyKind } from '@/engine/api';
import { t } from '@/i18n';

interface KindInfo {
  value: BodyKind;
  label: string;
  description?: string;
}

export const bodyKinds = (): KindInfo[] => [
  { value: 'none', label: t('No body') },
  { value: 'json', label: 'JSON' },
  { value: 'multipart', label: 'form-data', description: t('Multipart, can include files') },
  { value: 'form', label: 'x-www-form-urlencoded', description: t('Text-only form') },
  { value: 'graphql', label: 'GraphQL' },
  { value: 'xml', label: 'XML' },
  { value: 'text', label: t('Plain text') },
  { value: 'html', label: 'HTML' },
  { value: 'javascript', label: 'JavaScript' },
  { value: 'file', label: t('File'), description: t('The whole file is the body') },
];

const TEXTS = ['json', 'xml', 'html', 'javascript', 'text'] as const;

export const isText = (kind: BodyKind): kind is (typeof TEXTS)[number] =>
  TEXTS.some((one) => one === kind);

export function hasBody(body: BodyDoc): boolean {
  switch (body.type) {
    case 'none':
      return false;
    case 'form':
      return body.form.some(({ enabled }) => enabled);
    case 'multipart':
      return body.parts.some(({ enabled }) => enabled);
    case 'file':
      return body.file !== '';
    case 'graphql':
      return body.query.trim() !== '';
    default:
      return body.text.trim() !== '';
  }
}

const WITHOUT_BODY = new Set(['GET', 'HEAD', 'COPY', 'PURGE', 'UNLOCK']);

/** The body has content but will not be sent, because this method usually has no body. */
export function isDropped(method: string, body: BodyDoc, alwaysSend: boolean): boolean {
  return !alwaysSend && hasBody(body) && WITHOUT_BODY.has(method.trim().toUpperCase());
}
