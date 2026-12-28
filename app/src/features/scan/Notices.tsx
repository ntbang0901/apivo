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

/** Cùng một bản che của cùng một loại là cùng một giá trị, trừ khi bản che giấu hết. */
function grouped(findings: ScanFinding[]): ScanFinding[][] {
  const groups = new Map<string, ScanFinding[]>();
  for (const one of findings) {
    const shows = /[^•]/.test(one.masked);
    const key = shows ? `${one.rule}|${one.masked}` : laterKey(one);
    groups.set(key, [...(groups.get(key) ?? []), one]);
  }
  return [...groups.values()];
}

/** Dải nhắc trên khung soạn khi phần tử còn bí mật viết thẳng. */
export function ScanNotices({ id }: { id: string }) {
  const findings = useScan((scan) => scan.found[id]);
  const later = useScan((scan) => scan.later);
  const problem = useScan((scan) => scan.problem);
  const groups = grouped((findings ?? []).filter((one) => !later.has(laterKey(one))));
  if (!groups.length && !problem) return null;
  // Mỗi lúc một chỗ: hai dải cùng lúc che mất ô đang sửa ở cửa sổ hẹp.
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

/** Vì sao đáng nhắc, và ở mức chặn thì cái gì đang bị giữ lại. */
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
  // Chỉ nút vừa bấm mới quay, để không ai tưởng app đang cất vào biến khi hộp "Cất vào két" mở.
  const [busy, setBusy] = useState<'variable' | 'other' | null>(null);
  const [first] = group;
  // Dataset chạy bằng SQL, mà SQL không đọc được từ két.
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
