import clsx from 'clsx';
import type { KeyboardEvent } from 'react';
import type { TokenView } from '@/engine/api';
import { t } from '@/i18n';
import { Life } from '../Life';
import { sourceOf, titleOf } from '../words';
import { useChosenToken } from './open';
import { removeTokens } from './state';
import styles from './TokensTab.module.css';

const idOf = (id: string) => `token-${id}`;

export function TokenList({ tokens, current }: { tokens: TokenView[]; current: string }) {
  const at = tokens.findIndex(({ id }) => id === current);
  const choose = (token: TokenView | undefined) => {
    if (!token) return;
    useChosenToken.setState({ id: token.id });
    document.getElementById(idOf(token.id))?.scrollIntoView({ block: 'nearest' });
  };
  const press = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    const token = tokens[at];
    const mod = event.metaKey || event.ctrlKey;
    const remove = () => token && void removeTokens([token]);
    const keys: Record<string, () => unknown> = {
      ArrowDown: () => choose(tokens[at + 1]),
      ArrowUp: () => choose(tokens[at - 1]),
      Home: () => choose(tokens[0]),
      End: () => choose(tokens.at(-1)),
      Delete: remove,
      ...(mod ? { Backspace: remove } : {}),
    };
    const action = keys[event.key];
    if (!action) return;
    event.preventDefault();
    event.stopPropagation();
    action();
  };
  return (
    <div
      role="listbox"
      tabIndex={0}
      aria-label={t('Token')}
      aria-activedescendant={idOf(current)}
      className={styles.list}
      onKeyDown={press}
      onClick={(event) => {
        const row = (event.target as Element).closest<HTMLElement>('[data-token]');
        choose(tokens.find(({ id }) => id === row?.dataset.token));
      }}
    >
      {tokens.map((token) => (
        // biome-ignore lint/a11y/useFocusableInteractive: the list holds focus and reports the current row with aria-activedescendant
        <div
          key={token.id}
          id={idOf(token.id)}
          role="option"
          data-token={token.id}
          aria-selected={token.id === current}
          className={clsx(styles.token, token.id === current && styles.current)}
        >
          <span className={styles.name} title={titleOf(token)}>
            {titleOf(token)}
          </span>
          <Life expiresAt={token.expiresAt} />
          <span className={styles.source} title={sourceOf(token)}>
            {sourceOf(token)}
          </span>
          {token.active && <span className={styles.used}>{t('In use')}</span>}
        </div>
      ))}
    </div>
  );
}
