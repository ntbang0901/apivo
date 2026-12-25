import type { EditorSettings } from '@/engine/api';

/** Phần thụt vào của mỗi cấp, theo cài đặt của khung soạn. */
export const indentOf = ({
  useTabs,
  indent,
}: Pick<EditorSettings, 'useTabs' | 'indent'>): string => (useTabs ? '\t' : ' '.repeat(indent));
