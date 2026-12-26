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

/** Dán một đoạn chép từ trình duyệt, curl hay log để thêm nhiều cookie một lần. */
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
      toastError(t('Chưa thêm được cookie'), error);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Dán cookie')}
      size="md"
      submitLabel={t('Thêm')}
      submitDisabled={!text.trim()}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <Field
        id="cookie-text"
        label={t('Header Cookie hoặc Set-Cookie')}
        error={isDomain ? null : message}
        hint={t('Nhiều cookie Set-Cookie thì mỗi cookie một dòng.')}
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
        label={t('Tên miền')}
        value={domain}
        onChange={(next) => {
          setDomain(next);
          setProblem(null);
        }}
        error={isDomain ? message : null}
        hint={t('Dùng cho cookie không tự ghi tên miền.')}
        placeholder="api.example.com"
      />
    </Dialog>
  );
}
