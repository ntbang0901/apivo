import type { DynamicVariable, VisibleVariable } from '@/engine/api';
import { originOf } from '@/state/variables';
import { endOfPlace, shownValue, typingName } from './template';

/** Một dòng trong danh sách gợi ý, và chỗ nó sẽ thay vào. */
export interface Suggestion {
  label: string;
  detail?: string;
  /** Nơi giữ biến, hiện ở cuối dòng. */
  origin?: string;
  from: number;
  to: number;
  text: string;
}

interface Sources {
  variables: VisibleVariable[];
  dynamic: DynamicVariable[];
  suggestions?: readonly string[] | undefined;
}

const MOST = 60;

export function suggestionsAt(value: string, caret: number, sources: Sources): Suggestion[] {
  const typing = typingName(value, caret);
  if (typing) return variablesFor(typing, endOfPlace(value, caret), sources);
  const wanted = value.trim().toLowerCase();
  if (!sources.suggestions || !wanted || caret !== value.length) return [];
  return sources.suggestions
    .filter((text) => text.toLowerCase().includes(wanted) && text.toLowerCase() !== wanted)
    .toSorted((a, b) => rank(a, wanted) - rank(b, wanted))
    .slice(0, MOST)
    .map((text) => ({ label: text, from: 0, to: value.length, text }));
}

function variablesFor(
  { from, name }: { from: number; name: string },
  to: number,
  { variables, dynamic }: Sources,
): Suggestion[] {
  const wanted = name.trim().toLowerCase();
  const known = variables
    .filter(({ shadowed }) => !shadowed)
    .map((variable) => ({
      label: variable.name,
      detail: shownValue(variable),
      origin: originOf(variable),
    }));
  const built = dynamic.map(({ name, about }) => ({ label: name, detail: about }));
  return [...known, ...built]
    .filter(({ label }) => label.toLowerCase().includes(wanted))
    .toSorted((a, b) => rank(a.label, wanted) - rank(b.label, wanted))
    .slice(0, MOST)
    .map((option) => ({ ...option, from, to, text: `{{${option.label}}}` }));
}

/** Tên bắt đầu bằng chữ đang gõ đứng trước; còn lại giữ thứ tự cũ. */
const rank = (label: string, wanted: string) => (label.toLowerCase().startsWith(wanted) ? 0 : 1);
