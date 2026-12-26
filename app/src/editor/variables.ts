import type { CompletionContext, CompletionResult } from '@codemirror/autocomplete';
import type { Extension } from '@codemirror/state';
import {
  Decoration,
  type DecorationSet,
  type EditorView,
  hoverTooltip,
  MatchDecorator,
  ViewPlugin,
  type ViewUpdate,
} from '@codemirror/view';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { findVariable, originOf } from '@/state/variables';
import { askForVaultItem, useVault, vaultItemOf, vaultTrouble } from '@/state/vault';
import { openVault } from '@/state/vaultPage';
import type { DynamicVariable } from './dynamic';
import { endOfPlace, shownValue, typingName, variableState } from './template';
import styles from './variables.module.css';

/** Tô màu và nói rõ giá trị của `{{biến}}` trong khung soạn nhiều dòng. */
export function variableMarks(variables: VisibleVariable[]): Extension {
  const matcher = new MatchDecorator({
    regexp: /\{\{([^{}\n]*)\}\}/g,
    decoration: ([, name = '']) =>
      Decoration.mark({ class: `${styles.variable} ${styles[variableState(name, variables)]}` }),
  });
  const marks = ViewPlugin.fromClass(
    class {
      list: DecorationSet;
      constructor(view: EditorView) {
        this.list = matcher.createDeco(view);
      }
      update(update: ViewUpdate) {
        this.list = matcher.updateDeco(update, this.list);
      }
    },
    { decorations: (plugin) => plugin.list },
  );
  return [marks, hover(variables)];
}

function hover(variables: VisibleVariable[]): Extension {
  return hoverTooltip((view, at) => {
    const line = view.state.doc.lineAt(at);
    for (const match of line.text.matchAll(/\{\{([^{}]*)\}\}/g)) {
      const pos = line.from + match.index;
      const end = pos + match[0].length;
      if (at < pos || at > end) continue;
      return { pos, end, above: true, create: () => ({ dom: card(match[1] ?? '', variables) }) };
    }
    return null;
  });
}

function card(name: string, variables: VisibleVariable[]): HTMLElement {
  const dom = document.createElement('div');
  dom.className = styles.card ?? '';
  const variable = findVariable(variables, name);
  const title = dom.appendChild(document.createElement('strong'));
  title.textContent = name;
  const detail = dom.appendChild(document.createElement('div'));
  const inVault = vaultItemOf(name);
  const trouble = inVault === null ? null : vaultTrouble(inVault, useVault.getState().items ?? []);
  if (inVault !== null && trouble) {
    detail.textContent = trouble;
    dom.append(fixButton(inVault));
  } else if (variable) detail.textContent = `${shownValue(variable)} · ${originOf(variable)}`;
  else if (name.startsWith('$')) detail.textContent = t('Giá trị mới ở mỗi lần gửi');
  else detail.textContent = t('Chưa có biến này');
  return dom;
}

/** Thêm mục còn thiếu, hoặc tới chỗ sửa mục chưa dùng được. */
function fixButton(name: string): HTMLButtonElement {
  const button = document.createElement('button');
  button.type = 'button';
  button.className = styles.fix ?? '';
  const isMissing = !useVault.getState().items?.some((item) => item.name === name);
  button.textContent = isMissing ? t('Thêm vào két') : t('Mở trong két');
  button.onclick = () => {
    if (isMissing) void askForVaultItem({ name });
    else openVault(name);
  };
  return button;
}

/** Gợi ý tên biến sau khi gõ `{{`. */
export function variableCompletion(variables: VisibleVariable[], dynamic: DynamicVariable[]) {
  return ({ state, pos }: CompletionContext): CompletionResult | null => {
    const line = state.doc.lineAt(pos);
    const typing = typingName(line.text, pos - line.from);
    if (!typing) return null;
    const to = line.from + endOfPlace(line.text, pos - line.from);
    const wanted = typing.name.toLowerCase();
    const matches = ({ name }: { name: string }) => name.toLowerCase().includes(wanted);
    const known = variables
      .filter((variable) => !variable.shadowed && matches(variable))
      .map((variable) => ({
        label: variable.name,
        detail: shownValue(variable).slice(0, 40),
        info: originOf(variable),
        apply: `{{${variable.name}}}`,
        boost: 1,
      }));
    const built = dynamic.filter(matches).map(({ name, about }) => ({
      label: name,
      detail: about,
      apply: `{{${name}}}`,
    }));
    // Chữ đang gõ gồm cả `{{` còn nhãn thì không, nên phải tự lọc.
    return { from: line.from + typing.from, to, options: [...known, ...built], filter: false };
  };
}
