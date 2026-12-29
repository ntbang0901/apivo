import { useRef, useState } from 'react';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { openScratch, useSession } from '@/state/session';
import { activeItem, openNewRequest, whenTabsReady } from '@/state/tabs';
import { Button } from '@/ui/Button';
import { isCurl, openCurl } from './curl';
import styles from './QuickTry.module.css';
import { send } from './UrlBar';

const MOST_LINES = 6;

/** Tries an address or cURL command right on the welcome screen, with nothing to create first. */
export function QuickTry({ initial = '', onSent }: { initial?: string; onSent?: () => void }) {
  const [text, setText] = useState(initial);
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const form = useRef<HTMLFormElement>(null);
  const submit = async () => {
    if (busy) return;
    setBusy(true);
    const failed = await tryNow(text.trim());
    setBusy(false);
    if (failed === null) onSent?.();
    if (!form.current?.isConnected) return;
    setProblem(failed);
    // Already said right under the field just typed, so the welcome screen need not repeat it.
    if (failed) useSession.setState({ problem: null });
  };
  return (
    <form
      ref={form}
      className={styles.form}
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <textarea
        // biome-ignore lint/a11y/noAutofocus: the first thing a newcomer wants to do
        autoFocus
        data-first-focus
        className={styles.text}
        rows={Math.min(MOST_LINES, text.split('\n').length)}
        value={text}
        aria-label={t('Paste a URL or a cURL command')}
        aria-invalid={Boolean(problem)}
        placeholder={t('Paste a URL or a cURL command')}
        spellCheck={false}
        onChange={(event) => {
          setText(event.target.value);
          setProblem(null);
        }}
        onKeyDown={(event) => {
          if (event.key !== 'Enter' || event.shiftKey || event.nativeEvent.isComposing) return;
          event.preventDefault();
          void submit();
        }}
      />
      <Button type="submit" variant="primary" busy={busy}>
        {t('Send it')}
      </Button>
      {problem && (
        <p role="alert" className={styles.problem}>
          {problem}
        </p>
      )}
    </form>
  );
}

/**
 * Opens what was pasted in the open workspace, or in the scratch area if none, and sends at once. Returns why
 * it could not, in which case nothing opens; an empty string means the user gave up midway.
 */
async function tryNow(text: string): Promise<string | null> {
  let read = null;
  if (isCurl(text)) {
    try {
      read = await call('curl.parse', { text });
    } catch (error) {
      return errorMessage(error);
    }
  }
  if (useSession.getState().phase !== 'open' && !(await openScratch())) {
    return useSession.getState().problem ?? '';
  }
  await whenTabsReady();
  if (read) {
    await openCurl(read.requests, read.notes, text);
    // With several commands it only opens them, and the user picks which to send.
    const id = activeItem();
    if (id && read.requests.length === 1) void send(id);
  } else {
    const id = openNewRequest(text ? { url: text } : {});
    if (text) void send(id);
  }
  return null;
}
