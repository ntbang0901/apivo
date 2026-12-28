import type { CharsetSource, ContentKind, ResponseView } from '@/engine/api';
import { t } from '@/i18n';
import type { MenuEntry } from '@/ui/Menu';
import { CHARSETS, CHOICES, isEncoded, isText, kindName, type Mode, modeName } from './kinds';
import type { Look } from './state';
import type { Body } from './useBody';

interface Shown {
  response: ResponseView;
  body: Body | null;
  kind: ContentKind;
  mode: Mode;
  look: Look;
  onLook: (look: Look) => void;
}

/** Loại không có bản làm đẹp thì viên ghi tên loại, vì "Gốc" lúc đó không nói thêm gì. */
export const formatName = (mode: Mode, kind: ContentKind, modes: Mode[]) =>
  mode === 'hex' || mode === 'base64' || (mode === 'raw' && modes.includes('pretty'))
    ? modeName(mode, kind)
    : kindName(kind);

export function formatMenu({ body, mode, look, onLook, response, kind }: Shown): MenuEntry[] {
  const detected = kindName(body?.info.detected ?? response.language);
  const { mode: _, kind: chosen, ...rest } = look;
  const { charset, ...withoutCharset } = look;
  const choose = (next: ContentKind | null) => () => onLook(next ? { ...rest, kind: next } : rest);
  const isLaidOut = !isEncoded(mode) && mode !== 'raw';
  const see = (next: 'raw' | 'hex' | 'base64') => ({
    label: modeName(next, kind),
    checked: mode === next,
    onSelect: () => onLook({ ...look, mode: next }),
  });
  const source = body?.info.charsetSource;
  const isDecoded = isText(kind) && kind !== 'msgpack';
  return [
    {
      heading: t('Read the body as'),
      detail: response.mime || t("The server didn't declare a content type"),
    },
    {
      label: t('Detect ({name})', { name: detected }),
      checked: !chosen && isLaidOut,
      onSelect: choose(null),
    },
    ...CHOICES.map((one) => ({
      label: kindName(one),
      checked: chosen === one && isLaidOut,
      onSelect: choose(one),
    })),
    '-',
    // Nội dung không phải chữ thì "gốc" của nó chính là từng byte.
    isDecoded && see('raw'),
    see('hex'),
    see('base64'),
    isDecoded && '-',
    isDecoded && {
      label: t('Character encoding'),
      items: [
        {
          label: t('Detect'),
          checked: !charset,
          hint: source && source !== 'chosen' ? `${body?.info.charset}, ${reasons()[source]}` : '',
          onSelect: () => onLook(withoutCharset),
        },
        ...CHARSETS.map((one) => ({
          label: one,
          checked: charset === one,
          onSelect: () => onLook({ ...look, charset: one }),
        })),
      ],
    },
  ];
}

const reasons = (): Record<Exclude<CharsetSource, 'chosen'>, string> => ({
  header: t('from the header'),
  mark: t('from the byte order mark'),
  content: t('declared in the content'),
  default: t('default'),
});
