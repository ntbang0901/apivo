import type { ReactNode } from 'react';
import type { EditorSection } from '@/shell/registry';
import { type SectionRow, useSectionJump } from '@/state/sectionJump';
import { useSection } from '@/state/sections';
import { SectionTabs } from '@/ui/SectionTabs';

/**
 * Mục đang mở trong khung của một phần tử. `group` là tên chung để tab mới mở đúng mục vừa dùng.
 * Mỗi mục gọi hook riêng, nên `sections` không được đổi khi thành phần gọi hàm này còn sống.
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
  /** Mở được từng mục bằng phím số khi phần tử này đang được dùng. */
  row?: SectionRow;
}

/** Số cạnh tên và việc có hiện hay không của từng mục, đọc lại mỗi khi response đổi. */
export function useSectionStates(id: string, sections: EditorSection[]) {
  return sections.map(({ useMark, useShown, useFailing }) => ({
    mark: useMark?.(id),
    isShown: useShown?.(id) ?? true,
    isFailing: useFailing?.(id) ?? false,
  }));
}

/** Hàng tên các mục. Đứng riêng để số đếm đổi theo từng chữ gõ mà không vẽ lại nội dung mục. */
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
