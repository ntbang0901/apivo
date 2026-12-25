import { WandSparkles } from 'lucide-react';
import { CodeEditor } from '@/editor/CodeEditor';
import { FieldTable } from '@/editor/FieldTable';
import type { BodyDoc, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { editDoc, useDoc } from '@/state/docs';
import { inheritedSetting, useAppSend, useLevels, useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import sections from '../sections/sections.module.css';
import styles from './BodySection.module.css';
import { FileBody } from './FileBody';
import { canFormat, formatBody } from './format';
import { GraphqlEditor } from './GraphqlEditor';
import { bodyKinds, isDropped, isText } from './kinds';
import { OutsideNotice } from './OutsideNotice';
import { PartsTable } from './PartsTable';
import { SavedBodies } from './SavedBodies';

export function BodySection({ id }: { id: string }) {
  const doc = useDoc<'request'>(id);
  const variables = useVariables(useParent(id));
  const formatKeys = useShortcut('request.format');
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
          {canFormat(body) && (
            <Button
              size="sm"
              variant="ghost"
              icon={WandSparkles}
              shortcut={formatKeys}
              onClick={() => void formatBody(id)}
            >
              {t('Làm đẹp')}
            </Button>
          )}
          <SavedBodies id={id} />
        </span>
      </div>
      <Dropped id={id} />
      <OutsideNotice body={body} />
      <Content id={id} body={body} change={change} variables={variables} />
    </div>
  );
}

interface ContentProps {
  id: string;
  body: BodyDoc;
  change: (some: Partial<BodyDoc>) => void;
  variables: VisibleVariable[];
}

function Content({ id, body, change, variables }: ContentProps) {
  if (body.type === 'none') {
    return (
      <EmptyState title={t('Request này không có body')}>
        {t('Chọn một kiểu ở góc trên để bắt đầu soạn.')}
      </EmptyState>
    );
  }
  if (body.type === 'form') {
    return (
      <div className={sections.page}>
        <FieldTable
          label="x-www-form-urlencoded"
          place="/body/form"
          rows={body.form}
          onChange={(form) => change({ form })}
          variables={variables}
          multiline
        />
      </div>
    );
  }
  if (body.type === 'multipart') {
    return (
      <div className={sections.page}>
        <PartsTable
          parts={body.parts}
          onChange={(parts) => change({ parts })}
          variables={variables}
        />
      </div>
    );
  }
  if (body.type === 'file') {
    return (
      <FileBody file={body.file} onChange={(file) => change({ file })} variables={variables} />
    );
  }
  if (body.type === 'graphql') {
    return <GraphqlEditor id={id} body={body} change={change} variables={variables} />;
  }
  return (
    <CodeEditor
      label={t('Nội dung body')}
      value={body.text}
      onChange={(text) => change({ text })}
      language={isText(body.type) ? body.type : 'text'}
      variables={variables}
      stateKey={`${id} body`}
      place="/body/text"
      placeholder={body.type === 'json' ? '{ "name": "{{name}}" }' : ''}
      className={styles.code}
    />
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
