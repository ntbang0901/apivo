import { EllipsisVertical, KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { useDocs } from '@/state/docs';
import { openTab } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { ignore, ignoreWithReason, keepInVariable, keepInVault, showSpot } from './actions';
import { isMockCode, kindOfSecret, placeOfSecret } from './describe';
import styles from './Notices.module.css';
import { laterKey, putOff, useScan } from './state';

/** The same masked form of the same kind is the same value, unless the mask hides everything. */
function grouped(findings: ScanFinding[]): ScanFinding[][] {
  const groups = new Map<string, ScanFinding[]>();
  for (const one of findings) {
    const shows = /[^•]/.test(one.masked);
    const key = shows ? `${one.rule}|${one.masked}` : laterKey(one);
    groups.set(key, [...(groups.get(key) ?? []), one]);
  }
  return [...groups.values()];
}

/** The warning bar on an editor while the item still has a hardcoded secret. */
export function ScanNotices({ id }: { id: string }) {
  const findings = useScan((scan) => scan.found[id]);
  const later = useScan((scan) => scan.later);
  const problem = useScan((scan) => scan.problem);
  const groups = grouped((findings ?? []).filter((one) => !later.has(laterKey(one))));
  if (!groups.length && !problem) return null;
  // One place at a time: two bars together cover the field being edited in a narrow window.
  const [group, ...others] = groups;
  return (
    <div className={styles.notices}>
      {problem && (
        <Banner kind="error">
          {t('Secrets could not be checked fully: {problem}', { problem })}
        </Banner>
      )}
      {group && (
        <Notice key={laterKey(group[0] as ScanFinding)} group={group} others={others.length} />
      )}
    </div>
  );
}

/** Why it is worth mentioning, and in block mode what is being held back. */
function Why({ id, others }: { id: string; others: number }) {
  const settings = useScan((scan) => scan.settings);
  const isUnwritten = useDocs(({ docs }) => !docs[id]?.saved || docs[id].dirty);
  const why =
    settings?.mode === 'block'
      ? isUnwritten
        ? t('Your changes are not written to the file until this is resolved.')
        : t('It is already in the file. No change can be saved until this is resolved.')
      : settings?.inGit
        ? t('This file goes into Git, so anyone with the repository can read it.')
        : t("It's stored as plain text in the workspace files.");
  return (
    <div>
      {why}
      {others > 0 && <> {t('{count} more {count:place|places}.', { count: others })}</>}
    </div>
  );
}

function Notice({ group, others }: { group: ScanFinding[]; others: number }) {
  // Only the pressed button spins, so nobody thinks the app is storing into a variable when the vault dialog
  // opens.
  const [busy, setBusy] = useState<'variable' | 'other' | null>(null);
  const [first] = group;
  // Datasets run on SQL, and SQL cannot read from the vault.
  const isDataset = useDocs(({ docs }) => docs[first?.item ?? '']?.doc.kind === 'dataset');
  if (!first) return null;
  const isCode = group.some(isMockCode);
  const run = async (work: () => Promise<unknown>, what: 'variable' | 'other' = 'other') => {
    setBusy(what);
    try {
      await work();
    } finally {
      setBusy(null);
    }
  };
  return (
    <Banner kind="warn">
      <div className={styles.layout}>
        <div className={styles.about}>
          <div className={styles.title}>
            <strong>
              {t('{place} holds {kind}', {
                place: placeOfSecret(first),
                kind: kindOfSecret(first),
              })}
            </strong>
            <code className={styles.value}>{first.masked}</code>
            {group.length > 1 && (
              <span>{t('in {count} {count:place|places}', { count: group.length })}</span>
            )}
          </div>
          <Why id={first.item} others={others} />
        </div>
        <div className={styles.actions}>
          {!isCode && (
            <Button
              size="sm"
              variant="primary"
              icon={KeyRound}
              busy={busy === 'variable'}
              disabled={busy !== null}
              onClick={() => void run(() => keepInVariable(group), 'variable')}
            >
              {t('Move to a secret variable')}
            </Button>
          )}
          <Menu
            items={() => [
              !(isDataset || isCode) && {
                label: t('Move to the vault…'),
                onSelect: () => void run(() => keepInVault(first)),
              },
              {
                label: t('Not a secret, with a reason…'),
                onSelect: () => void run(() => ignoreWithReason(group)),
              },
              '-',
              {
                label: t('Open exposed secrets'),
                onSelect: () => openTab({ type: 'scan', id: 'scan' }),
              },
            ]}
          >
            <IconButton size="sm" icon={EllipsisVertical} label={t('Other ways to resolve it')} />
          </Menu>
          <Button size="sm" disabled={busy !== null} onClick={() => void run(() => ignore(group))}>
            {t('Not a secret')}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => putOff(group)}>
            {t('Later')}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => void showSpot(first)}>
            {t('Go to field')}
          </Button>
        </div>
      </div>
    </Banner>
  );
}
