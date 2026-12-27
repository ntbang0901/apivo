import { unfoldAll } from '@codemirror/language';
import type { EditorView } from '@codemirror/view';
import {
  Braces,
  ChartColumn,
  ChevronDown,
  Copy,
  Download,
  Ellipsis,
  Eye,
  ListFilter,
  type LucideIcon,
  Search,
  Table2,
} from 'lucide-react';
import { type ReactNode, type RefObject, useRef } from 'react';
import type { CharsetSource, ContentKind, ResponseView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import type { EditorSection } from '@/shell/registry';
import { useShortcut } from '@/shell/shortcuts';
import { useMemory } from '@/state/memory';
import { showSection } from '@/state/sections';
import { useSettings } from '@/state/settings';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { toastError } from '@/ui/toast';
import { useFitRow } from '../../parts/responseHeader/fitRow';
import styles from './BodyBar.module.css';
import { CHARSETS, CHOICES, isEncoded, isText, kindName, type Mode, modeName } from './kinds';
import { saveMenu } from './save';
import { type Look, openTool } from './state';
import { foldDepth } from './text/viewer';
import type { Body } from './useBody';

interface Props {
  id: string;
  report: SendReport;
  response: ResponseView;
  body: Body | null;
  kind: ContentKind;
  mode: Mode;
  modes: Mode[];
  look: Look;
  onLook: (look: Look) => void;
  canFind: boolean;
  canCopy: boolean;
  canFilter: boolean;
  isFiltering: boolean;
  view: RefObject<EditorView | null>;
  /** Những phần xem khác nằm dưới mục body, ví dụ trang do script dựng. */
  views: EditorSection[];
}

/** Xuống dòng khi hết chỗ, chung cho mọi response và khởi đầu theo cài đặt soạn thảo. */
export function useWrap(): [boolean, (wrap: boolean) => void] {
  const initial = useSettings((settings) => settings.editor.wordWrap);
  return useMemory('response wrap', initial, 'app');
}

export function BodyBar(props: Props) {
  const { id, report, response, body, kind, mode, modes, look, onLook, views } = props;
  const { canFind, canCopy, canFilter, isFiltering, view } = props;
  const [wrap, setWrap] = useWrap();
  const find = useShortcut('response.find');
  const filter = useShortcut('response.filter');
  const row = useRef<HTMLDivElement>(null);
  useFitRow(row);
  const copyBody = async () => {
    try {
      await copyText((await body?.text.whole()) ?? '');
    } catch (error) {
      toastError(t('Chưa đọc hết được body'), error);
    }
  };
  const fold = (depth?: number) => () => view.current && foldDepth(view.current, depth);
  // Hàng hẹp thì nút bị cất vẫn phải bấm được, nên chúng hiện trong menu ba chấm.
  const isGone = (action: string) =>
    row.current?.querySelector(`[data-action=${action}][data-gone]`) != null;
  const hidden = (): MenuEntry[] => {
    const entries: (MenuEntry | false)[] = [
      isGone('filter') && { label: t('Lọc body'), onSelect: () => openTool(id, 'filterOpen') },
      isGone('find') && { label: t('Tìm trong body'), onSelect: () => openTool(id, 'findOpen') },
      isGone('copy') && { label: t('Chép body'), onSelect: () => void copyBody() },
      isGone('save') && {
        label: t('Lưu body thành file…'),
        items: saveMenu(report, response, body),
      },
    ];
    const shown = entries.filter((entry) => entry !== false);
    return shown.length ? [...shown, '-'] : [];
  };
  const more = (): MenuEntry[] => [
    ...hidden(),
    { label: t('Xuống dòng khi hết chỗ'), checked: wrap, onSelect: () => setWrap(!wrap) },
    '-',
    { label: t('Mở hết'), onSelect: () => view.current && unfoldAll(view.current) },
    { label: t('Gấp hết'), onSelect: fold() },
    { label: t('Gấp từ cấp {level}', { level: 1 }), onSelect: fold(1) },
    { label: t('Gấp từ cấp {level}', { level: 2 }), onSelect: fold(2) },
    { label: t('Gấp từ cấp {level}', { level: 3 }), onSelect: fold(3) },
  ];
  const isPreview = mode === 'preview';
  const isTable = ['json', 'msgpack', 'csv'].includes(kind);
  const preview = () => onLook({ ...look, mode: isPreview ? modes[0] : 'preview' });
  return (
    <div ref={row} className={styles.bar} data-response-row="body">
      <Menu items={() => formatMenu(props)}>
        <button type="button" className={styles.format} title={response.mime}>
          {mode === 'pretty' && (kind === 'json' || kind === 'msgpack') && (
            <Braces size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
          )}
          <span>
            {formatName(mode, kind, modes)}
            {body && !isEncoded(mode) && isText(kind) && kind !== 'msgpack' && (
              <Charset name={body.info.charset} />
            )}
          </span>
          <ChevronDown size={13} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
        </button>
      </Menu>
      {modes.includes('preview') && (
        <Toggle icon={isTable ? Table2 : Eye} pressed={isPreview} onClick={preview}>
          {isTable ? t('Bảng') : t('Xem trước')}
        </Toggle>
      )}
      {views.map((section) => (
        <Toggle
          key={section.id}
          icon={ChartColumn}
          pressed={false}
          onClick={() => showSection('response', id, section.id)}
        >
          {section.title()}
        </Toggle>
      ))}
      <span className={styles.end}>
        {canFilter && (
          <span data-shed="5" data-action="filter">
            <IconButton
              label={t('Lọc body')}
              icon={ListFilter}
              size="sm"
              shortcut={filter}
              className={isFiltering ? styles.filtering : undefined}
              data-filter-button
              onClick={() => openTool(id, 'filterOpen')}
            />
          </span>
        )}
        {canFind && (
          <span data-shed="4" data-action="find">
            <IconButton
              label={t('Tìm trong body')}
              icon={Search}
              size="sm"
              shortcut={find}
              onClick={() => openTool(id, 'findOpen')}
            />
          </span>
        )}
        {(canFilter || canFind) && <span className={styles.divider} data-shed="2" />}
        {canCopy && (
          // Không có menu ba chấm thì không có chỗ cất, nên nút ở lại.
          <span data-shed={canFind ? '2' : undefined} data-action="copy">
            <IconButton
              label={t('Chép body')}
              icon={Copy}
              size="sm"
              onClick={() => void copyBody()}
            />
          </span>
        )}
        <span data-shed={canFind ? '3' : undefined} data-action="save">
          <Menu align="end" items={() => saveMenu(report, response, body)}>
            <IconButton label={t('Lưu body thành file…')} icon={Download} size="sm" />
          </Menu>
        </span>
        {canFind && (
          <Menu align="end" items={more}>
            <IconButton label={t('Cách hiện chữ')} icon={Ellipsis} size="sm" data-more />
          </Menu>
        )}
      </span>
    </div>
  );
}

interface ToggleProps {
  icon: LucideIcon;
  pressed: boolean;
  onClick: () => void;
  children: ReactNode;
}

/** Nút bật tắt một cách xem. Hàng hẹp thì còn biểu tượng, tên vẫn đọc được. */
export function Toggle({ icon: Icon, pressed, onClick, children }: ToggleProps) {
  return (
    <button type="button" className={styles.toggle} aria-pressed={pressed} onClick={onClick}>
      <Icon size={14} strokeWidth={1.2} absoluteStrokeWidth aria-hidden />
      <span className={styles.words} data-shed="1">
        {children}
      </span>
    </button>
  );
}

/** UTF-8 là chuyện thường, chỉ bộ mã khác mới đáng nói. */
function Charset({ name }: { name: string }) {
  if (name === 'UTF-8') return null;
  return <> · {name}</>;
}

/** Loại không có bản làm đẹp thì viên ghi tên loại, vì "Gốc" lúc đó không nói thêm gì. */
const formatName = (mode: Mode, kind: ContentKind, modes: Mode[]) =>
  mode === 'hex' || mode === 'base64' || (mode === 'raw' && modes.includes('pretty'))
    ? modeName(mode, kind)
    : kindName(kind);

function formatMenu({ body, mode, look, onLook, response, kind }: Props): MenuEntry[] {
  const detected = kindName(body?.info.detected ?? response.language);
  const { mode: _, kind: chosen, ...rest } = look;
  const { charset, ...withoutCharset } = look;
  const choose = (next: ContentKind | null) => () => onLook(next ? { ...rest, kind: next } : rest);
  const isLaidOut = !isEncoded(mode) && mode !== 'raw';
  const see = (next: 'raw' | 'hex' | 'base64') => ({
    label: modeName(next, kind),
    checked: mode === next,
    onSelect: () => onLook({ ...look, mode: next }),
  });
  const source = body?.info.charsetSource;
  const isDecoded = isText(kind) && kind !== 'msgpack';
  return [
    { heading: t('Đọc body như'), detail: response.mime || t('Server không khai loại nội dung') },
    {
      label: t('Tự nhận ({name})', { name: detected }),
      checked: !chosen && isLaidOut,
      onSelect: choose(null),
    },
    ...CHOICES.map((one) => ({
      label: kindName(one),
      checked: chosen === one && isLaidOut,
      onSelect: choose(one),
    })),
    '-',
    // Nội dung không phải chữ thì "gốc" của nó chính là từng byte.
    isDecoded && see('raw'),
    see('hex'),
    see('base64'),
    isDecoded && '-',
    isDecoded && {
      label: t('Bộ mã chữ'),
      items: [
        {
          label: t('Tự nhận'),
          checked: !charset,
          hint: source && source !== 'chosen' ? `${body?.info.charset}, ${reasons()[source]}` : '',
          onSelect: () => onLook(withoutCharset),
        },
        ...CHARSETS.map((one) => ({
          label: one,
          checked: charset === one,
          onSelect: () => onLook({ ...look, charset: one }),
        })),
      ],
    },
  ];
}

const reasons = (): Record<Exclude<CharsetSource, 'chosen'>, string> => ({
  header: t('theo header'),
  mark: t('theo dấu ở đầu nội dung'),
  content: t('theo lời khai trong nội dung'),
  default: t('mặc định'),
});
