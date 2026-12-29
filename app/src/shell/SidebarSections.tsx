import { ChevronDown } from 'lucide-react';
import {
  type DragEvent,
  Fragment,
  type KeyboardEvent,
  useLayoutEffect,
  useRef,
  useState,
} from 'react';
import { useSidebarQuery } from '@/state/sidebarQuery';
import { closeSection, openSection, useOpenSections } from './openSections';
import { OPEN_DELAY } from './Rail';
import type { SidebarView } from './registry';
import { Safe } from './Safe';
import { SectionDivider } from './SectionDivider';
import styles from './SidebarSections.module.css';
import { LEAST_SECTION, useSectionSizes } from './sectionSizes';
import { SectionSlot } from './sectionSlot';

/** A collapsible section header, divider included. */
const SHUT = 25;

/**
 * The sections really open: with room every section the user opened, otherwise the least recently used
 * collapse. Only a matter of drawing; a taller window opens them again.
 */
export function fitting(open: string[], shown: string[], height: number): Set<string> {
  const mine = open.filter((id) => shown.includes(id));
  if (!height) return new Set(mine);
  let room = mine.length;
  while (room > 1 && height - (shown.length - room) * SHUT < room * LEAST_SECTION) room--;
  return new Set(mine.slice(mine.length - room));
}

/**
 * The Items tab's collapsible sections. Open ones share the free room and scroll on their own; collapsed ones
 * are only a header.
 */
export function SidebarSections({ views }: { views: SidebarView[] }) {
  const stack = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  const open = useOpenSections();
  const shown = fitting(
    open,
    views.map(({ id }) => id),
    height,
  );
  useLayoutEffect(() => {
    const element = stack.current;
    if (!element) return;
    const observer = new ResizeObserver(() => setHeight(element.clientHeight));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const opened = views.filter(({ id }) => shown.has(id)).map(({ id }) => id);
  const sizes = useSectionSizes(opened);
  return (
    <div ref={stack} className={styles.stack}>
      {views.map((view) => {
        const isOpen = shown.has(view.id);
        const above = opened[opened.indexOf(view.id) - 1];
        const share = above ? sizes(above) / (sizes(above) + sizes(view.id)) : 0;
        return (
          <Fragment key={view.id}>
            {isOpen && above && (
              <SectionDivider id={view.id} stack={stack} share={Math.round(share * 100)} />
            )}
            <Section view={view} open={isOpen} size={sizes(view.id)} />
          </Fragment>
        );
      })}
    </div>
  );
}

interface SectionProps {
  view: SidebarView;
  open: boolean;
  size: number;
}

function Section({ view, open, size }: SectionProps) {
  const { id, title, component: View, run, note: Note, useMatches } = view;
  const [slot, setSlot] = useState<HTMLElement | null>(null);
  const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);
  const name = title();
  const toggle = () => (run ? void run() : open ? closeSection(id) : openSection(id));
  const onKeyDown = (event: KeyboardEvent<HTMLElement>) => {
    if (event.nativeEvent.isComposing || run) return;
    if (event.key === 'ArrowRight') openSection(id);
    else if (event.key === 'ArrowLeft') closeSection(id);
    else if (event.key === 'ArrowDown' && open) {
      const first = event.currentTarget
        .closest('section')
        ?.querySelector<HTMLElement>('[data-body] :is([role="tree"], button, input)');
      first?.focus();
    } else return;
    event.preventDefault();
  };
  const openLater = (event: DragEvent) => {
    if (open || run || !event.dataTransfer.types.some((type) => type.includes('x-s1post'))) return;
    clearTimeout(waiting.current);
    waiting.current = setTimeout(() => openSection(id), OPEN_DELAY);
  };
  return (
    <section
      aria-label={name}
      data-section={id}
      data-open={open || undefined}
      className={styles.section}
      style={open ? { flex: `${size} 1 0px`, minHeight: LEAST_SECTION } : undefined}
    >
      {/*
       * biome-ignore lint/a11y/noStaticElementInteractions: only to open a section when something is dragged
       * over it
       */}
      <header
        className={styles.header}
        onDragEnter={openLater}
        onDragLeave={() => clearTimeout(waiting.current)}
        onDrop={() => clearTimeout(waiting.current)}
      >
        <h2 className={styles.title}>
          <button
            type="button"
            className={styles.toggle}
            aria-expanded={run ? undefined : open}
            onClick={toggle}
            onKeyDown={onKeyDown}
          >
            {run ? <span className={styles.gap} /> : <ChevronDown size={12} aria-hidden />}
            {name}
          </button>
        </h2>
        {!open && (
          <span className={styles.note}>
            {useMatches ? <Matches useMatches={useMatches} note={Note} /> : Note && <Note />}
          </span>
        )}
        <span ref={setSlot} className={styles.actions} />
      </header>
      {open && View && (
        // Working in a section makes it the most recently used: it collapses last when tight.
        <div
          className={styles.body}
          data-body
          onPointerDownCapture={() => openSection(id)}
          onFocusCapture={() => openSection(id)}
        >
          <SectionSlot.Provider value={slot}>
            <Safe place={`sidebar:${id}`}>
              <View />
            </Safe>
          </SectionSlot.Provider>
        </div>
      )}
    </section>
  );
}

/** While filtering, a collapsed section shows the number of matches and does not open by itself. */
function Matches({
  useMatches,
  note: Note,
}: {
  useMatches: (query: string) => number;
  note: SidebarView['note'];
}) {
  const query = useSidebarQuery((state) => state.query);
  const count = useMatches(query);
  if (query) return count > 0 && <span className={styles.count}>{count}</span>;
  return Note && <Note />;
}
