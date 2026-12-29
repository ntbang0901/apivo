import { useState } from 'react';
import type { CookieProblem } from '@/engine/api';
import { call } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Field, TextField } from '@/ui/TextField';
import { toastError } from '@/ui/toast';
import styles from './CookiesTab.module.css';
import { announceAdded } from './state';

/** Paste text copied from a browser, curl or a log to add several cookies at once. */
export async function askForText(domain: string): Promise<void> {
  await openDialog<void>((close) => <PasteCookies domain={domain} close={close} />);
}

function PasteCookies({ domain: initial, close }: { domain: string; close: () => void }) {
  const [text, setText] = useState('');
  const [domain, setDomain] = useState(initial);
  const [problem, setProblem] = useState<CookieProblem | null>(null);
  const [busy, setBusy] = useState(false);
  const isDomain = problem?.field === 'domain';
  const message = problem && sentence(problem.message);
  const submit = async () => {
    setBusy(true);
    try {
      const { problem, done } = await call('cookies.paste', { text, domain });
      setProblem(problem);
      if (!done) return;
      close();
      await announceAdded(done);
    } catch (error) {
      toastError(t("Couldn't add the cookie"), error);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Paste cookies')}
      size="md"
      submitLabel={t('Add')}
      submitDisabled={!text.trim()}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <Field
        id="cookie-text"
        label={t('Cookie or Set-Cookie header')}
        error={isDomain ? null : message}
        hint={t('Put each Set-Cookie on its own line.')}
      >
        <textarea
          id="cookie-text"
          data-first-focus
          rows={6}
          value={text}
          spellCheck={false}
          placeholder={'sid=abc; theme=dark\nSet-Cookie: sid=abc; Path=/; HttpOnly'}
          aria-invalid={problem && !isDomain ? true : undefined}
          aria-describedby="cookie-text-note"
          className={styles.text}
          onChange={(event) => {
            setText(event.target.value);
            setProblem(null);
          }}
        />
      </Field>
      <TextField
        label={t('Domain')}
        value={domain}
        onChange={(next) => {
          setDomain(next);
          setProblem(null);
        }}
        error={isDomain ? message : null}
        hint={t("Used for cookies that don't name a domain.")}
        placeholder="api.example.com"
      />
    </Dialog>
  );
}
