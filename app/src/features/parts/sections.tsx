import type { ReactNode } from 'react';
import type { EditorSection } from '@/shell/registry';
import { type SectionRow, useSectionJump } from '@/state/sectionJump';
import { useSection } from '@/state/sections';
import { SectionTabs } from '@/ui/SectionTabs';

/**
 * The open section in an item's pane. `group` is the shared name so a new tab opens the section just used.
 * Each section calls its own hook, so `sections` must not change while the calling component is alive.
 */
export function useOpenSection(group: string, id: string, sections: EditorSection[]) {
  const shown = sections.filter(({ useShown }) => useShown?.(id) ?? true);
  const [wanted, choose] = useSection(group, id, '');
  const current =
    shown.find((section) => section.id === wanted) ??
    shown.find((section) => section.first) ??
    shown[0];
  return { current, choose };
}

interface Props {
  id: string;
  label: string;
  sections: EditorSection[];
  current: string;
  onChange: (section: string) => void;
  trailing?: ReactNode;
  /** Each section can be opened by number key while this item is in use. */
  row?: SectionRow;
}

/** Each section's count beside its name and whether it shows, read again when the response changes. */
export function useSectionStates(id: string, sections: EditorSection[]) {
  return sections.map(({ useMark, useShown, useFailing }) => ({
    mark: useMark?.(id),
    isShown: useShown?.(id) ?? true,
    isFailing: useFailing?.(id) ?? false,
  }));
}

/** The row of section names. It stands alone so counts change with typing without redrawing the content. */
export function SectionBar({ id, sections, current, row, ...rest }: Props) {
  const states = useSectionStates(id, sections);
  const reachable = sections.filter((_, index) => states[index]?.isShown).map((one) => one.id);
  useSectionJump(row, id, reachable, rest.onChange);
  return (
    <SectionTabs
      {...rest}
      value={current}
      sections={sections.flatMap((section, index) => {
        const { mark, isShown } = states[index] ?? {};
        if (!isShown) return [];
        return {
          id: section.id,
          label: section.title(),
          count: typeof mark === 'boolean' ? undefined : mark,
          marked: mark === true,
          icon: section.icon,
        };
      })}
    />
  );
}
