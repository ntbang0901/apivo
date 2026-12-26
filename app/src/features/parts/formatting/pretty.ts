import { call } from '@/engine/client';
import { t } from '@/i18n';
import { layoutChanges } from './layout';

export type FormatKind = 'json' | 'xml' | 'html' | 'javascript';

/** Trình bày lại cả đoạn. Ném lỗi kèm dòng và cột khi sai cú pháp. */
export async function pretty(text: string, kind: FormatKind, indent: string): Promise<string> {
  if (kind === 'json' || kind === 'xml') return call('text.format', { text, kind, indent });
  const beautify = (await import('js-beautify')).default;
  const isTab = indent === '\t';
  const options = {
    indent_size: isTab ? 1 : indent.length,
    indent_char: isTab ? '\t' : ' ',
    end_with_newline: text.endsWith('\n'),
    max_preserve_newlines: 2,
  };
  const next =
    kind === 'html'
      ? beautify.html(text, options)
      : beautify.js_beautify(text, {
          ...options,
          // Kiểu của thư viện chưa kể cách viết ghép này, dù tài liệu của nó có.
          brace_style: 'collapse,preserve-inline' as 'preserve-inline',
        });
  if (!layoutChanges(text, next)) {
    throw new Error(t('Làm đẹp ở đây sẽ đổi cả nội dung, nên chữ được giữ nguyên'));
  }
  return next;
}

/**
 * Trình bày lại một đoạn nằm giữa văn bản. Vài dòng liền nhau của một object hay một mảng JSON không
 * phải là JSON trọn vẹn, nên được đặt vào cặp ngoặc rồi lấy ra lại.
 */
export async function prettyPart(text: string, kind: FormatKind, indent: string): Promise<string> {
  try {
    return await pretty(text, kind, indent);
  } catch (error) {
    if (kind !== 'json') throw error;
    const [items = '', comma = ''] = /^([\s\S]*?)(,?)$/.exec(text)?.slice(1) ?? [];
    for (const [open, close] of ['{}', '[]'] as const) {
      const whole = await pretty(`${open}${items}${close}`, kind, indent).catch(() => null);
      if (whole === null) continue;
      const lines = whole.split('\n').slice(1, -1);
      return lines.map((line) => line.slice(indent.length)).join('\n') + comma;
    }
    throw error;
  }
}
