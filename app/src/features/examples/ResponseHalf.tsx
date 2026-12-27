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

/** Nội dung từng mục do chính khung này vẽ. */
const Nothing = () => null;

/** Nửa ghi response của ví dụ. */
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
          label={t('Các mục của response trong ví dụ')}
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

/** Một ô cho cả mã lẫn tên: gõ `404` là có luôn `Not Found`. */
function StatusField({ response, onChange }: StatusProps) {
  const [text, setText] = useState<string | null>(null);
  const list = useId();
  const pick = (next: string) => {
    const status = readStatus(next);
    if (!status) return;
    onChange(status);
    setText(null);
  };
  // Mã phải gõ xong mới đọc được: `4` hay `40` chưa phải là mã nào.
  const done = () => text !== null && pick(text);
  const isTyping = /^\s*\d{0,2}$/.test(text ?? '');
  const isWrong = text !== null && !isTyping && !readStatus(text);
  return (
    <>
      <span className={styles.dot} data-tone={statusTone(response.status)} />
      <PlacedTextField
        label={t('Mã trạng thái của ví dụ')}
        showLabel={false}
        size="sm"
        place="/reason"
        placeholder="200 OK"
        list={list}
        className={styles.status}
        value={text ?? showStatus(response)}
        onChange={(next) => (STATUSES.includes(next) ? pick(next) : setText(next))}
        aria-invalid={isWrong || undefined}
        title={isWrong ? t('Mã trạng thái là số từ 100 tới 999, như 404') : undefined}
        onBlur={() => {
          done();
          // Chữ không đọc được thì trả lại mã cũ, để không ai tưởng nó đã vào ví dụ.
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
          label={t('Kiểu nội dung của body')}
          value={response.language as ResponseLanguage}
          options={[
            { value: '', label: t('Tự nhận theo header') },
            { value: 'json', label: 'JSON' },
            { value: 'xml', label: 'XML' },
            { value: 'html', label: 'HTML' },
            { value: 'text', label: t('Chữ trơn') },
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
              {t('Coi như đã đủ')}
            </Button>
          }
        >
          {t('Body quá dài nên lúc lưu chỉ giữ phần đầu.')}
        </Banner>
      )}
      <CodeEditor
        ref={view}
        label={t('Body của response trong ví dụ')}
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
      title={t('Body là dữ liệu nhị phân, {size}', { size: formatBytes(size) })}
      actions={
        <>
          <Button onClick={() => void save()}>{t('Lưu thành file…')}</Button>
          <Button onClick={() => change({ body: '', base64: false, cut: false })}>
            {t('Bỏ đi, viết body bằng chữ')}
          </Button>
        </>
      }
    >
      {t('Nội dung được giữ nguyên vẹn, chỉ không sửa được như chữ.')}
    </EmptyState>
  );
}
