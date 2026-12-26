import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { Safe } from '@/shell/Safe';
import { SectionBar, useOpenSection } from '../parts/sections';
import { LinkLine } from './linked/LinkLine';
import styles from './RequestSections.module.css';

/** Các mục của request: Params, Xác thực, Headers, Body… do từng tính năng góp vào. */
export function RequestSections({ id }: { id: string }) {
  const sections = contributions('requestSections');
  const { current, choose } = useOpenSection('request', id, sections);
  if (!current) return null;
  const { component: Current } = current;
  return (
    <div className={styles.sections}>
      <SectionBar
        id={id}
        label={t('Các mục của request')}
        sections={sections}
        current={current.id}
        onChange={choose}
      />
      <LinkLine id={id} section={current.id} holds={current.holds} />
      <div className={styles.content}>
        <Safe place={`request:${current.id}`}>
          <Current key={current.id} id={id} />
        </Safe>
      </div>
    </div>
  );
}
