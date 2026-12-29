import { KeyRound, Trash2 } from 'lucide-react';
import { useEffect } from 'react';
import { Waiting } from '@/features/parts/Waiting';
import { sentence, t } from '@/i18n';
import { Button } from '@/ui/Button';
import { EmptyState } from '@/ui/Notice';
import { useTokenVersion } from '../status';
import { useChosenToken } from './open';
import { isOver, readTokens, removeTokens, useTokens } from './state';
import { TokenList } from './TokenList';
import { TokenPane } from './TokenPane';
import styles from './TokensTab.module.css';

export function TokensLabel() {
  return (
    <>
      <KeyRound size={14} aria-hidden />
      <span>{t('Tokens')}</span>
    </>
  );
}

/** Every token in the workspace: the list on the left, the selected one on the right. */
export function TokensTab() {
  const { tokens, problem } = useTokens();
  const wanted = useChosenToken((state) => state.id);
  const version = useTokenVersion((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new `version` means read again
  useEffect(() => void readTokens(), [version]);
  if (!tokens) {
    if (!problem) return <Waiting />;
    return (
      <EmptyState
        title={t("Couldn't read the tokens")}
        actions={<Button onClick={() => void readTokens()}>{t('Try again')}</Button>}
      >
        <span className="selectable">{sentence(problem)}</span>
      </EmptyState>
    );
  }
  const current = tokens.find(({ id }) => id === wanted) ?? tokens[0];
  if (!current) {
    return (
      <EmptyState icon={KeyRound} title={t('No tokens yet')}>
        {t(
          "Tokens from OAuth 2.0, a login request or AWS SSO appear here. They're kept in this machine's encrypted store, never in workspace files.",
        )}
      </EmptyState>
    );
  }
  const over = tokens.filter(isOver);
  return (
    <div className={styles.halves}>
      <div className={styles.side}>
        <TokenList tokens={tokens} current={current.id} />
        {over.length > 0 && (
          <div className={styles.foot}>
            <Button size="sm" icon={Trash2} onClick={() => void removeTokens(over)}>
              {t('Delete {count} expired {count:token|tokens}', { count: over.length })}
            </Button>
          </div>
        )}
      </div>
      <TokenPane key={current.id} token={current} />
    </div>
  );
}
