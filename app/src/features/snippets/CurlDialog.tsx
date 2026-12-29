import { CodeXml, Plus } from 'lucide-react';
import { useEffect, useMemo, useState } from 'react';
import type { Compose, CurlNote, RequestDoc } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { attempt } from '../parts/items';
import { describeNote, openCurl, titleFor } from '../request/curl';
import styles from './CurlDialog.module.css';
import { SnippetView } from './SnippetView';

/** Waits for the user to stop typing. */
const DELAY = 150;

/** Paste a cURL command copied from elsewhere, get code in your language. */
export async function openCurlConverter(text = ''): Promise<void> {
  await openDialog((close) => <CurlDialog initial={text} close={close} />);
}

interface Parsed {
  requests: RequestDoc[];
  notes: CurlNote[];
  problem: string | null;
}

const NOTHING: Parsed = { requests: [], notes: [], problem: null };

/** A half-typed wrong command keeps the previous readable result, so the code beside does not flash. */
function useParsed(text: string): Parsed {
  const [parsed, setParsed] = useState(NOTHING);
  useEffect(() => {
    if (!text.trim()) return setParsed(NOTHING);
    let stale = false;
    const read = async () => {
      try {
        const found = await call('curl.parse', { text });
        if (!stale) setParsed({ ...found, problem: null });
      } catch (error) {
        const problem = errorMessage(error);
        if (!stale) setParsed((before) => ({ ...before, problem }));
      }
    };
    const timer = setTimeout(read, DELAY);
    return () => {
      stale = true;
      clearTimeout(timer);
    };
  }, [text]);
  return parsed;
}

function CurlDialog({ initial, close }: { initial: string; close: () => void }) {
  const [text, setText] = useState(initial);
  const [chosen, choose] = useState(0);
  const { requests, notes, problem } = useParsed(text);
  const index = Math.min(chosen, requests.length - 1);
  const doc = requests[index];
  const request = useMemo((): Compose | null => {
    if (!doc) return null;
    // The note about cookies the app holds is about the app, not this command.
    return { doc: { ...doc, settings: { ...doc.settings, useCookies: false } } };
  }, [doc]);
  const create = async () => {
    // What was just typed may be newer than the result shown.
    const found = await attempt(t("Couldn't read the cURL command"), () =>
      call('curl.parse', { text }),
    );
    if (!found) return;
    close();
    await openCurl(found.requests, found.notes, text);
  };
  return (
    <Dialog
      title={t('Convert a cURL command to code')}
      size="lg"
      flush
      onClose={close}
      extra={
        <Button
          icon={Plus}
          disabled={!requests.length || problem !== null}
          onClick={() => void create()}
        >
          {titleFor(requests)}
        </Button>
      }
    >
      <div className={styles.converter}>
        <div className={styles.columns}>
          <div className={styles.source}>
            <label className={styles.command}>
              <span className={styles.label}>{t('cURL command')}</span>
              <textarea
                data-first-focus
                className={styles.text}
                value={text}
                spellCheck={false}
                autoComplete="off"
                autoCorrect="off"
                placeholder="curl https://api.example.com/users -H 'Accept: application/json'"
                onChange={(event) => setText(event.target.value)}
              />
            </label>
            {problem !== null ? (
              <Banner kind="error">{sentence(problem)}</Banner>
            ) : (
              notes.length > 0 && (
                <Banner kind="warn">
                  {notes.map(describeNote).map((line) => (
                    <p key={line}>{line}</p>
                  ))}
                </Banner>
              )
            )}
          </div>
          <div className={styles.result}>
            {requests.length > 1 && (
              <div className={styles.which}>
                <Select
                  label={t('Command shown')}
                  value={index}
                  options={requests.map(({ method, url }, value) => ({
                    value,
                    label: `${value + 1}. ${method} ${url}`,
                  }))}
                  onChange={choose}
                />
              </div>
            )}
            {request ? (
              <SnippetView request={request} literal />
            ) : (
              <EmptyState icon={CodeXml} title={t('The code will show up here')}>
                {t('Paste a cURL command copied from a browser, some docs or a terminal.')}
              </EmptyState>
            )}
          </div>
        </div>
      </div>
    </Dialog>
  );
}
