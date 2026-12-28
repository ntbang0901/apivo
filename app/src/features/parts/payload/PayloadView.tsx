import { openSearchPanel } from '@codemirror/search';
import type { EditorView } from '@codemirror/view';
import { Copy, Download, Search, WrapText } from 'lucide-react';
import { useRef, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { indentOf } from '@/editor/indent';
import type { PayloadKind } from '@/engine/api';
import { t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { useMemory } from '@/state/memory';
import { useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Banner } from '@/ui/Notice';
import { Select } from '@/ui/Select';
import { pretty } from '../formatting/pretty';
import { useLoaded } from '../useLoaded';
import { languageOfPayload, payloadOptions } from './kinds';
import styles from './Payload.module.css';
import { isBinary, viewedAs } from './payload';

const KINDS: readonly PayloadKind[] = ['text', 'json', 'xml', 'html', 'base64', 'hex'];

interface Props {
  /** Kiểu mà `text` đang được viết. */
  kind: PayloadKind;
  text: string;
  /** Số byte của cả nội dung. */
  size: number;
  /** `text` mới là phần đầu. */
  cut?: boolean;
  onMore?: () => void;
  onSave?: () => void;
}

/** Đọc một tin nhắn: đổi kiểu xem, xuống dòng, tìm, gập khối, chép, lưu ra file. */
export function PayloadView({ kind, text, size, cut = false, onMore, onSave }: Props) {
  const [chosen, setChosen] = useState<{ kind: PayloadKind; forBytes: boolean } | null>(null);
  const [isPage, setPage] = useState(false);
  const [wrap, setWrap] = useMemory('payload wrap', true, 'app');
  const indent = indentOf(useSettings((settings) => settings.editor));
  const view = useRef<EditorView | null>(null);
  // Byte xem như chữ thường ra toàn ký tự lạ, nên kiểu chữ chọn ở tin chữ không theo sang tin nhị
  // phân. Chọn ngay ở tin nhị phân thì là người dùng muốn vậy.
  const fits = chosen && (isBinary(chosen.kind) || !isBinary(kind) || chosen.forBytes);
  const shownAs = fits ? chosen.kind : kind;
  const raw = viewedAs(kind, text, shownAs);
  const format = !cut && (shownAs === 'json' || shownAs === 'xml') ? shownAs : null;
  const laidOut = useLoaded(format && `${format}\n${indent}\n${raw}`, () =>
    pretty(raw, format ?? 'json', indent),
  );
  const content = (format && laidOut.value) || raw;
  const isShowingPage = isPage && shownAs === 'html';
  return (
    <div className={styles.payload}>
      <div className={styles.bar}>
        <Select
          size="sm"
          plain
          label={t('View as')}
          value={shownAs}
          options={payloadOptions(KINDS)}
          onChange={(next) => setChosen({ kind: next, forBytes: isBinary(kind) })}
        />
        <span className={styles.size}>{formatBytes(size)}</span>
        <div className={styles.end}>
          {shownAs === 'html' && (
            <Button
              size="sm"
              variant={isPage ? 'default' : 'ghost'}
              aria-pressed={isPage}
              onClick={() => setPage(!isPage)}
            >
              {t('Show page')}
            </Button>
          )}
          <IconButton
            size="sm"
            icon={WrapText}
            label={t('Wrap lines')}
            active={wrap}
            disabled={isShowingPage}
            onClick={() => setWrap(!wrap)}
          />
          <IconButton
            size="sm"
            icon={Search}
            label={t('Find in content')}
            disabled={isShowingPage}
            onClick={() => view.current && openSearchPanel(view.current)}
          />
          <IconButton
            size="sm"
            icon={Copy}
            label={t('Copy content')}
            onClick={() => void copyText(content, cut ? t('Copied the part shown') : undefined)}
          />
          {onSave && (
            <Button size="sm" variant="ghost" icon={Download} onClick={onSave}>
              {t('Save to file…')}
            </Button>
          )}
        </div>
      </div>
      {cut && (
        <Banner
          actions={
            onMore && (
              <Button size="sm" onClick={onMore}>
                {t('Show more')}
              </Button>
            )
          }
        >
          {t('Only the start of the content is shown.')}
        </Banner>
      )}
      {format && laidOut.problem && (
        <Banner kind="warn">
          {t("Couldn't format it. {problem}. It is shown exactly as it is.", {
            problem: laidOut.problem,
          })}
        </Banner>
      )}
      {isShowingPage ? (
        <iframe title={t('Page in the message')} srcDoc={raw} sandbox="" className={styles.page} />
      ) : (
        <CodeEditor
          ref={view}
          label={t('Message content')}
          value={content}
          language={languageOfPayload(shownAs)}
          wrap={wrap}
          className={styles.text}
        />
      )}
    </div>
  );
}
