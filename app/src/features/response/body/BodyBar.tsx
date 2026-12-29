import { unfoldAll } from '@codemirror/language';
import type { EditorView } from '@codemirror/view';
import {
  Braces,
  ChevronDown,
  Copy,
  Download,
  Ellipsis,
  Eye,
  ListFilter,
  Search,
  Table2,
} from 'lucide-react';
import { type ReactNode, type RefObject, useRef } from 'react';
import type { ContentKind, ResponseView, SendReport } from '@/engine/api';
import { t } from '@/i18n';
import { useShortcut } from '@/shell/shortcuts';
import { useMemory } from '@/state/memory';
import { useSettings } from '@/state/settings';
import { IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { Menu, type MenuEntry } from '@/ui/Menu';
import { toastError } from '@/ui/toast';
import { useFitRow } from '../../parts/responseHeader/fitRow';
import styles from './BodyBar.module.css';
import { formatMenu, formatName } from './formatMenu';
import { isEncoded, isText, type Mode } from './kinds';
import { saveMenu } from './save';
import { type Look, openTool } from './state';
import { Toggle } from './Toggle';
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
  /** A button to other views nested under the body section. */
  views: ReactNode[];
}

/** Wraps at the edge, shared by every response and starting from the editor setting. */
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
      toastError(t("Couldn't read the whole body"), error);
    }
  };
  const fold = (depth?: number) => () => view.current && foldDepth(view.current, depth);
  // In a narrow row, hidden buttons must still be usable, so they appear in the ellipsis menu.
  const isGone = (action: string) =>
    row.current?.querySelector(`[data-action=${action}][data-gone]`) != null;
  const hidden = (): MenuEntry[] => {
    const entries: (MenuEntry | false | null)[] = [
      isGone('filter') && {
        label: t('Filter the body'),
        onSelect: () => openTool(id, 'filterOpen'),
      },
      isGone('find') && { label: t('Search the body'), onSelect: () => openTool(id, 'findOpen') },
      isGone('copy') && body && { label: t('Copy body'), onSelect: () => void copyBody() },
      isGone('save') && {
        label: t('Save body to a file…'),
        items: saveMenu(report, response, body),
      },
    ];
    const shown = entries.filter((entry) => entry !== false && entry !== null);
    return shown.length ? [...shown, '-'] : [];
  };
  const more = (): MenuEntry[] => [
    ...hidden(),
    { label: t('Wrap long lines'), checked: wrap, onSelect: () => setWrap(!wrap) },
    '-',
    { label: t('Expand all'), onSelect: () => view.current && unfoldAll(view.current) },
    { label: t('Fold all'), onSelect: fold() },
    { label: t('Fold from level {level}', { level: 1 }), onSelect: fold(1) },
    { label: t('Fold from level {level}', { level: 2 }), onSelect: fold(2) },
    { label: t('Fold from level {level}', { level: 3 }), onSelect: fold(3) },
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
          {isTable ? t('Table') : t('Preview')}
        </Toggle>
      )}
      {views}
      <span className={styles.end}>
        {canFilter && (
          <span data-shed="5" data-action="filter">
            <IconButton
              label={t('Filter the body')}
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
              label={t('Search the body')}
              icon={Search}
              size="sm"
              shortcut={find}
              onClick={() => openTool(id, 'findOpen')}
            />
          </span>
        )}
        {(canFilter || canFind) && <span className={styles.divider} data-shed="2" />}
        {canCopy && (
          // Without an ellipsis menu there is nowhere to hide, so the button stays.
          <span data-shed={canFind ? '2' : undefined} data-action="copy">
            <IconButton
              label={t('Copy body')}
              icon={Copy}
              size="sm"
              disabled={!body}
              onClick={() => void copyBody()}
            />
          </span>
        )}
        <span data-shed={canFind ? '3' : undefined} data-action="save">
          <Menu align="end" items={() => saveMenu(report, response, body)}>
            <IconButton label={t('Save body to a file…')} icon={Download} size="sm" />
          </Menu>
        </span>
        {canFind && (
          <Menu align="end" items={more}>
            <IconButton label={t('Text display')} icon={Ellipsis} size="sm" data-more />
          </Menu>
        )}
      </span>
    </div>
  );
}

/** UTF-8 is ordinary; only another encoding is worth mentioning. */
function Charset({ name }: { name: string }) {
  if (name === 'UTF-8') return null;
  return <> · {name}</>;
}
