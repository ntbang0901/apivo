import { syntaxTree } from '@codemirror/language';
import type { EditorState } from '@codemirror/state';
import { hoverTooltip } from '@codemirror/view';
import type { SyntaxNode } from '@lezer/common';
import type { GrpcShape } from '@/engine/api';
import { t } from '@/i18n';
import { enumNamed, fieldSlot, type Slot, slotAt, typeText } from './shape';
import { nameOfProperty, pathTo } from './tree';

const MOST_VALUES = 12;

/** Scalar values; hovering an object's or array's braces shows nothing, to avoid covering text. */
const LEAVES = ['String', 'Number', 'True', 'False', 'Null'];

/** The field holding the hovered place, with the hovered stretch. `slot` is the field's declared type. */
export function hovered(shape: GrpcShape, state: EditorState, pos: number, side: -1 | 1) {
  let node: SyntaxNode | null = syntaxTree(state).resolveInner(pos, side);
  while (node && node.name !== 'PropertyName' && !LEAVES.includes(node.name)) node = node.parent;
  if (!node?.parent) return null;
  const property = node.parent.name === 'Property' ? node.parent : null;
  const container = property ? property.parent : node.parent;
  if (!container) return null;
  const path = pathTo(state, container);
  const around = slotAt(shape, path);
  // A map key is not a field name, so it belongs to the enclosing map field itself.
  const slot = around?.map
    ? around
    : slotAt(shape, [...path, property ? nameOfProperty(state, property) : null]);
  if (!slot?.field) return null;
  return { from: node.from, to: node.to, slot: fieldSlot(slot.field), name: slot.field.name };
}

/** Hovering a field name or value shows type, field number, comments and enum values. */
export const protoHover = (shape: GrpcShape, style: string) =>
  hoverTooltip((view, pos, side) => {
    const found = hovered(shape, view.state, pos, side);
    if (!found) return null;
    return {
      pos: found.from,
      end: found.to,
      above: true,
      create: () => ({ dom: card(shape, found.slot, style) }),
    };
  });

function card(shape: GrpcShape, slot: Slot, style: string): HTMLElement {
  const box = document.createElement('div');
  box.className = style;
  const line = (tag: string, text: string) => {
    const element = document.createElement(tag);
    element.textContent = text;
    box.append(element);
  };
  const field = slot.field;
  if (!field) return box;
  line('code', `${typeText(slot)} ${field.name} = ${field.number};`);
  if (field.oneof) line('p', t('Only one field of oneof {name} is sent', { name: field.oneof }));
  if (field.deprecated) line('p', t('Deprecated'));
  if (field.comment) line('p', field.comment);
  if (slot.value.kind === 'enum') {
    const values = enumNamed(shape, slot.value.type)?.values ?? [];
    const shown = values.slice(0, MOST_VALUES).map((one) => `${one.name} = ${one.number}`);
    if (values.length > MOST_VALUES) shown.push('…');
    line('pre', shown.join('\n'));
  }
  return box;
}
