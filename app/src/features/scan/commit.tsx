import { KeyRound } from 'lucide-react';
import { useEffect, useState } from 'react';
import { create } from 'zustand';
import type { ScanCommit, ScanFinding } from '@/engine/api';
import { call, whileHere } from '@/engine/client';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import type { CommitCheck } from '@/shell/registry';
import { onEngine } from '@/state/events';
import { Button } from '@/ui/Button';
import { namedOr } from '@/ui/ItemName';
import { Banner } from '@/ui/Notice';
import { toast, toastError } from '@/ui/toast';
import { ignore, showSpot } from './actions';
import { isMockCode, kindOfSecret, placeOfSecret } from './describe';
import styles from './Notices.module.css';
import { isInPreset, openPresetWith } from './presets';

/** Nhiều hơn thì đẩy danh sách thay đổi ra khỏi màn hình. */
const SHOWN = 3;

interface Commit {
  result: ScanCommit | null;
  /** Những chỗ người dùng đã được cho xem. */
  seen: string;
  /** Tăng khi mức xử lý hay danh sách bỏ qua đổi. */
  changed: number;
}

export const useCommitScan = create<Commit>(() => ({ result: null, seen: '', changed: 0 }));

const signature = (findings: ScanFinding[]): string =>
  findings.map(({ item, pointer, from, masked }) => [item, pointer, from, masked].join()).join('|');

async function look(keys: string[]): Promise<ScanCommit | null> {
  const isHere = whileHere();
  const result = keys.length ? await call('scan.commit', { keys }) : null;
  if (!isHere()) return null;
  useCommitScan.setState({ result });
  return result;
}

/**
 * Ở mức chặn thì không commit khi còn bí mật. Ở mức nhắc, người dùng phải được thấy trước đã: lần
 * đầu dừng lại, bấm lần nữa mới đi tiếp. Việc máy tự làm thì không có ai để xem, nên luôn dừng.
 */
async function allows(keys: string[], quiet = false): Promise<boolean> {
  let result: ScanCommit | null;
  try {
    result = await look(keys);
  } catch (error) {
    toastError(t('Chưa soát được bí mật trước khi commit'), error);
    return false;
  }
  if (!result?.findings.length) return true;
  const found = signature(result.findings);
  if (result.mode === 'block') {
    toast(t('Còn bí mật viết thẳng trong mục sắp commit, nên chưa commit'), { kind: 'warn' });
    return false;
  }
  if (!quiet && useCommitScan.getState().seen === found) return true;
  if (!quiet) useCommitScan.setState({ seen: found });
  toast(t('Mục sắp commit còn bí mật viết thẳng'), {
    kind: 'warn',
    description: t('Xem trong khung Git. Vẫn muốn commit thì bấm Commit lần nữa.'),
  });
  return false;
}

function CommitSecrets({ keys, reads }: { keys: string[]; reads: number }) {
  const result = useCommitScan((commit) => commit.result);
  const changed = useCommitScan((commit) => commit.changed);
  const [isWhole, setWhole] = useState(false);
  const picked = keys.join('\n');
  // biome-ignore lint/correctness/useExhaustiveDependencies: `reads` và `changed` báo file đã đổi
  useEffect(() => {
    // Lỗi thì lúc bấm Commit sẽ báo.
    void look(picked ? picked.split('\n') : []).catch(() => {});
  }, [picked, reads, changed]);
  const findings = result?.findings ?? [];
  const found = signature(findings);
  useEffect(() => {
    if (found) useCommitScan.setState({ seen: found });
  }, [found]);
  if (!result || !findings.length) return null;
  const shown = isWhole ? findings : findings.slice(0, SHOWN);
  const hidden = findings.length - shown.length;
  // File không phải phần tử và code của mock thì app không sửa hộ được.
  const movable = findings.filter((one) => one.pointer !== '' && !isMockCode(one));
  const keep = () =>
    attempt(t('Chưa cất được'), async () => {
      announce([{ moved: await move(movable, { kind: 'variable' }) }]);
    });
  return (
    <Banner kind="warn">
      <strong>
        {result.mode === 'block'
          ? t('Chưa commit được vì còn bí mật viết thẳng')
          : t('Mục sắp commit còn bí mật viết thẳng')}
      </strong>
      <ul className={styles.list}>
        {shown.map((one) => (
          <li key={`${one.item} ${one.pointer} ${one.from} ${one.masked}`}>
            {one.pointer ? (
              <button type="button" className={styles.link} onClick={() => void showSpot(one)}>
                {t('{place} trong “{name}”', {
                  place: placeOfSecret(one),
                  name: namedOr(result.names[one.item] ?? ''),
                })}
              </button>
            ) : isInPreset(one) ? (
              <button
                type="button"
                className={styles.link}
                onClick={() => void openPresetWith(one.field)}
              >
                {t('{place} trong “{name}”', {
                  place: t('Header {name}', { name: one.field }),
                  name: t('Mẫu header'),
                })}
              </button>
            ) : (
              <div>{result.names[one.item] || one.item}</div>
            )}
            <div>
              {kindOfSecret(one)} <code className={styles.value}>{one.masked}</code>
            </div>
          </li>
        ))}
      </ul>
      {hidden > 0 && (
        <button type="button" className={styles.link} onClick={() => setWhole(true)}>
          {t('Còn {count} chỗ nữa.', { count: hidden })}
        </button>
      )}
      <div className={styles.actions}>
        {movable.length > 0 && (
          <Button size="sm" variant="primary" icon={KeyRound} onClick={() => void keep()}>
            {t('Cất vào biến bí mật')}
          </Button>
        )}
        {/* Nút này làm với mọi chỗ, nên phải cho xem hết đã. */}
        {hidden === 0 && (
          <Button size="sm" onClick={() => void ignore(findings)}>
            {t('Không phải bí mật')}
          </Button>
        )}
      </div>
    </Banner>
  );
}

export function watchCommit(): void {
  onEngine('scanChanged', () =>
    useCommitScan.setState(({ changed }) => ({ changed: changed + 1 })),
  );
}

export const commitCheck: CommitCheck = {
  id: 'scan',
  order: 10,
  allows,
  component: CommitSecrets,
};
