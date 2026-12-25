import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { platform } from '@/platform';
import styles from './Markdown.module.css';

interface Props {
  source: string;
  className?: string;
}

/** Bộ đọc Markdown khá nặng nên chỉ tải khi có tài liệu để hiện. */
async function render(source: string): Promise<string> {
  const [{ marked }, { default: purify }] = await Promise.all([
    import('marked'),
    import('dompurify'),
  ]);
  const html = await marked.parse(source, { gfm: true, breaks: true });
  // Tài liệu có thể đến từ collection của người khác, nên không để form hay kiểu dáng lọt vào app.
  return purify.sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'textarea', 'select'],
    FORBID_ATTR: ['style', 'id', 'class'],
  });
}

export function Markdown({ source, className }: Props) {
  const [html, setHtml] = useState('');
  useEffect(() => {
    let stale = false;
    void render(source).then((next) => !stale && setHtml(next));
    return () => {
      stale = true;
    };
  }, [source]);
  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: chỉ chặn liên kết bên trong để mở bằng trình duyệt
    // biome-ignore lint/a11y/useKeyWithClickEvents: Enter trên liên kết cũng sinh ra sự kiện click
    <div
      className={clsx(styles.markdown, 'selectable', className)}
      onClick={(event) => {
        const link = (event.target as Element).closest('a');
        if (!link) return;
        event.preventDefault();
        if (/^(https?|mailto):/i.test(link.href)) void platform.openExternal(link.href);
      }}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}
