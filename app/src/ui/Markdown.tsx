import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { platform } from '@/platform';
import styles from './Markdown.module.css';

interface Props {
  source: string;
  className?: string;
}

/** The Markdown parser is heavy, so it is only loaded when there is a document to show. */
async function render(source: string): Promise<string> {
  const [{ marked }, { default: purify }] = await Promise.all([
    import('marked'),
    import('dompurify'),
  ]);
  const html = await marked.parse(source, { gfm: true, breaks: true });
  // Documents can come from someone else's collection, so no forms or styles may leak into the app.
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
    // biome-ignore lint/a11y/noStaticElementInteractions: only intercepts inner links to open them in the browser
    // biome-ignore lint/a11y/useKeyWithClickEvents: Enter on a link also produces a click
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
