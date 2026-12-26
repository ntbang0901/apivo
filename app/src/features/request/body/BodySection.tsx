import type { BodyDoc } from '@/engine/api';
import { FormatButton } from '@/features/parts/formatting/FormatButton';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { inheritedSetting, useAppSend, useLevels, useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { BodyContent, formatKindOf } from '../../parts/body/BodyContent';
import { bodyKinds, isDropped } from '../../parts/body/kinds';
import { OutsideNotice } from '../../parts/body/OutsideNotice';
import sections from '../sections/sections.module.css';
import styles from './BodySection.module.css';
import { SavedBodies } from './SavedBodies';

export function BodySection({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  if (!doc) return null;
  const { body } = doc;
  const change = (some: Partial<BodyDoc>) =>
    editDoc<'request'>(id, (now) => ({ body: { ...now.body, ...some } }));
  return (
    <div className={sections.fill}>
      <div className={styles.bar}>
        <Select
          size="sm"
          label={t('Kiểu body')}
          value={body.type}
          options={bodyKinds()}
          onChange={(type) => change({ type })}
        />
        <span className={styles.tools}>
          {formatKindOf(body) && body.text.trim() && <FormatButton id={id} />}
          <SavedBodies id={id} />
        </span>
      </div>
      <Dropped id={id} />
      <OutsideNotice body={body} />
      <BodyContent id={id} body={body} change={change} variables={variables} />
    </div>
  );
}

/** Nhiều app lặng lẽ bỏ body của GET. Ở đây người dùng được báo và có cách gửi. */
function Dropped({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const levels = useLevels(id);
  const app = useAppSend();
  if (!doc) return null;
  const { value } = inheritedSetting(levels, app, 'alwaysSendBody');
  if (!isDropped(doc.method, doc.body, doc.settings.alwaysSendBody ?? value ?? false)) return null;
  const { settings } = doc;
  return (
    <Banner
      kind="warn"
      actions={
        <Button
          size="sm"
          onClick={() =>
            editDoc<'request'>(id, { settings: { ...settings, alwaysSendBody: true } })
          }
        >
          {t('Vẫn gửi body')}
        </Button>
      }
    >
      {t('{method} thường không có body, nên body này sẽ không được gửi.', { method: doc.method })}
    </Banner>
  );
}
