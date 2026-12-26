import type { EditorView } from '@codemirror/view';
import { useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { FieldTable } from '@/editor/FieldTable';
import type { BodyDoc, VisibleVariable } from '@/engine/api';
import { type FormatKind, useFormatting } from '@/features/parts/formatting';
import { FormatButton } from '@/features/parts/formatting/FormatButton';
import { t } from '@/i18n';
import { editDoc, useDoc } from '@/state/docs';
import { inheritedSetting, useAppSend, useLevels, useParent } from '@/state/inherited';
import { useVariables } from '@/state/variables';
import { Button } from '@/ui/Button';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import sections from '../sections/sections.module.css';
import styles from './BodySection.module.css';
import { FileBody } from './FileBody';
import { GraphqlEditor } from './GraphqlEditor';
import { JsonFlawNote, useJsonFlaws } from './JsonFlawNote';
import { bodyKinds, isDropped, isText } from './kinds';
import { OutsideNotice } from './OutsideNotice';
import { PartsTable } from './PartsTable';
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
  return <TextBody id={id} body={body} change={change} variables={variables} />;
}

const formatKindOf = ({ type }: BodyDoc): FormatKind | null =>
  type === 'json' || type === 'xml' || type === 'javascript' ? type : null;

function TextBody({ id, body, change, variables }: ContentProps) {
  const view = useRef<EditorView | null>(null);
  const { extension, found } = useJsonFlaws();
  const isJson = body.type === 'json';
  useFormatting(id, view, formatKindOf(body));
  return (
    <>
      <CodeEditor
        ref={view}
        label={t('Nội dung body')}
        value={body.text}
        onChange={(text) => change({ text })}
        language={isText(body.type) ? body.type : 'text'}
        variables={variables}
        extensions={isJson ? extension : undefined}
        stateKey={`${id} body`}
        place="/body/text"
        placeholder={isJson ? '{ "name": "{{name}}" }' : ''}
        className={styles.code}
      />
      {isJson && <JsonFlawNote found={found} view={view} />}
    </>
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
