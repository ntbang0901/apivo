import { useState } from 'react';
import type { CookieDraft, CookieField, CookieProblem } from '@/engine/api';
import { sentence, t } from '@/i18n';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Select } from '@/ui/Select';
import { Field, TextField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { domainOf, useCookieDomain } from '../parts/cookies';
import { sameSiteOptions } from './CookieRow';
import styles from './CookiesTab.module.css';
import { fromInputTime, toInputTime } from './domains';
import { addCookie } from './state';

/** Hỏi một cookie mới. Chỗ sai được báo ngay tại ô, hộp thoại vẫn mở. */
export async function askForCookie(domain: string): Promise<void> {
  await openDialog<void>((close) => <AddCookie domain={domain} close={close} />);
}

function AddCookie({ domain, close }: { domain: string; close: () => void }) {
  const [draft, setDraft] = useState<CookieDraft>({
    name: '',
    value: '',
    domain,
    hostOnly: true,
    path: '/',
    expires: null,
    secure: false,
    httpOnly: false,
    sameSite: null,
  });
  const [problem, setProblem] = useState<CookieProblem | null>(null);
  const [busy, setBusy] = useState(false);
  const change = (some: Partial<CookieDraft>) => {
    setDraft({ ...draft, ...some });
    if (problem && problem.field in some) setProblem(null);
  };
  const errorAt = (field: CookieField) =>
    problem?.field === field ? sentence(problem.message) : null;
  const submit = async () => {
    setBusy(true);
    try {
      const found = await addCookie(draft);
      setProblem(found);
      if (found) return;
      const typed = draft.domain.trim().replace(/^\./, '');
      useCookieDomain.setState({ domain: domainOf(`http://${typed}`) ?? typed });
      toast(t('Đã thêm cookie “{name}”', { name: draft.name.trim() }), { kind: 'ok' });
      close();
    } catch (error) {
      toastError(t('Chưa thêm được cookie'), error);
    } finally {
      setBusy(false);
    }
  };
  return (
    <Dialog
      title={t('Thêm cookie')}
      submitLabel={t('Thêm')}
      busy={busy}
      onClose={close}
      onSubmit={() => void submit()}
    >
      <TextField
        label={t('Tên miền')}
        value={draft.domain}
        onChange={(domain) => change({ domain })}
        error={errorAt('domain')}
        placeholder="api.example.com"
      />
      <div className={styles.pair}>
        <TextField
          label={t('Tên')}
          mono
          value={draft.name}
          onChange={(name) => change({ name })}
          error={errorAt('name')}
          {...(domain ? { 'data-first-focus': true } : {})}
        />
        <TextField
          label={t('Giá trị')}
          mono
          value={draft.value}
          onChange={(value) => change({ value })}
          error={errorAt('value')}
        />
        <TextField
          label={t('Đường dẫn')}
          mono
          value={draft.path}
          onChange={(path) => change({ path })}
          error={errorAt('path')}
        />
        <TextField
          label={t('Hết hạn')}
          type="datetime-local"
          value={draft.expires === null ? '' : toInputTime(draft.expires)}
          onChange={(text) => change({ expires: fromInputTime(text) })}
          error={errorAt('expires')}
          hint={t('Để trống là theo phiên')}
        />
      </div>
      <Field id="same-site" label="SameSite">
        <Select
          id="same-site"
          label="SameSite"
          value={draft.sameSite}
          options={sameSiteOptions()}
          onChange={(sameSite) => change({ sameSite })}
        />
      </Field>
      <div className={styles.flags}>
        <Checkbox label="Secure" checked={draft.secure} onChange={(secure) => change({ secure })} />
        <Checkbox
          label="HttpOnly"
          checked={draft.httpOnly}
          onChange={(httpOnly) => change({ httpOnly })}
        />
        <Checkbox
          label={t('Gửi cho cả các tên miền con')}
          checked={!draft.hostOnly}
          onChange={(wide) => change({ hostOnly: !wide })}
        />
      </div>
    </Dialog>
  );
}
