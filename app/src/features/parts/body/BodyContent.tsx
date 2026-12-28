import type { EditorView } from '@codemirror/view';
import { useMemo, useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { FieldTable } from '@/editor/FieldTable';
import type { BodyDoc, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { useHeldScroll } from '@/state/held';
import { EmptyState } from '@/ui/Notice';
import { type FormatKind, useFormatting } from '../formatting';
import styles from './BodyContent.module.css';
import { FileBody } from './FileBody';
import { GraphqlEditor } from './GraphqlEditor';
import { JsonFlawNote, useJsonFlaws } from './JsonFlawNote';
import { isText } from './kinds';
import { useLanguageUndo } from './languageUndo';
import { PartsTable } from './PartsTable';

interface Props {
  /** Thứ đang được soạn: request, hoặc một ví dụ của nó. */
  id: string;
  body: BodyDoc;
  change: (some: Partial<BodyDoc>) => void;
  variables: VisibleVariable[];
}

/** Nội dung của body theo kiểu đang chọn. */
export function BodyContent({ id, body, change, variables }: Props) {
  const scroll = useHeldScroll(`body ${body.type} ${id}`);
  if (body.type === 'none') {
    return (
      <EmptyState title={t('Request này không có body')}>
        {t('Chọn một kiểu ở hàng trên để bắt đầu soạn.')}
      </EmptyState>
    );
  }
  if (body.type === 'form') {
    return (
      <div ref={scroll} className={styles.rows}>
        <FieldTable
          untitled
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
      <div ref={scroll} className={styles.rows}>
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

export const formatKindOf = ({ type }: Pick<BodyDoc, 'type'>): FormatKind | null =>
  type === 'json' || type === 'xml' || type === 'javascript' ? type : null;

function TextBody({ id, body, change, variables }: Props) {
  const view = useRef<EditorView | null>(null);
  const { extension, found } = useJsonFlaws();
  const isJson = body.type === 'json';
  const languages = useLanguageUndo(view, body.type, (type) => change({ type }));
  const extensions = useMemo(
    () => (isJson ? [languages, extension] : languages),
    [isJson, languages, extension],
  );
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
        extensions={extensions}
        stateKey={`${id} body`}
        place="/body/text"
        placeholder={isJson ? '{ "name": "{{name}}" }' : ''}
        className={styles.code}
      />
      {isJson && <JsonFlawNote found={found} view={view} />}
    </>
  );
}
