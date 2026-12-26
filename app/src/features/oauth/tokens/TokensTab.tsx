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
      <span>{t('Token đã lấy')}</span>
    </>
  );
}

/** Mọi token của workspace: danh sách bên trái, token đang chọn bên phải. */
export function TokensTab() {
  const { tokens, problem } = useTokens();
  const wanted = useChosenToken((state) => state.id);
  const version = useTokenVersion((state) => state.version);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `version` đổi nghĩa là phải đọc lại
  useEffect(() => void readTokens(), [version]);
  if (!tokens) {
    if (!problem) return <Waiting />;
    return (
      <EmptyState
        title={t('Chưa đọc được danh sách token')}
        actions={<Button onClick={() => void readTokens()}>{t('Thử lại')}</Button>}
      >
        <span className="selectable">{sentence(problem)}</span>
      </EmptyState>
    );
  }
  const current = tokens.find(({ id }) => id === wanted) ?? tokens[0];
  if (!current) {
    return (
      <EmptyState icon={KeyRound} title={t('Chưa có token nào')}>
        {t(
          'Token lấy bằng OAuth 2.0, request đăng nhập hoặc AWS SSO sẽ nằm ở đây. App cất chúng trong kho mã hóa của máy này, không ghi vào file của workspace.',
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
              {t('Xóa {count} token hết hạn', { count: over.length })}
            </Button>
          </div>
        )}
      </div>
      <TokenPane key={current.id} token={current} />
    </div>
  );
}
