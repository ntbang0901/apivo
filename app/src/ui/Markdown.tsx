import clsx from 'clsx';
import { useEffect, useState } from 'react';
import { platform } from '@/platform';
import styles from './Markdown.module.css';
import { untrusted } from './untrusted';
import { visible } from './visible';

interface Props {
  source: string;
  className?: string;
  /** The words are an agent's: fetch nothing, and show where links go. */
  isUntrusted?: boolean;
}

/** The Markdown parser is heavy, so it is only loaded when there is a document to show. */
async function render(source: string, isUntrusted: boolean): Promise<string> {
  const [{ marked }, { default: purify }] = await Promise.all([
    import('marked'),
    import('dompurify'),
  ]);
  let html = await marked.parse(source, { gfm: true, breaks: true });
  if (isUntrusted) html = untrusted(html, visible);
  // Documents can come from someone else's collection, so no forms or styles may leak into the app.
  return purify.sanitize(html, {
    USE_PROFILES: { html: true },
    FORBID_TAGS: ['style', 'form', 'input', 'button', 'textarea', 'select'],
    FORBID_ATTR: ['style', 'id', 'class'],
  });
}

/** What it says without its marks, for reading out loud. */
export async function plainText(source: string): Promise<string> {
  const { marked } = await import('marked');
  const html = untrusted(await marked.parse(source, { gfm: true, breaks: true }), visible);
  return new DOMParser().parseFromString(html, 'text/html').body.textContent.trim();
}

export function Markdown({ source, className, isUntrusted = false }: Props) {
  const [html, setHtml] = useState('');
  useEffect(() => {
    let stale = false;
    void render(source, isUntrusted).then((next) => !stale && setHtml(next));
    return () => {
      stale = true;
    };
  }, [source, isUntrusted]);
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
