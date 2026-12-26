import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { EditorView } from '@codemirror/view';
import type { GrpcShape } from '@/engine/api';
import { enumNamed, formOf, messageNamed, type Slot, slotAt, typeText } from './shape';
import { containerAt, nameOfProperty, pathTo } from './tree';

/** Gợi ý tên trường còn thiếu, giá trị enum và true/false theo kiểu của chỗ đang gõ. */
export function protoCompletion(shape: GrpcShape) {
  return (context: CompletionContext): CompletionResult | null => {
    const { state, pos } = context;
    const word = context.matchBefore(/"?[\w.@/-]*/);
    const from = word?.from ?? pos;
    const before = state.sliceDoc(Math.max(0, from - 400), from);
    const last = before.trimEnd().at(-1);
    const typed = word ? word.to - word.from : 0;
    if (!context.explicit && !typed && last !== '"') return null;
    const container = containerAt(state, from);
    if (!container) return null;
    const end = closing(state.sliceDoc(pos, pos + 1), word?.text ?? '');
    const to = pos + end;
    const path = pathTo(state, container);
    if (container.name === 'Object' && (last === '{' || last === ',')) {
      const used = container.getChildren('Property').map((one) => nameOfProperty(state, one));
      const options = keys(shape, slotAt(shape, path), used);
      return options.length ? { from, to, options, filter: true } : null;
    }
    let slot: Slot | null = null;
    if (last === ':') {
      const key = /"((?:[^"\\]|\\.)*)"\s*:\s*$/.exec(before)?.[1];
      if (key !== undefined) slot = slotAt(shape, [...path, key]);
      if (slot?.list) return single(from, pos, '[]');
    } else if (container.name === 'Array' && (last === '[' || last === ',')) {
      slot = slotAt(shape, [...path, null]);
    }
    if (!slot) return null;
    const options = values(shape, slot);
    return options.length ? { from, to, options, filter: true } : null;
  };
}

/** Đang đứng trong cặp nháy vừa tự đóng thì dấu đóng cũng bị thay. */
const closing = (next: string, word: string): number =>
  word.startsWith('"') && next === '"' ? 1 : 0;

const single = (from: number, to: number, label: string): CompletionResult => ({
  from,
  to,
  options: [{ label, apply: insert(label, 1) }],
});

/** Chèn chữ rồi đặt con trỏ cách đầu đoạn vừa chèn `caret` ký tự. */
function insert(text: string, caret = text.length) {
  return (view: EditorView, _: Completion, from: number, to: number) => {
    view.dispatch({
      changes: { from, to, insert: text },
      selection: { anchor: from + caret },
      userEvent: 'input.complete',
    });
  };
}

function keys(shape: GrpcShape, slot: Slot | null, used: string[]): Completion[] {
  if (!slot || slot.list || slot.map || slot.value.kind !== 'message') return [];
  if (slot.value.type === 'google.protobuf.Any') {
    return used.includes('@type') ? [] : [key('@type', 'string', '"@type": ""', 10)];
  }
  if (formOf(slot.value) !== 'object') return [];
  const fields = messageNamed(shape, slot.value.type)?.fields ?? [];
  return fields
    .filter((field) => !used.includes(field.name) && !used.includes(field.jsonName))
    .map((field, index) => {
      const own = { value: field.value, list: field.repeated, map: field.mapKey !== null, field };
      const [value, inside] = skeleton(own);
      const text = `${JSON.stringify(field.name)}: ${value}`;
      const completion = key(field.name, typeText(own), text, text.length - value.length + inside);
      // Giữ thứ tự khai báo trong .proto.
      return { ...completion, boost: -index / 1000, info: field.comment || undefined };
    });
}

/** Giá trị trống hợp kiểu, và chỗ con trỏ nên đứng trong đó. */
function skeleton(slot: Slot): [string, number] {
  if (slot.list) return ['[]', 1];
  if (slot.map) return ['{}', 1];
  const form = formOf(slot.value);
  if (form === 'string' || form === 'bytes' || form === 'enum') return ['""', 1];
  if (form === 'object' || form === 'any') return ['{}', 1];
  if (form === 'array') return ['[]', 1];
  return ['', 0];
}

/** Nhãn có dấu nháy để khớp được cả khi người dùng đã gõ dấu mở, còn dòng gợi ý hiện tên trần. */
const key = (name: string, detail: string, text: string, caret: number): Completion => ({
  label: JSON.stringify(name),
  displayLabel: name,
  detail,
  apply: insert(text, caret),
});

function values(shape: GrpcShape, slot: Slot): Completion[] {
  if (slot.list || slot.map) return [];
  const form = formOf(slot.value);
  if (form === 'bool') {
    return ['true', 'false'].map((label) => ({ label, apply: insert(label) }));
  }
  if (form === 'object') return [{ label: '{}', apply: insert('{}', 1) }];
  if (form !== 'enum') return [];
  const found = enumNamed(shape, slot.value.type)?.values ?? [];
  return found.map(({ name, number, comment }, index) => ({
    // Nhãn có dấu nháy để khớp được cả khi người dùng đã gõ dấu mở.
    label: JSON.stringify(name),
    detail: String(number),
    info: comment || undefined,
    boost: -index / 1000,
    apply: insert(JSON.stringify(name)),
  }));
}
