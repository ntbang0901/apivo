import { t } from '@/i18n';
import type { DocValue } from './comment';
import type { Documented } from './functions';
import styles from './jsdoc.module.css';

/** Built only with `textContent`, because script text can come from someone else's file. */
function element(tag: string, text = '', className = ''): HTMLElement {
  const made = document.createElement(tag);
  made.textContent = text;
  if (className) made.className = className;
  return made;
}

function row({ type, about }: DocValue, name: string): HTMLElement[] {
  const term = element('dt', name);
  if (type) term.append(element('span', type, styles.type));
  return [term, element('dd', about)];
}

function signature({ name, params }: Documented, current: number | null): HTMLElement {
  const line = element('div', `${name}(`, styles.signature);
  params.forEach((param, index) => {
    if (index) line.append(', ');
    line.append(element(index === current ? 'strong' : 'span', param));
  });
  line.append(')');
  return line;
}

/** The parameter name as written in `@param`: without `...` and default value. */
const bare = (param: string) =>
  param
    .replace(/^\.\.\./, '')
    .split('=')[0]
    ?.trim() ?? '';

/** `index` is the parameter being typed. Missing means tell everything about the function. */
export function describeFunction(found: Documented, index?: number): HTMLElement {
  const { doc, params, from } = found;
  const rest = params.at(-1)?.startsWith('...') ? params.length - 1 : null;
  const current = index === undefined ? null : rest !== null && index > rest ? rest : index;
  const box = element('div', '', styles.doc);
  box.append(signature(found, current));
  if (doc && doc.deprecated !== null) {
    const why = `${t('Deprecated')}. ${doc.deprecated}`.trim();
    box.append(element('p', why, styles.deprecated));
  }
  if (doc?.about) box.append(element('p', doc.about, styles.about));
  // A parameter written `{ a, b }` has no name, so it is matched with `@param` by order.
  const typed = current === null ? undefined : bare(params[current] ?? '');
  const shown =
    current === null
      ? (doc?.params ?? [])
      : (doc?.params ?? []).filter(
          (one, at) => one.name === typed || (/^[{[]/.test(typed ?? '') && at === current),
        );
  if (shown.length) {
    const list = element('dl');
    for (const one of shown) list.append(...row(one, one.name));
    box.append(list);
  }
  if (index === undefined && doc?.returns) {
    const list = element('dl');
    list.append(...row(doc.returns, t('Returns')));
    box.append(list);
  }
  for (const example of doc?.examples ?? []) box.append(element('pre', example));
  if (index === undefined && from)
    box.append(element('small', t('Declared in {name}', { name: from })));
  return box;
}
