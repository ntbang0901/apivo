import { EllipsisVertical, KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { ScanFinding } from '@/engine/api';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { docOf, useDocs } from '@/state/docs';
import { openTab } from '@/state/tabs';
import { Button, IconButton } from '@/ui/Button';
import { Menu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { ignore, ignoreWithReason, keepInVariable, keepInVault } from './actions';
import { kindOfSecret, placeOfSecret } from './describe';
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
        <Banner kind="error">{t('Chưa soát bí mật được trọn vẹn: {problem}', { problem })}</Banner>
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
        ? t('Thay đổi chưa được ghi vào file cho tới khi xử lý xong.')
        : t('Nó đã nằm trong file. Chưa xử lý thì không lưu được thay đổi nào.')
      : settings?.inGit
        ? t('File này vào Git, nên ai lấy repo cũng đọc được.')
        : t('Nó đang nằm nguyên văn trong file của workspace.');
  return (
    <div className={styles.why}>
      {why}
      {others > 0 && <> {t('Còn {count} chỗ khác.', { count: others })}</>}
    </div>
  );
}

function Notice({ group, others }: { group: ScanFinding[]; others: number }) {
  // Chỉ nút vừa bấm mới quay, để không ai tưởng app đang cất vào biến khi hộp "Cất vào két" mở.
  const [busy, setBusy] = useState<'variable' | 'other' | null>(null);
  const [first] = group;
  if (!first) return null;
  const run = async (work: () => Promise<unknown>, what: 'variable' | 'other' = 'other') => {
    setBusy(what);
    try {
      await work();
    } finally {
      setBusy(null);
    }
  };
  const goTo = () => {
    const { item, pointer, from, to } = first;
    // Body đã lưu không có ô sửa riêng, phải lấy nó ra ở mục Body.
    const spot = pointer.startsWith('/savedBodies/')
      ? { pointer: '/body', from: 0, to: 0 }
      : { pointer, from, to };
    if (docOf(item)) void openPlace(item, spot);
  };
  return (
    <Banner kind="warn">
      <div className={styles.layout}>
        <div className={styles.about}>
          <div className={styles.title}>
            <strong>
              {t('{place} đang chứa {kind}', {
                place: placeOfSecret(first),
                kind: kindOfSecret(first),
              })}
            </strong>
            <code className={styles.value}>{first.masked}</code>
            {group.length > 1 && <span>{t('ở {count} chỗ', { count: group.length })}</span>}
          </div>
          <Why id={first.item} others={others} />
        </div>
        <div className={styles.actions}>
          <Button
            size="sm"
            variant="primary"
            icon={KeyRound}
            busy={busy === 'variable'}
            disabled={busy !== null}
            onClick={() => void run(() => keepInVariable(group), 'variable')}
          >
            {t('Cất vào biến bí mật')}
          </Button>
          <Menu
            items={() => [
              { label: t('Cất vào két…'), onSelect: () => void run(() => keepInVault(first)) },
              {
                label: t('Không phải bí mật, ghi lý do…'),
                onSelect: () => void run(() => ignoreWithReason(group)),
              },
              '-',
              {
                label: t('Mở trang bí mật bị lộ'),
                onSelect: () => openTab({ type: 'scan', id: 'scan' }),
              },
            ]}
          >
            <IconButton size="sm" icon={EllipsisVertical} label={t('Cách xử lý khác')} />
          </Menu>
          <Button size="sm" disabled={busy !== null} onClick={() => void run(() => ignore(group))}>
            {t('Không phải bí mật')}
          </Button>
          <Button size="sm" variant="ghost" onClick={() => putOff(group)}>
            {t('Để sau')}
          </Button>
          <Button size="sm" variant="ghost" onClick={goTo}>
            {t('Tới ô')}
          </Button>
        </div>
      </div>
    </Banner>
  );
}
