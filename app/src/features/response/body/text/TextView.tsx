import { EditorView } from '@codemirror/view';
import clsx from 'clsx';
import { type RefObject, useEffect, useRef, useState } from 'react';
import { FindBox } from '@/editor/find/FindBox';
import findStyles from '@/editor/find/FindPanel.module.css';
import { formatNumber, t } from '@/i18n';
import { formatBytes } from '@/i18n/units';
import { Button } from '@/ui/Button';
import { ContextMenu } from '@/ui/Menu';
import { Banner } from '@/ui/Notice';
import { toEnd } from '../../live/LiveText';
import { takePlace } from '../../live/place';
import { useWrap } from '../BodyBar';
import styles from '../BodySection.module.css';
import { isJson, languageOf } from '../kinds';
import { openLink } from '../openLink';
import { changeTools, useCalled, useTools } from '../state';
import type { Body } from '../useBody';
import { ValueFoot } from '../value/ValueFoot';
import { type Place, pouredOf, TextPane } from './TextPane';
import { type Pointed, pointAt, pointedAt, textMenu } from './textMenu';
import { useFind } from './useFind';
import { linkAt } from './viewer';

/** Each part is about 1 MB. Pouring more at once grows memory too fast. */
const MOST_PARTS = 64;
/** Above this, coloring one very long line can stall the interface over 200 ms. */
const MOST_COLORED = 20_000_000;
/** Reading field names and values of longer text costs too much memory. */
const MOST_ROLES = 5_000_000;

interface Props {
  id: string;
  body: Body;
  view: RefObject<EditorView | null>;
}

/** The body as text, with the find box and the path of the value under the cursor. */
export function TextView({ id, body, view }: Props) {
  const { text, info, isFromView } = body;
  const tools = useTools(id);
  const [wrap] = useWrap();
  const [shown, setShown] = useState(() => Math.max(MOST_PARTS, pouredOf(text.key)));
  /** The pane was rebuilt for a tab just reopened; this is not a new body. */
  const [isBack] = useState(() => pouredOf(text.key) > 0);
  const [ready, setReady] = useState(0);
  const colored = text.length <= MOST_COLORED || tools.colored === text.key;
  const [caret, setCaret] = useState<{ place: Place; hasMenu: boolean } | null>(null);
  const findInput = useCalled(id, 'findOpen');
  const pointed = useRef<Pointed | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const hasRoles = isJson(info.kind) && text.length <= MOST_ROLES;
  // Closing the find box returns focus to the text, to keep scrolling by keyboard.
  const closeFind = () => {
    changeTools(id, { findOpen: false });
    view.current?.focus();
  };
  const finding = useFind(view, text, shown, {
    isReady: ready >= Math.min(shown, text.parts),
    open: tools.findOpen,
    isBack,
    json: hasRoles,
    onClose: closeFind,
  });
  const hasValues = isJson(info.kind) && isFromView;
  const moveCaret = (place: Place) => {
    const now = view.current;
    if (!now) return;
    const { empty, head } = now.state.selection.main;
    setCaret({ place, hasMenu: hasValues || !empty || linkAt(now, head) !== undefined });
  };
  const caretMenu = () =>
    view.current ? textMenu(id, body, hasValues, pointedAt(view.current)) : [];
  const isCut = shown < text.parts;
  /**
   * A response just finished returns to where it was being read while arriving. In the formatted version the
   * lines differ.
   */
  const resume = () => {
    const { id, indent } = body.wanted.view;
    const place = takePlace('text', id);
    const now = view.current;
    if (place === undefined || indent || !now) return;
    if (place === 'end') toEnd(now);
    else now.dispatch({ effects: EditorView.scrollIntoView(place, { y: 'start' }) });
  };
  return (
    <>
      {!colored && languageOf(info.kind) !== 'text' && (
        <Banner
          actions={
            <Button size="sm" onClick={() => changeTools(id, { colored: text.key })}>
              {t('Color anyway')}
            </Button>
          }
        >
          {t('The body is {size}, so syntax colors are off to keep scrolling smooth.', {
            size: formatBytes(text.length),
          })}
        </Banner>
      )}
      {isCut && (
        <Banner
          kind="warn"
          actions={
            <Button size="sm" onClick={() => setShown(shown + MOST_PARTS)}>
              {t('Show more')}
            </Button>
          }
        >
          {t(
            'Showing about the first {shown} MB of {total} MB. Find only covers the part shown; copy and save still include everything.',
            { shown: formatNumber(shown), total: formatNumber(text.parts) },
          )}
        </Banner>
      )}
      <div
        ref={box}
        className={clsx(styles.text, findStyles.holder)}
        onContextMenuCapture={(event) => {
          pointed.current = pointAt(view.current, event);
        }}
      >
        {tools.findOpen && (
          <div className={findStyles.corner}>
            <FindBox
              find={finding}
              json={hasRoles}
              room={() => box.current?.clientWidth ?? 0}
              label={t('Search the body')}
              field={t('Text to find')}
              input={findInput}
            />
          </div>
        )}
        <ContextMenu
          items={() => (pointed.current ? textMenu(id, body, hasValues, pointed.current) : [])}
        >
          <div className={styles.text}>
            <TextPane
              label={t('Response body')}
              text={text}
              shown={shown}
              language={colored ? languageOf(info.kind) : 'text'}
              wrap={wrap}
              onPlace={moveCaret}
              onLink={(url) => void openLink(id, url)}
              onReady={() => {
                setReady(shown);
                resume();
              }}
              ref={view}
            />
          </div>
        </ContextMenu>
      </div>
      <ValueFoot
        id={id}
        body={body}
        place={(hasValues && info.hasPaths && caret?.place) || null}
        menu={caret?.hasMenu ? caretMenu : null}
        lines={isFromView ? info.lines : null}
      />
    </>
  );
}

/** Puts the cursor at a line and column, counted from 1 as in error messages. */
export function useGoTo(
  view: RefObject<EditorView | null>,
): (line: number, column: number) => void {
  const latest = useRef(view);
  useEffect(() => {
    latest.current = view;
  }, [view]);
  return (line, column) => {
    const now = latest.current.current;
    if (!now || line > now.state.doc.lines) return;
    const target = now.state.doc.line(line);
    const before = [...target.text].slice(0, column - 1).join('').length;
    now.dispatch({ selection: { anchor: target.from + before }, scrollIntoView: true });
    now.focus();
  };
}
