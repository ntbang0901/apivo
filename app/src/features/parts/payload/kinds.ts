import type { CodeLanguage } from '@/editor/languages';
import type { PayloadKind } from '@/engine/api';
import { t } from '@/i18n';

export const payloadName = (kind: PayloadKind): string =>
  ({
    text: t('Text'),
    json: 'JSON',
    xml: 'XML',
    html: 'HTML',
    base64: 'Base64',
    hex: 'Hex',
  })[kind];

export const payloadOptions = (kinds: readonly PayloadKind[]) =>
  kinds.map((value) => ({ value, label: payloadName(value) }));

export const languageOfPayload = (kind: PayloadKind): CodeLanguage =>
  kind === 'json' || kind === 'xml' || kind === 'html' ? kind : 'text';
