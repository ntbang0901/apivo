import { unfoldAll } from '@codemirror/language';
import type { EditorView } from '@codemirror/view';
import { ChevronDown, Copy, Download, Ellipsis, Filter, Search } from 'lucide-react';
import type { RefObject } from 'react';
import type { CharsetSource, ContentKind, ResponseView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useMemory } from '@/state/memory';
import { useSettings } from '@/state/settings';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { Segmented } from '@/ui/Toggle';
import { toastError } from '@/ui/toast';
import styles from './BodySection.module.css';
import { CHARSETS, CHOICES, isText, kindName, type Mode, modeName } from './kinds';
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
  view: RefObject<EditorView | null>;
}

/** Xuống dòng khi hết chỗ, chung cho mọi response và khởi đầu theo cài đặt soạn thảo. */
export function useWrap(): [boolean, (wrap: boolean) => void] {
  const initial = useSettings((settings) => settings.editor.wordWrap);
  return useMemory('response wrap', initial, 'app');
}

export function BodyBar(props: Props) {
  const { id, report, response, body, kind, mode, modes, look, onLook } = props;
  const { canFind, canCopy, canFilter, view } = props;
  const [wrap, setWrap] = useWrap();
  const find = useShortcut('response.find');
  const filter = useShortcut('response.filter');
  const copyBody = async () => {
    try {
      await copyText((await body?.text.whole()) ?? '');
    } catch (error) {
      toastError(t('Chưa đọc hết được body'), error);
    }
  };
  const fold = (depth?: number) => () => view.current && foldDepth(view.current, depth);
  const more: MenuEntry[] = [
    { label: t('Xuống dòng khi hết chỗ'), checked: wrap, onSelect: () => setWrap(!wrap) },
    '-',
    { label: t('Mở hết'), onSelect: () => view.current && unfoldAll(view.current) },
    { label: t('Gấp hết'), onSelect: fold() },
    { label: t('Gấp từ cấp {level}', { level: 1 }), onSelect: fold(1) },
    { label: t('Gấp từ cấp {level}', { level: 2 }), onSelect: fold(2) },
    { label: t('Gấp từ cấp {level}', { level: 3 }), onSelect: fold(3) },
  ];
  return (
    <div className={styles.bar}>
      {modes.length > 1 && (
        <Segmented
          size="sm"
          label={t('Cách xem body')}
          value={mode}
          options={modes.map((value) => ({ value, label: modeName(value, kind) }))}
          onChange={(mode) => onLook({ ...look, mode })}
        />
      )}
      <Menu items={() => kindMenu(props)}>
        <Button size="sm" variant="ghost" className={styles.kind} title={response.mime}>
          <span>
            {kindName(kind)}
            {body && isText(kind) && kind !== 'msgpack' && ` · ${body.info.charset}`}
          </span>
          <ChevronDown size={12} aria-hidden />
        </Button>
      </Menu>
      <span className={styles.tools}>
        {canFilter && (
          <IconButton
            label={t('Lọc body')}
            icon={Filter}
            size="sm"
            shortcut={filter}
            onClick={() => openTool(id, 'filterOpen')}
          />
        )}
        {canFind && (
          <IconButton
            label={t('Tìm trong body')}
            icon={Search}
            size="sm"
            shortcut={find}
            onClick={() => openTool(id, 'findOpen')}
          />
        )}
        {canCopy && (
          <IconButton
            label={t('Chép body')}
            icon={Copy}
            size="sm"
            onClick={() => void copyBody()}
          />
        )}
        <Menu align="end" items={() => saveMenu(report, response, body)}>
          <IconButton label={t('Lưu body thành file…')} icon={Download} size="sm" />
        </Menu>
        {canFind && (
          <Menu align="end" items={more}>
            <IconButton label={t('Cách hiện chữ')} icon={Ellipsis} size="sm" />
          </Menu>
        )}
      </span>
    </div>
  );
}

function kindMenu({ body, look, onLook, response, kind }: Props): MenuEntry[] {
  const detected = kindName(body?.info.detected ?? response.language);
  const { mode: _, kind: chosen, ...rest } = look;
  const { charset, ...withoutCharset } = look;
  const choose = (next: ContentKind | null) => () => onLook(next ? { ...rest, kind: next } : rest);
  const source = body?.info.charsetSource;
  return [
    { heading: t('Đọc body như'), detail: response.mime || t('Server không khai loại nội dung') },
    {
      label: t('Tự nhận ({name})', { name: detected }),
      checked: !chosen,
      onSelect: choose(null),
    },
    ...CHOICES.map((one) => ({
      label: kindName(one),
      checked: chosen === one,
      onSelect: choose(one),
    })),
    isText(kind) && kind !== 'msgpack' && '-',
    isText(kind) &&
      kind !== 'msgpack' && {
        label: t('Bộ mã chữ'),
        items: [
          {
            label: t('Tự nhận'),
            checked: !charset,
            hint:
              source && source !== 'chosen' ? `${body?.info.charset}, ${reasons()[source]}` : '',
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
