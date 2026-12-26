import { syntaxTree } from '@codemirror/language';
import { hoverTooltip } from '@codemirror/view';
import type { SyntaxNode } from '@lezer/common';
import type { GrpcShape } from '@/engine/api';
import { t } from '@/i18n';
import { enumNamed, type Slot, slotAt, typeText } from './shape';
import { nameOfProperty, pathTo } from './tree';

const MOST_VALUES = 12;

/** Rê chuột lên tên trường thì thấy kiểu, số thứ tự, ghi chú và các giá trị enum. */
export const protoHover = (shape: GrpcShape, style: string) =>
  hoverTooltip((view, pos, side) => {
    let node: SyntaxNode | null = syntaxTree(view.state).resolveInner(pos, side);
    while (node && node.name !== 'PropertyName') node = node.parent;
    const property = node?.parent;
    const container = property?.parent;
    if (!node || !property || !container) return null;
    const key = nameOfProperty(view.state, property);
    const slot = slotAt(shape, [...pathTo(view.state, container), key]);
    if (!slot?.field) return null;
    return {
      pos: node.from,
      end: node.to,
      above: true,
      create: () => ({ dom: card(shape, slot, style) }),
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
  if (field.oneof)
    line('p', t('Chỉ gửi một trong các trường của oneof {name}', { name: field.oneof }));
  if (field.deprecated) line('p', t('Đã bỏ (deprecated)'));
  if (field.comment) line('p', field.comment);
  if (slot.value.kind === 'enum') {
    const values = enumNamed(shape, slot.value.type)?.values ?? [];
    const shown = values.slice(0, MOST_VALUES).map((one) => `${one.name} = ${one.number}`);
    if (values.length > MOST_VALUES) shown.push('…');
    line('pre', shown.join('\n'));
  }
  return box;
}
