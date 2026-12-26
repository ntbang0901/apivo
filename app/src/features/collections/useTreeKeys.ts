import type { KeyboardEvent } from 'react';
import { removeItems } from '@/features/parts/items';
import { undoLast } from '@/features/parts/undo';
import { duplicate, move } from './actions';
import type { Chosen } from './chosen';
import { copyItems, paste } from './clipboard';
import { duplicateDrafts, removeDrafts } from './drafts';
import { duplicateExamples, moveExamples, removeExamples } from './examples';
import { type Nodes, type RootOrder, type Row, shiftSpot } from './rows';
import { select, setOpen, useTreeView } from './view';

const PAGE = 12;

interface Options {
  rows: Row[];
  /** Vị trí của dòng hiện tại, -1 khi chưa có. */
  at: number;
  choose: (row: Row) => Chosen;
  activate: (row: Row, preview: boolean) => void;
  isFiltering: boolean;
  nodes: Nodes;
  order: RootOrder;
}

/** Xóa những dòng đang chọn, rồi đứng ở dòng kế tiếp để bấm phím tiếp được. */
export async function removeChosen({ type, ids, row }: Chosen, rows: Row[] = []): Promise<void> {
  const keys = new Set(useTreeView.getState().selected.concat(row.key));
  const last = rows.findLastIndex(({ key }) => keys.has(key));
  const isGone = (one: Row) => keys.has(one.key) || one.depth > (rows[last]?.depth ?? 0);
  const next =
    rows.slice(last + 1).find((one) => !isGone(one)) ??
    rows.slice(0, last).findLast(({ key }) => !keys.has(key));
  if (type === 'item' && !(await removeItems(ids))) return;
  if (type === 'draft') removeDrafts(ids);
  if (type === 'example') await removeExamples(row.node.id, ids);
  if (next && (type === 'item' || type === 'draft' || type === 'example')) select([next.key]);
}

function duplicateChosen({ type, ids, row }: Chosen): unknown {
  if (type === 'item') return duplicate(ids);
  if (type === 'draft') return duplicateDrafts(ids);
  if (type === 'example') return duplicateExamples(row.node.id, ids);
}

/** Mọi việc làm được bằng phím khi cây đang giữ focus. */
export function useTreeKeys({ rows, at, choose, activate, isFiltering, nodes, order }: Options) {
  const row = rows[at];
  const near = (by: number) => rows[Math.max(0, Math.min(rows.length - 1, at + by))];
  const go = (by: number) => {
    const next = near(by);
    if (next) select([next.key]);
  };
  const stretch = (by: number) => {
    const next = near(by);
    if (!next) return;
    const { anchor } = useTreeView.getState();
    const from = Math.max(
      0,
      rows.findIndex(({ key }) => key === anchor),
    );
    const to = rows.indexOf(next);
    const range = rows.slice(Math.min(from, to), Math.max(from, to) + 1);
    useTreeView.setState({ selected: range.map(({ key }) => key), cursor: next.key });
  };
  const shift = (step: 1 | -1) => {
    if (!row) return;
    const { type, ids } = choose(row);
    if (type === 'item') {
      const spot = shiftSpot(rows, ids, step, nodes, order);
      return spot && move(ids, spot);
    }
    if (type !== 'example') return;
    const all = row.node.examples.map(({ id }) => id);
    const edge = all.indexOf((step < 0 ? ids[0] : ids.at(-1)) ?? '');
    if (all[edge + step]) return moveExamples(row.node.id, ids, step < 0 ? edge - 1 : edge + 2);
  };
  const leave = () => {
    if (row?.open && !isFiltering) return setOpen([row.node.id], false);
    const parent = rows
      .slice(0, Math.max(0, at))
      .findLast(({ depth }) => depth < (row?.depth ?? 0));
    if (parent) select([parent.key]);
  };
  /** Mở menu của dòng hiện tại như khi bấm chuột phải vào nó. */
  const openMenu = () => {
    const line = document.getElementById(`tree-${row?.key}`);
    if (!line) return;
    const { left, bottom } = line.getBoundingClientRect();
    const init = { bubbles: true, cancelable: true, clientX: left + 40, clientY: bottom };
    line.dispatchEvent(new MouseEvent('contextmenu', init));
  };
  const items = () => (row?.type === 'item' ? choose(row).ids : []);
  const canRename = row?.type === 'item' || row?.type === 'draft' || row?.type === 'example';

  const withMod: Record<string, () => unknown> = {
    a: () => useTreeView.setState({ selected: rows.map(({ key }) => key) }),
    c: () => copyItems(items()),
    x: () => copyItems(items(), true),
    v: () => row?.type === 'item' && paste(row.node.id),
    d: () => row && duplicateChosen(choose(row)),
    z: () => undoLast(),
    Backspace: () => row && removeChosen(choose(row), rows),
  };
  const withShift: Record<string, () => unknown> = {
    ArrowDown: () => stretch(1),
    ArrowUp: () => stretch(-1),
    Home: () => stretch(-rows.length),
    End: () => stretch(rows.length),
    F10: openMenu,
  };
  const withAlt: Record<string, () => unknown> = {
    ArrowDown: () => shift(1),
    ArrowUp: () => shift(-1),
  };
  const plain: Record<string, () => unknown> = {
    ArrowDown: () => go(1),
    ArrowUp: () => go(-1),
    Home: () => go(-rows.length),
    End: () => go(rows.length),
    PageDown: () => go(PAGE),
    PageUp: () => go(-PAGE),
    ArrowRight: () => (row?.open === false ? setOpen([row.node.id], true) : go(1)),
    ArrowLeft: leave,
    Enter: () => row && activate(row, false),
    ' ': () => row && activate(row, true),
    F2: () => canRename && useTreeView.setState({ renaming: row.key }),
    Delete: () => row && removeChosen(choose(row), rows),
    ContextMenu: openMenu,
  };

  return (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing || event.target !== event.currentTarget) return;
    const isMod = event.metaKey || event.ctrlKey;
    if (isMod && (event.altKey || event.shiftKey)) return;
    const keys = isMod ? withMod : event.altKey ? withAlt : event.shiftKey ? withShift : plain;
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    void action();
  };
}
