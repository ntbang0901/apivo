import { Activity } from 'lucide-react';
import { call } from '@/engine/client';
import { useRefreshed } from '@/features/parts/useLoaded';
import { t } from '@/i18n';
import { Banner, EmptyState } from '@/ui/Notice';
import styles from './changes.module.css';
import { useStamp } from './state';
import { openVersion } from './VersionDialog';
import { VersionList } from './VersionList';

/** The timeline of the whole workspace: who created, edited, moved, deleted or imported what. */
export function ActivityTab() {
  const stamp = useStamp();
  const { value: versions, problem } = useRefreshed(`activity ${stamp}`, () =>
    call('change.activity'),
  );
  return (
    <div className={styles.page}>
      {problem && <Banner kind="error">{problem}</Banner>}
      {versions && !versions.length && (
        <EmptyState icon={Activity} title={t('No activity yet')}>
          {t('Anything you create, change, move, delete or import shows up here.')}
        </EmptyState>
      )}
      {versions && versions.length > 0 && (
        <VersionList
          versions={versions}
          onOpen={(version, item) =>
            openVersion({
              item: item.item,
              name: item.name,
              reference: version.reference,
              at: version.at,
              parts: item.parts,
            })
          }
        />
      )}
    </div>
  );
}

export function ActivityLabel() {
  return (
    <>
      <Activity size={14} aria-hidden />
      <span>{t('Activity')}</span>
    </>
  );
}
