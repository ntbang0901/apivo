import { FileClock } from 'lucide-react';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import type { TabData } from '@/state/tabs';
import { nodeOf, useTree } from '@/state/tree';
import { Banner, EmptyState } from '@/ui/Notice';
import styles from './changes.module.css';
import { useStamp } from './state';
import { restoreTree } from './TreeRestore';
import { openVersion } from './VersionDialog';
import { VersionList } from './VersionList';

/** Lịch sử thay đổi của phần tử đang mở; của collection và folder là của mọi thứ bên trong. */
export function HistoryPanel({ tab }: { tab: TabData }) {
  const node = useTree(() => nodeOf(tab.id));
  const stamp = useStamp();
  const { value: versions, problem } = useRefreshed(`${tab.id} ${stamp}`, () =>
    call('change.list', { id: tab.id }),
  );
  if (!node) return <EmptyState title={t('Lưu request vào collection thì mới có lịch sử')} />;
  const isGroup = node.kind === 'collection' || node.kind === 'folder';
  return (
    <div className={styles.panel}>
      {problem && <Banner kind="error">{problem}</Banner>}
      {versions && !versions.length && (
        <EmptyState icon={FileClock} title={t('Chưa có thay đổi nào được ghi lại')}>
          {t('Từ lần lưu sau, mỗi bản cũ được giữ lại ở đây.')}
        </EmptyState>
      )}
      {versions && versions.length > 0 && (
        <VersionList
          versions={versions}
          current={isGroup ? undefined : tab.id}
          onOpen={(version, item) =>
            openVersion({
              item: item.item,
              name: item.name,
              reference: version.reference,
              at: version.at,
              parts: item.parts,
            })
          }
          onRestoreAll={
            isGroup
              ? ({ reference, at }) => restoreTree({ id: tab.id, name: node.name, reference, at })
              : undefined
          }
        />
      )}
    </div>
  );
}
