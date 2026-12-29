import { ensureSyntaxTree, syntaxTree } from '@codemirror/language';
import { type Diagnostic, linter } from '@codemirror/lint';
import type { EditorState } from '@codemirror/state';
import type { SyntaxNode } from '@lezer/common';
import type { GrpcShape } from '@/engine/api';
import { t } from '@/i18n';
import { integerFlaw, isByte, keyFlaw } from './range';
import {
  enumNamed,
  type Form,
  fieldNamed,
  fieldSlot,
  formOf,
  messageNamed,
  rootSlot,
  type Slot,
} from './shape';
import { nameOfProperty, textOf, unquote } from './tree';

const MOST_CHARS = 500_000;
const MOST_MARKS = 100;

const isValue = (node: SyntaxNode) =>
  ['Object', 'Array', 'String', 'Number', 'True', 'False', 'Null'].includes(node.name);

const childrenOf = (node: SyntaxNode): SyntaxNode[] => {
  const found: SyntaxNode[] = [];
  for (let child = node.firstChild; child; child = child.nextSibling) {
    if (isValue(child)) found.push(child);
  }
  return found;
};

/**
 * Where the message does not fit the method's input type. Places with `{{variables}}` cannot be known yet.
 */
export function protoFlaws(state: EditorState, shape: GrpcShape): Diagnostic[] {
  const found: Diagnostic[] = [];
  const mark = (node: SyntaxNode, message: string) => {
    if (found.length < MOST_MARKS) {
      found.push({ from: node.from, to: node.to, severity: 'warning', message });
    }
  };
  const check = (node: SyntaxNode, slot: Slot): void => {
    if (node.name === 'Null' || textOf(state, node).startsWith('{{')) return;
    if (slot.list) {
      if (node.name !== 'Array') mark(node, t('This field is a list, it needs [ ]'));
      else for (const child of childrenOf(node)) checkItem(child, { ...slot, list: false });
      return;
    }
    if (slot.map) {
      if (node.name !== 'Object') mark(node, t('This field is a map, it needs { }'));
      for (const property of node.getChildren('Property')) {
        checkKey(property, slot.field?.mapKey ?? 'string');
        const value = childrenOf(property)[0];
        if (value) checkItem(value, { ...slot, map: false });
      }
      return;
    }
    const form = formOf(slot.value);
    if (form === 'object') checkMessage(node, slot.value.type);
    else if (form === 'enum') checkEnum(node, slot.value.type);
    else checkScalar(node, form, slot.value.type);
  };
  /** A bare `null` means "leave the default", while in lists and maps it cannot be read. */
  const checkItem = (node: SyntaxNode, slot: Slot): void => {
    const takesNull =
      slot.value.type === 'google.protobuf.Value' ||
      slot.value.type === 'google.protobuf.NullValue';
    if (node.name === 'Null' && !takesNull) {
      mark(node, t("null can't be used inside a list or map"));
    } else check(node, slot);
  };
  const checkKey = (property: SyntaxNode, type: string): void => {
    const label = property.getChild('PropertyName');
    const key = nameOfProperty(state, property);
    const flaw = label && !key.includes('{{') ? keyFlaw(key, type) : null;
    if (label && flaw) mark(label, flaw);
  };
  const checkScalar = (node: SyntaxNode, form: Form, type: string) => {
    const raw = textOf(state, node);
    if (raw.includes('{{')) return;
    const text = node.name === 'String' ? unquote(raw) : raw;
    if (!fits(node, form, text)) return mark(node, expected(form, type));
    const flaw = form === 'number' ? integerFlaw(text, type) : null;
    if (flaw) mark(node, flaw);
    if (form !== 'bytes' || node.name !== 'Array') return;
    for (const one of childrenOf(node)) {
      const byte = textOf(state, one);
      const isNumber = one.name === 'Number' && isByte(byte);
      if (!isNumber && !byte.includes('{{')) mark(one, t('Each byte is a number from 0 to 255'));
    }
  };
  const checkEnum = (node: SyntaxNode, name: string): void => {
    if (node.name === 'Number') return;
    const raw = textOf(state, node);
    if (raw.includes('{{')) return;
    const values = enumNamed(shape, name)?.values ?? [];
    const value = unquote(raw);
    if (node.name !== 'String' || !values.some((one) => one.name === value)) {
      mark(
        node,
        t('{name} has no such value. Values: {values}', {
          name,
          values: values
            .slice(0, 8)
            .map((one) => one.name)
            .join(', '),
        }),
      );
    }
  };
  const checkMessage = (node: SyntaxNode, name: string): void => {
    if (node.name !== 'Object') mark(node, expected('object', name));
    const message = messageNamed(shape, name);
    if (!message) return;
    const taken = new Map<string, string>();
    for (const property of node.getChildren('Property')) {
      const key = nameOfProperty(state, property);
      const label = property.getChild('PropertyName');
      if (!label || key.includes('{{')) continue;
      const field = fieldNamed(message, key);
      if (!field) {
        mark(label, t('{name} has no field “{field}”', { name, field: key }));
        continue;
      }
      const value = childrenOf(property)[0];
      if (!value) continue;
      if (field.oneof && value.name !== 'Null') {
        const other = taken.get(field.oneof);
        if (other) {
          const { oneof } = field;
          mark(
            label,
            t('“{field}” and “{other}” both belong to {oneof}, only one can be set', {
              field: key,
              other,
              oneof,
            }),
          );
        }
        taken.set(field.oneof, key);
      }
      check(value, fieldSlot(field));
    }
  };
  // The editor only parses around what is visible. Without asking for the whole end, errors further down are
  // not underlined and the linter does not rerun when the user scrolls there.
  const tree = ensureSyntaxTree(state, state.doc.length, 500) ?? syntaxTree(state);
  const root = childrenOf(tree.topNode)[0];
  if (root) check(root, rootSlot(shape));
  return found;
}

function fits(node: SyntaxNode, form: Form, text: string): boolean {
  switch (form) {
    case 'string':
      return node.name === 'String';
    case 'bytes':
      return node.name === 'String' || node.name === 'Array';
    case 'bool':
      return node.name === 'True' || node.name === 'False';
    case 'number':
      return (
        node.name === 'Number' ||
        (node.name === 'String' && text.trim() !== '' && !Number.isNaN(Number(text))) ||
        (node.name === 'String' && ['NaN', 'Infinity', '-Infinity'].includes(text))
      );
    case 'array':
      return node.name === 'Array';
    default:
      return true;
  }
}

function expected(form: Form, type: string): string {
  const words: Partial<Record<Form, string>> = {
    string: t('Expected a string ({type})', { type }),
    bytes: t('Expected a base64 string ({type})', { type }),
    bool: t('Expected true or false ({type})', { type }),
    number: t('Expected a number ({type})', { type }),
    array: t('Expected an array ({type})', { type }),
  };
  return words[form] ?? t('Expected an object ({type})', { type });
}

export interface Mismatch {
  count: number;
  line: number;
  at: number;
  message: string;
}

/** Underlines errors and reports the first one outward to show as a sentence under the editor. */
export const protoLint = (shape: GrpcShape, report: (found: Mismatch | null) => void) =>
  linter(
    (view) => {
      const { state } = view;
      const flaws = state.doc.length > MOST_CHARS ? [] : protoFlaws(state, shape);
      const [first] = flaws;
      report(
        first
          ? {
              count: flaws.length,
              line: state.doc.lineAt(first.from).number,
              at: first.from,
              message: first.message,
            }
          : null,
      );
      return flaws;
    },
    { delay: 400 },
  );
