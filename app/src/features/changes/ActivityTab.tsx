import { Activity } from 'lucide-react';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { nodeOf } from '@/state/tree';
import { Banner, EmptyState } from '@/ui/Notice';
import styles from './changes.module.css';
import { useStamp } from './state';
import { openVersion } from './VersionDialog';
import { VersionList } from './VersionList';

/** Dòng thời gian của cả workspace: ai tạo, sửa, chuyển, xóa, nhập gì. */
export function ActivityTab() {
  const stamp = useStamp();
  const { value: versions, problem } = useRefreshed(`activity ${stamp}`, () =>
    call('change.activity'),
  );
  return (
    <div className={styles.page}>
      {problem && <Banner kind="error">{problem}</Banner>}
      {versions && !versions.length && (
        <EmptyState icon={Activity} title={t('Chưa có hoạt động nào')}>
          {t('Tạo, sửa, chuyển, xóa hay nhập gì thì hiện ở đây.')}
        </EmptyState>
      )}
      {versions && versions.length > 0 && (
        <VersionList
          versions={versions}
          onOpen={(version, item) => {
            // Thứ còn đó thì mở ra, thứ đã mất thì xem bản cũ để lấy lại.
            if (item.action !== 'removed' && nodeOf(item.item)) openItem(item.item);
            openVersion({
              item: item.item,
              name: item.name,
              reference: version.reference,
              at: version.at,
              parts: item.parts,
            });
          }}
        />
      )}
    </div>
  );
}

export function ActivityLabel() {
  return (
    <>
      <Activity size={14} aria-hidden />
      <span>{t('Hoạt động')}</span>
    </>
  );
}
