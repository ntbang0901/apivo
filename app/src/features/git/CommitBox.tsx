import { GitCommitHorizontal } from 'lucide-react';
import { type KeyboardEvent, useId } from 'react';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { Button } from '@/ui/Button';
import { commit } from './actions';
import styles from './git.module.css';
import { isPicked, useGit } from './state';
import { suggestion } from './suggestion';

export const MESSAGE = 'git-message';

export function CommitBox() {
  const note = useId();
  const { status, toggled, message, busy, reads } = useGit();
  const picked = (status?.changes ?? []).filter((change) => isPicked(change, toggled));
  const suggested = suggestion(picked);
  const blocked = status?.operation !== null;
  const key = (event: KeyboardEvent) => {
    if (event.key !== 'Enter' || event.nativeEvent.isComposing) return;
    if (!(event.metaKey || event.ctrlKey)) return;
    event.preventDefault();
    void commit();
  };
  return (
    <div className={styles.commit}>
      <textarea
        id={MESSAGE}
        className={styles.message}
        aria-label={t('Lời commit')}
        aria-describedby={note}
        rows={2}
        value={message}
        placeholder={suggested || t('Lời commit')}
        onChange={(event) => useGit.setState({ message: event.target.value })}
        onKeyDown={key}
      />
      <p id={note} className={styles.hint}>
        {!picked.length && !blocked
          ? t('Tích chọn những mục muốn commit.')
          : !message.trim() && suggested
            ? t('Để trống thì commit với lời gợi ý trong ô.')
            : ''}
      </p>
      {contributions('commitChecks').map(
        ({ id, component: Check }) =>
          Check && <Check key={id} keys={picked.map(({ key }) => key)} reads={reads} />,
      )}
      <Button
        variant="primary"
        icon={GitCommitHorizontal}
        busy={busy === 'commit'}
        disabled={!picked.length || blocked || busy !== null}
        shortcut="Mod+Enter"
        onClick={() => void commit()}
      >
        {t('Commit {count} mục', { count: picked.length })}
      </Button>
    </div>
  );
}
