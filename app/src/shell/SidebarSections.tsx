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

/** Đầu mục gập, cả nét kẻ của nó. */
const SHUT = 25;

/**
 * Những mục thật sự mở: đủ chỗ thì mọi mục người dùng mở, không thì gập bớt những mục lâu chưa đụng
 * tới. Chỉ là cách vẽ, cửa sổ cao lại thì chúng mở lại.
 */
export function fitting(open: string[], shown: string[], height: number): Set<string> {
  const mine = open.filter((id) => shown.includes(id));
  if (!height) return new Set(mine);
  let room = mine.length;
  while (room > 1 && height - (shown.length - room) * SHUT < room * LEAST_SECTION) room--;
  return new Set(mine.slice(mine.length - room));
}

/** Các mục gập của tab Mục. Mục mở chia nhau chỗ trống và cuộn riêng, mục gập chỉ còn đầu mục. */
export function SidebarSections({ views }: { views: SidebarView[] }) {
  const stack = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  const open = useOpenSections();
  const shown = fitting(
    open,
    views.map(({ id }) => id),
    height,
  );
  const sizes = useSectionSizes(views.filter(({ id }) => shown.has(id)).map(({ id }) => id));
  useLayoutEffect(() => {
    const element = stack.current;
    if (!element) return;
    const observer = new ResizeObserver(() => setHeight(element.clientHeight));
    observer.observe(element);
    return () => observer.disconnect();
  }, []);
  const first = views.find(({ id }) => shown.has(id))?.id;
  return (
    <div ref={stack} className={styles.stack}>
      {views.map((view) => {
        const isOpen = shown.has(view.id);
        return (
          <Fragment key={view.id}>
            {isOpen && view.id !== first && <SectionDivider id={view.id} stack={stack} />}
            <Section
              view={view}
              open={isOpen}
              size={sizes(view.id)}
              followsOpen={isOpen && view.id !== first}
            />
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
  followsOpen: boolean;
}

function Section({ view, open, size, followsOpen }: SectionProps) {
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
      {/* biome-ignore lint/a11y/noStaticElementInteractions: chỉ để mở mục khi kéo thứ gì ngang qua */}
      <header
        className={styles.header}
        data-after-open={followsOpen || undefined}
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
        // Làm việc trong mục nào thì mục đó là mục mới đụng tới: nó gập sau cùng khi chật.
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

/** Đang lọc thì mục gập ghi số dòng khớp, không tự mở ra. */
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
