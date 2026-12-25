import { openSearchPanel } from '@codemirror/search';
import type { EditorView } from '@codemirror/view';
import { Copy, Download, Search } from 'lucide-react';
import { useRef, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { indentOf } from '@/editor/indent';
import type { CodeLanguage } from '@/editor/languages';
import type { ContentKind, ResponseView, SendReport } from '@/engine/api';
import { call, responseUrl } from '@/engine/client';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { platform } from '@/platform';
import { useMemory } from '@/state/memory';
import { useResponseText } from '@/state/responses';
import { useSends } from '@/state/send';
import { useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner, EmptyState } from '@/ui/Notice';
import { Segmented } from '@/ui/Toggle';
import { toast, toastError } from '@/ui/toast';
import { fileNameFor } from '../../request/save';
import { Failed } from '../Failed';
import styles from './BodySection.module.css';
import { Media } from './Media';
import { isMedia, languageOf, type ViewMode, viewsFor } from './views';

export function BodySection({ id }: { id: string }) {
  const report = useSends((state) => state.reports[id]);
  if (!report) return null;
  if (!report.response) return <Failed id={id} report={report} />;
  return <Body report={report} response={report.response} />;
}

/** Từ mức này trở lên thì hỏi trước, vì đưa cả body vào khung chữ làm app khựng lại. */
const LARGE = 20 * 1024 * 1024;

function Body({ report, response }: { report: SendReport; response: ResponseView }) {
  const { language: kind, size } = response;
  const modes = viewsFor(kind);
  const [wanted, setMode] = useMemory<ViewMode>(`response view ${kind}`, modes[0] ?? 'raw', 'app');
  const mode = modes.includes(wanted) ? wanted : (modes[0] ?? 'raw');
  const [allowLarge, setAllowLarge] = useState(false);
  const isText = mode === 'pretty' || mode === 'raw';
  const isHeld = isText && size > LARGE && !allowLarge;
  const indent = useSettings((settings) => indentOf(settings.editor));
  const { text, problem } = useResponseText(
    isText && !isHeld ? report.id : null,
    mode === 'pretty' ? indent : null,
  );
  const view = useRef<EditorView | null>(null);
  const names: Record<ViewMode, string> = {
    pretty: t('Đẹp'),
    raw: t('Nguyên văn'),
    page: t('Trang'),
    media: t('Xem'),
  };
  if (!size) {
    return (
      <EmptyState title={t('Response không có body')}>
        {t('Server chỉ trả về trạng thái và header.')}
      </EmptyState>
    );
  }
  return (
    <div className={styles.body}>
      <div className={styles.bar}>
        {modes.length > 1 && (
          <Segmented
            size="sm"
            label={t('Cách xem body')}
            value={mode}
            options={modes.map((value) => ({ value, label: names[value] }))}
            onChange={setMode}
          />
        )}
        <span className={styles.mime}>{response.mime || t('Không rõ loại nội dung')}</span>
        <span className={styles.tools}>
          {isText && (
            <>
              <IconButton
                label={t('Tìm trong body')}
                icon={Search}
                size="sm"
                disabled={!text?.text}
                onClick={() => view.current && openSearchPanel(view.current)}
              />
              <IconButton
                label={t('Chép body')}
                icon={Copy}
                size="sm"
                disabled={!text?.text}
                onClick={() => void copyText(text?.text ?? '')}
              />
            </>
          )}
          <IconButton
            label={t('Lưu body thành file…')}
            icon={Download}
            size="sm"
            onClick={() => void saveBody(report)}
          />
        </span>
      </div>
      {response.decodeError && <Banner kind="warn">{response.decodeError}</Banner>}
      {isHeld && (
        <Large
          size={size}
          onShow={() => setAllowLarge(true)}
          onSave={() => void saveBody(report)}
        />
      )}
      {problem && <Banner kind="error">{problem}</Banner>}
      {isText && !isHeld && text && (
        <Text key={mode} viewRef={view} id={report.id} kind={kind} text={text.text} />
      )}
      {mode === 'page' && (
        <iframe
          title={t('Trang mà server trả về')}
          src={responseUrl(report.id)}
          sandbox=""
          className={styles.page}
        />
      )}
      {mode === 'media' && (
        <Media kind={kind} mime={response.mime} url={responseUrl(report.id)} size={size} />
      )}
    </div>
  );
}

interface TextProps {
  viewRef: React.RefObject<EditorView | null>;
  id: string;
  kind: ContentKind;
  text: string | null;
}

function Text({ viewRef, id, kind, text }: TextProps) {
  if (text === null) {
    return (
      <EmptyState title={t('Nội dung này không phải là chữ')}>
        {isMedia(kind) ? null : t('Hãy lưu thành file để mở bằng chương trình khác.')}
      </EmptyState>
    );
  }
  return (
    <CodeEditor
      ref={viewRef}
      label={t('Body của response')}
      value={text}
      language={languageOf(kind) as CodeLanguage}
      stateKey={`response ${id}`}
      className={styles.code}
    />
  );
}

function Large({ size, onShow, onSave }: { size: number; onShow: () => void; onSave: () => void }) {
  return (
    <EmptyState
      title={t('Body nặng {size}', { size: formatBytes(size) })}
      actions={
        <>
          <Button icon={Download} onClick={onSave}>
            {t('Lưu thành file…')}
          </Button>
          <Button onClick={onShow}>{t('Vẫn hiện')}</Button>
        </>
      }
    >
      {t('Hiện cả body lớn có thể làm app chậm lại.')}
    </EmptyState>
  );
}

async function saveBody(report: SendReport): Promise<void> {
  try {
    const path = await platform.pickSavePath({
      title: t('Lưu response'),
      name: fileNameFor(report),
    });
    if (!path) return;
    await call('response.save', { id: report.id, path });
    toast(t('Đã lưu response'), {
      kind: 'ok',
      description: path,
      action: { label: t('Mở thư mục'), run: () => void platform.reveal(path) },
    });
  } catch (error) {
    toastError(t('Chưa lưu được response'), error);
  }
}
