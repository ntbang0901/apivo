import clsx from 'clsx';
import { Copy, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { CookieDraft, CookieView } from '@/engine/api';
import { errorMessage } from '@/engine/client';
import { sentence, t } from '@/i18n';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Select } from '@/ui/Select';
import { Checkbox } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import styles from './CookieTable.module.css';
import { isExpired, keyOf, slotOf } from './domains';
import { ExpiresCell } from './ExpiresCell';
import { changeCookie, removeCookies } from './state';
import { TextCell } from './TextCell';

export const sameSiteOptions = () => [
  { value: null, label: t('Not set') },
  { value: 'lax', label: 'Lax' },
  { value: 'strict', label: 'Strict' },
  { value: 'none', label: 'None' },
];

/** The text fields. They show their own errors, and what was typed stays to be fixed. */
type Typed = 'name' | 'value' | 'path' | 'expires';

export function CookieRow({ cookie, index }: { cookie: CookieView; index: number }) {
  const [problems, setProblems] = useState<Partial<Record<Typed, string>>>({});
  const { name } = cookie;
  const change = async (some: Partial<CookieDraft>): Promise<string | null> => {
    try {
      const problem = await changeCookie(slotOf(cookie), some);
      return problem && sentence(problem.message);
    } catch (error) {
      return sentence(errorMessage(error));
    }
  };
  // The error shows at the field just typed rather than the one the engine points at: this one holds the
  // unsaved text.
  const cell = (field: Typed) => ({
    field,
    problem: problems[field] ?? null,
    onProblem: (problem: string | null) =>
      setProblems((now) => ({ ...now, [field]: problem ?? undefined })),
  });
  const choose = async (some: Partial<CookieDraft>) => {
    const problem = await change(some);
    if (problem) toast(t("Couldn't change the cookie"), { kind: 'error', description: problem });
  };
  const expired = isExpired(cookie, Date.now());
  return (
    <tr
      data-row={keyOf(cookie)}
      aria-rowindex={index + 2}
      className={clsx(expired && styles.expired)}
    >
      <td>
        <TextCell
          {...cell('name')}
          label={t('Name')}
          value={name}
          onCommit={(text) => change({ name: text })}
        />
      </td>
      <td className={styles.value}>
        <TextCell
          {...cell('value')}
          label={t('Value of {name}', { name })}
          value={cookie.value}
          onCommit={(value) => change({ value })}
        />
      </td>
      <td>
        <TextCell
          {...cell('path')}
          label={t('Path of {name}', { name })}
          value={cookie.path}
          onCommit={(path) => change({ path })}
        />
      </td>
      <td>
        <ExpiresCell
          {...cell('expires')}
          label={t('Expiry of {name}', { name })}
          expires={cookie.expires}
          expired={expired}
          onCommit={(expires) => change({ expires })}
        />
      </td>
      <td className={styles.tick}>
        <Checkbox
          hideLabel
          label={t('Secure for {name}', { name })}
          checked={cookie.secure}
          onChange={(secure) => void choose({ secure })}
        />
      </td>
      <td className={styles.tick}>
        <Checkbox
          hideLabel
          label={t('HttpOnly for {name}', { name })}
          checked={cookie.httpOnly}
          onChange={(httpOnly) => void choose({ httpOnly })}
        />
      </td>
      <td className={styles.sameSite}>
        <Select
          plain
          size="sm"
          label={t('SameSite for {name}', { name })}
          value={cookie.sameSite}
          options={sameSiteOptions()}
          onChange={(sameSite) => void choose({ sameSite })}
        />
      </td>
      <td className={styles.tick}>
        <Checkbox
          hideLabel
          label={t('Send {name} to subdomains too', { name })}
          checked={!cookie.hostOnly}
          onChange={(wide) => void choose({ hostOnly: !wide })}
        />
      </td>
      <td>
        <span className={styles.actions}>
          <IconButton
            label={t('Copy the value of {name}', { name })}
            icon={Copy}
            size="sm"
            onClick={() => void copyText(cookie.value)}
          />
          <IconButton
            label={t('Delete {name}', { name })}
            icon={Trash2}
            size="sm"
            onClick={() => void removeCookies([cookie])}
          />
        </span>
      </td>
    </tr>
  );
}
