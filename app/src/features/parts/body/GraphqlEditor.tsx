import type { EditorView } from '@codemirror/view';
import { useRef } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { useRevealMark } from '@/editor/place';
import type { BodyDoc, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Select } from '@/ui/Select';
import { useFormatting } from '../formatting';
import { FormatButton } from '../formatting/FormatButton';
import styles from './BodyContent.module.css';
import { operationNames } from './graphql';
import { JsonFlawNote, useJsonFlaws } from './JsonFlawNote';

interface Props {
  id: string;
  body: BodyDoc;
  change: (some: Partial<BodyDoc>) => void;
  variables: VisibleVariable[];
}

export function GraphqlEditor({ id, body, change, variables }: Props) {
  const heading = useRef<HTMLDivElement>(null);
  useRevealMark('/body/operationName', heading);
  const queryView = useRef<EditorView | null>(null);
  const variablesView = useRef<EditorView | null>(null);
  const { extension, found } = useJsonFlaws();
  useFormatting(id, queryView, 'graphql');
  useFormatting(id, variablesView, 'json');
  const names = operationNames(body.query);
  const chosen = body.operationName;
  const options = [...new Set([...names, ...(chosen ? [chosen] : [])])];
  return (
    <div className={styles.graphql}>
      <div className={styles.pane}>
        <div ref={heading} className={styles.heading}>
          {t('Truy vấn')}
          {(names.length > 1 || chosen) && (
            <Select
              plain
              size="sm"
              label={t('Thao tác được chạy')}
              value={chosen}
              options={[
                { value: '', label: t('Để server tự chọn') },
                ...options.map((name) => ({ value: name, label: name })),
              ]}
              onChange={(operationName) => change({ operationName })}
            />
          )}
          {body.query.trim() && <FormatButton id={id} view={queryView} />}
        </div>
        <CodeEditor
          ref={queryView}
          label={t('Truy vấn GraphQL')}
          value={body.query}
          onChange={(query) => change({ query })}
          language="graphql"
          variables={variables}
          stateKey={`${id} graphql`}
          place="/body/query"
          placeholder={'query {\n  \n}'}
          className={styles.code}
        />
      </div>
      <div className={styles.pane}>
        <div className={styles.heading}>
          {t('Biến của truy vấn')}
          {body.variables.trim() && <FormatButton id={id} view={variablesView} />}
        </div>
        <CodeEditor
          ref={variablesView}
          label={t('Biến của truy vấn')}
          value={body.variables}
          onChange={(text) => change({ variables: text })}
          language="json"
          variables={variables}
          extensions={extension}
          stateKey={`${id} graphql variables`}
          place="/body/variables"
          placeholder={'{ "id": 1 }'}
          className={styles.code}
        />
        <JsonFlawNote found={found} view={variablesView} />
      </div>
    </div>
  );
}
