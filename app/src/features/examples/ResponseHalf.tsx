import type { EditorView } from '@codemirror/view';
import { useId, useRef, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { PlacedTextField, PlaceWithin } from '@/editor/place';
import type { ExampleResponse } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import type { EditorSection } from '@/shell/registry';
import { editExample, type OwnedExample } from '@/state/examples';
import { useSection } from '@/state/sections';
import { Button } from '@/ui/Button';
import { statusTone } from '@/ui/Labels';
import { Banner, EmptyState } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { saveEmbedded } from '../parts/body/embedded';
import { type FormatKind, useFormatting } from '../parts/formatting';
import { FormatButton } from '../parts/formatting/FormatButton';
import { HeadersEditor } from '../parts/HeadersEditor';
import { ResponseHeader } from '../parts/responseHeader/ResponseHeader';
import styles from './ExampleTab.module.css';
import { extensionOf, languageOf, type ResponseLanguage } from './languages';
import { readStatus, STATUSES, showStatus } from './reasons';

const NONE: never[] = [];
export const RESPONSE_SECTIONS = 'example response';

const sectionsOf = (headers: number): EditorSection[] => [
  { id: 'body', order: 10, title: () => t('Body'), component: Nothing },
  {
    id: 'headers',
    order: 30,
    title: () => t('Headers'),
    component: Nothing,
    useMark: () => headers,
  },
];

/** This pane draws each section itself. */
const Nothing = () => null;

/** The response half of the example. */
export function ResponseHalf({ owned: { example } }: { owned: OwnedExample }) {
  const { id, response } = example;
  const [section, choose] = useSection(RESPONSE_SECTIONS, id, 'body');
  const change = (some: Partial<ExampleResponse>) =>
    editExample(id, (now) => ({ response: { ...now.response, ...some } }));
  return (
    <PlaceWithin at="/response">
      <div className={styles.half}>
        <ResponseHeader
          id={id}
          label={t('Sections of the response in the example')}
          sections={sectionsOf(response.headers.filter((row) => row.enabled).length)}
          current={section}
          onChange={choose}
        >
          <StatusField response={response} onChange={change} />
        </ResponseHeader>
        <div className={styles.content}>
          {section === 'body' ? (
            <Body id={id} response={response} change={change} />
          ) : (
            <div className={styles.page}>
              <HeadersEditor
                rows={response.headers}
                onChange={(headers) => change({ headers })}
                variables={NONE}
                inherited={NONE}
              />
            </div>
          )}
        </div>
      </div>
    </PlaceWithin>
  );
}

interface StatusProps {
  response: ExampleResponse;
  onChange: (some: Partial<ExampleResponse>) => void;
}

/** One field for both code and name: typing `404` fills in `Not Found`. */
function StatusField({ response, onChange }: StatusProps) {
  const [text, setText] = useState<string | null>(null);
  const list = useId();
  const pick = (next: string) => {
    const status = readStatus(next);
    if (!status) return;
    onChange(status);
    setText(null);
  };
  // The code has to be complete before it can be read: `4` or `40` is no code yet.
  const done = () => text !== null && pick(text);
  const isTyping = /^\s*\d{0,2}$/.test(text ?? '');
  const isWrong = text !== null && !isTyping && !readStatus(text);
  return (
    <>
      <span className={styles.dot} data-tone={statusTone(response.status)} />
      <PlacedTextField
        label={t('Status of the example')}
        showLabel={false}
        size="sm"
        place="/reason"
        placeholder="200 OK"
        list={list}
        className={styles.status}
        value={text ?? showStatus(response)}
        onChange={(next) => (STATUSES.includes(next) ? pick(next) : setText(next))}
        aria-invalid={isWrong || undefined}
        title={isWrong ? t('The status is a number from 100 to 999, such as 404') : undefined}
        onBlur={() => {
          done();
          // Unreadable text restores the old code, so nobody thinks it made it into the example.
          setText(null);
        }}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing) return;
          if (event.key === 'Enter') done();
          if (event.key === 'Escape') setText(null);
        }}
      />
      <datalist id={list}>
        {STATUSES.map((status) => (
          <option key={status} value={status} />
        ))}
      </datalist>
    </>
  );
}

interface BodyProps {
  id: string;
  response: ExampleResponse;
  change: (some: Partial<ExampleResponse>) => void;
}

const formatOf = (language: string): FormatKind | null =>
  language === 'json' || language === 'xml' ? language : null;

function Body({ id, response, change }: BodyProps) {
  const view = useRef<EditorView | null>(null);
  const language = languageOf(response);
  useFormatting(id, view, response.base64 ? null : formatOf(language));
  if (response.base64) return <Binary response={response} change={change} />;
  return (
    <>
      <div className={styles.answerBar}>
        <Select<ResponseLanguage>
          size="sm"
          label={t('Body content type')}
          value={response.language as ResponseLanguage}
          options={[
            { value: '', label: t('Detect from headers') },
            { value: 'json', label: 'JSON' },
            { value: 'xml', label: 'XML' },
            { value: 'html', label: 'HTML' },
            { value: 'text', label: t('Plain text') },
          ]}
          onChange={(next) => change({ language: next })}
        />
        {formatOf(language) && response.body.trim() && <FormatButton id={id} />}
      </div>
      {response.cut && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => change({ cut: false })}>
              {t('Treat as complete')}
            </Button>
          }
        >
          {t('The body was too long, so only its start was kept when saving.')}
        </Banner>
      )}
      <CodeEditor
        ref={view}
        label={t('Response body of the example')}
        value={response.body}
        onChange={(body) => change({ body })}
        language={language}
        stateKey={`${id} response`}
        place="/body"
        placeholder={language === 'json' ? '{ "id": 1 }' : ''}
        className={styles.code}
      />
    </>
  );
}

function Binary({ response, change }: Omit<BodyProps, 'id'>) {
  const size = Math.floor((response.body.replace(/[\s=]/g, '').length * 3) / 4);
  const save = () => saveEmbedded(`response.${extensionOf(response)}`, response.body);
  return (
    <EmptyState
      title={t('The body is binary data, {size}', { size: formatBytes(size) })}
      actions={
        <>
          <Button onClick={() => void save()}>{t('Save to a file…')}</Button>
          <Button onClick={() => change({ body: '', base64: false, cut: false })}>
            {t('Discard it and write the body as text')}
          </Button>
        </>
      }
    >
      {t("The content is kept intact, it just can't be edited as text.")}
    </EmptyState>
  );
}
