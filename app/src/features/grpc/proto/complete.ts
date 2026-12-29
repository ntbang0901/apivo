import type { Completion, CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { EditorView } from '@codemirror/view';
import type { GrpcShape } from '@/engine/api';
import { enumNamed, formOf, messageNamed, type Slot, slotAt, typeText } from './shape';
import { containerAt, nameOfProperty, pathTo } from './tree';

/** Suggests missing field names, enum values and true/false from the type at the cursor. */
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
    const path = pathTo(state, container);
    if (container.name === 'Object' && (last === '{' || last === ',')) {
      const used = container.getChildren('Property').map((one) => nameOfProperty(state, one));
      const options = keys(shape, slotAt(shape, path), used);
      return options.length ? { from, options } : null;
    }
    let slot: Slot | null = null;
    if (last === ':') {
      const key = /"((?:[^"\\]|\\.)*)"\s*:\s*$/.exec(before)?.[1];
      if (key !== undefined) slot = slotAt(shape, [...path, key]);
      if (slot?.list) return single(from, '[]');
    } else if (container.name === 'Array' && (last === '[' || last === ',')) {
      slot = slotAt(shape, [...path, null]);
    }
    if (!slot) return null;
    const options = values(shape, slot);
    return options.length ? { from, options } : null;
  };
}

const single = (from: number, label: string): CompletionResult => ({
  from,
  options: [{ label, apply: insert(label, 1) }],
});

/** Inserts text, then places the cursor `caret` characters from the start of the inserted part. */
function insert(text: string, caret = text.length) {
  return (view: EditorView, _: Completion, from: number, to: number) => {
    const at = (position: number) => view.state.sliceDoc(position, position + 1);
    // Typing inside freshly auto-closed quotes also replaces the closing quote. It is not put in the result's
    // range, because CodeMirror filters suggestions by that range.
    const closing = to > from && at(from) === '"' && at(to) === '"' ? 1 : 0;
    view.dispatch({
      changes: { from, to: to + closing, insert: text },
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
      // Keeps the declaration order of the .proto.
      return { ...completion, boost: -index / 1000, info: field.comment || undefined };
    });
}

/** An empty value fitting the type, and where the cursor should sit inside it. */
function skeleton(slot: Slot): [string, number] {
  if (slot.list) return ['[]', 1];
  if (slot.map) return ['{}', 1];
  const form = formOf(slot.value);
  if (form === 'string' || form === 'bytes' || form === 'enum') return ['""', 1];
  if (form === 'object' || form === 'any') return ['{}', 1];
  if (form === 'array') return ['[]', 1];
  return ['', 0];
}

/**
 * The label is quoted so it matches even when the opening quote was typed, while the suggestion row shows the
 * bare name.
 */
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
    // The label is quoted so it matches even when the opening quote was typed.
    label: JSON.stringify(name),
    detail: String(number),
    info: comment || undefined,
    boost: -index / 1000,
    apply: insert(JSON.stringify(name)),
  }));
}
