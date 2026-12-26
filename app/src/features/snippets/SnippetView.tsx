import { CodeXml, Copy, RotateCw } from 'lucide-react';
import { useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { languageNamed } from '@/editor/languages';
import type { Compose } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { EmptyState } from '@/ui/Notice';
import { NoteBanners } from './NoteBanners';
import styles from './SnippetView.module.css';
import { StyleMenu } from './StyleMenu';
import { useResolve, useStyles, useTarget, useTargets } from './state';
import { TargetPicker } from './TargetPicker';
import { useSnippet } from './useSnippet';

/**
 * Chọn ngôn ngữ, cách viết, và code của một request bất kỳ. `request` phải giữ nguyên giữa các lần vẽ
 * khi nội dung không đổi.
 */
export function SnippetView({ request }: { request: Compose | null }) {
  const targets = useTargets();
  const [chosen, choose] = useTarget();
  const [styleOf] = useStyles();
  const [resolve] = useResolve();
  // Cố ý không nhớ lại: mở request khác hay mở lại app là bí mật được giấu như cũ.
  const [secrets, setSecrets] = useState(false);
  const target = targets.find(({ id }) => id === chosen) ?? targets[0];
  const { shown, problem, retry } = useSnippet(target ? request : null, {
    target: target?.id ?? chosen,
    options: styleOf[target?.id ?? chosen],
    resolve,
    secrets,
  });
  if (!target) return null;
  const highlight = targets.find(({ id }) => id === shown?.target)?.highlight ?? 'text';
  return (
    <div className={styles.view}>
      <div className={styles.bar}>
        <TargetPicker targets={targets} value={target.id} onChange={choose} />
        <StyleMenu target={target} secrets={secrets} onSecrets={setSecrets} />
        <IconButton
          label={t('Sao chép mã')}
          icon={Copy}
          disabled={!shown?.code || problem !== null}
          onClick={() => shown && copyText(shown.code, t('Đã sao chép mã'))}
        />
      </div>
      {problem !== null ? (
        <EmptyState
          title={t('Chưa viết được mã')}
          actions={
            <Button icon={RotateCw} onClick={retry}>
              {t('Thử lại')}
            </Button>
          }
        >
          {problem}
        </EmptyState>
      ) : shown?.blank ? (
        <EmptyState icon={CodeXml} title={t('Request chưa có địa chỉ')}>
          {t('Nhập địa chỉ là mã hiện ở đây.')}
        </EmptyState>
      ) : (
        shown && (
          <>
            <NoteBanners notes={shown.notes} secrets={secrets} onSecrets={setSecrets} />
            <CodeEditor
              label={t('Mã của request')}
              value={shown.code}
              language={languageNamed(highlight)}
              className={styles.code ?? ''}
            />
          </>
        )
      )}
    </div>
  );
}
