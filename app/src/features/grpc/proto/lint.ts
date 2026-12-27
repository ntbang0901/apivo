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

/** Những chỗ message không hợp với kiểu nhận của method. Chỗ có `{{biến}}` thì chưa biết được. */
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
      if (node.name !== 'Array') mark(node, t('Trường này là danh sách, cần [ ]'));
      else for (const child of childrenOf(node)) checkItem(child, { ...slot, list: false });
      return;
    }
    if (slot.map) {
      if (node.name !== 'Object') mark(node, t('Trường này là map, cần { }'));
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
  /** `null` đứng một mình là "để mặc định", còn trong danh sách và map thì không đọc được. */
  const checkItem = (node: SyntaxNode, slot: Slot): void => {
    const takesNull =
      slot.value.type === 'google.protobuf.Value' ||
      slot.value.type === 'google.protobuf.NullValue';
    if (node.name === 'Null' && !takesNull) {
      mark(node, t('Trong danh sách và map không để null được'));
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
      if (!isNumber && !byte.includes('{{')) mark(one, t('Mỗi byte là một số từ 0 tới 255'));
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
        t('{name} không có giá trị này. Có: {values}', {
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
        mark(label, t('{name} không có trường “{field}”', { name, field: key }));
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
            t('“{field}” và “{other}” cùng thuộc {oneof}, chỉ được đặt một', {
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
  // Trình soạn chỉ phân tích sẵn quanh phần đang xem. Không đòi tới cuối thì chỗ sai ở phần sau
  // không được gạch, và linter cũng không chạy lại khi người dùng cuộn tới.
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
    string: t('Cần một chuỗi ({type})', { type }),
    bytes: t('Cần chuỗi base64 ({type})', { type }),
    bool: t('Cần true hoặc false ({type})', { type }),
    number: t('Cần một số ({type})', { type }),
    array: t('Cần một mảng ({type})', { type }),
  };
  return words[form] ?? t('Cần một object ({type})', { type });
}

export interface Mismatch {
  count: number;
  line: number;
  at: number;
  message: string;
}

/** Gạch chân chỗ sai, và báo chỗ đầu tiên ra ngoài để hiện thành câu dưới ô soạn. */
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
