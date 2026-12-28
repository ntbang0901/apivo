import { Check, CodeXml, Copy, RotateCw, Settings } from 'lucide-react';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';
import { CodeEditor } from '@/editor/CodeEditor';
import { languageNamed } from '@/editor/languages';
import type { Compose, VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { Button, IconButton } from '@/ui/Button';
import { copyText } from '@/ui/copy';
import { useSlow } from '@/ui/delay';
import { EmptyState } from '@/ui/Notice';
import { attempt } from '../parts/items';
import { hanging } from './hanging';
import { NoteBanners } from './NoteBanners';
import styles from './SnippetView.module.css';
import { StylePanel } from './StylePanel';
import { focusCopy, useResolve, useStyles, useTarget, useTargets } from './state';
import { TargetPicker } from './TargetPicker';
import { useSnippet } from './useSnippet';

interface Props {
  /** Phải giữ nguyên giữa các lần vẽ khi nội dung không đổi. */
  request: Compose | null;
  /** Request đọc từ một lệnh vừa dán: mọi giá trị viết ra đúng như trong lệnh, không có gì để giấu. */
  literal?: boolean;
  /** Để tô những `{{biến}}` còn nguyên trong mã. */
  variables?: VisibleVariable[] | undefined;
}

/** Chọn ngôn ngữ, cách viết, và code của một request bất kỳ. */
export function SnippetView({ request, literal = false, variables }: Props) {
  const { targets, problem: noTargets, retry: askTargets } = useTargets();
  const [chosen, choose] = useTarget(literal);
  const [styleOf] = useStyles();
  const [resolve] = useResolve();
  // Cố ý không nhớ lại: mở request khác hay mở lại app là bí mật được giấu như cũ.
  const [secrets, setSecrets] = useState(false);
  const [tuning, setTuning] = useState(false);
  const [copied, setCopied] = useState(false);
  const gear = useRef<HTMLButtonElement>(null);
  const copyButton = useRef<HTMLButtonElement>(null);
  const panel = useId();
  const target = targets.find(({ id }) => id === chosen) ?? targets[0];
  const { shown, problem, retry, latest } = useSnippet(target ? request : null, {
    target: target?.id ?? chosen,
    options: styleOf[target?.id ?? chosen],
    resolve: resolve && !literal,
    secrets: secrets || literal,
  });
  useEffect(() => {
    if (!copied) return;
    const timer = setTimeout(() => setCopied(false), 1400);
    return () => clearTimeout(timer);
  }, [copied]);
  const canCopy = Boolean(shown?.code) && problem === null;
  const isAnswered = shown !== null || problem !== null;
  useEffect(() => {
    if (!focusCopy.wanted || !isAnswered) return;
    // Chưa có mã để chép thì thôi hẳn: đợi tới khi có là giật con trỏ khỏi ô địa chỉ đang gõ.
    focusCopy.wanted = false;
    if (canCopy) copyButton.current?.focus();
  }, [isAnswered, canCopy]);
  if (!target) {
    if (noTargets !== null) return <Failed onRetry={askTargets}>{noTargets}</Failed>;
    return <Waiting />;
  }
  const copy = async () => {
    const view = await attempt(t("Couldn't write the code"), latest);
    if (!view?.code) return;
    await copyText(view.code, t('Code copied'));
    setCopied(true);
  };
  const highlight = targets.find(({ id }) => id === shown?.wanted.target)?.highlight ?? 'text';
  return (
    <div className={styles.view}>
      <div className={styles.bar}>
        <TargetPicker targets={targets} value={target.id} onChange={choose} />
        <IconButton
          ref={gear}
          label={t('Code style')}
          icon={Settings}
          size="sm"
          active={tuning}
          aria-expanded={tuning}
          aria-controls={tuning ? panel : undefined}
          onClick={() => setTuning(!tuning)}
        />
        <IconButton
          ref={copyButton}
          label={t('Copy code')}
          icon={copied ? Check : Copy}
          size="sm"
          disabled={!canCopy}
          onClick={copy}
        />
      </div>
      {tuning && (
        <StylePanel
          id={panel}
          target={target}
          secrets={secrets}
          onSecrets={literal ? null : setSecrets}
          onClose={() => {
            setTuning(false);
            gear.current?.focus();
          }}
        />
      )}
      {problem !== null ? (
        <Failed onRetry={retry}>{problem}</Failed>
      ) : !shown ? (
        request && <Waiting />
      ) : shown.blank ? (
        <EmptyState icon={CodeXml} title={t('The request has no address yet')}>
          {t('Enter an address and the code shows up here.')}
        </EmptyState>
      ) : (
        <>
          <NoteBanners notes={shown.notes} secrets={secrets} onSecrets={setSecrets} />
          <CodeEditor
            label={t('Code for the request')}
            value={shown.code}
            language={languageNamed(highlight)}
            className={styles.code ?? ''}
            extensions={hanging}
            {...(variables && { variables })}
            wrap
          />
        </>
      )}
    </div>
  );
}

function Failed({ onRetry, children }: { onRetry: () => void; children: ReactNode }) {
  return (
    <EmptyState
      title={t("Couldn't write the code")}
      actions={
        <Button icon={RotateCw} onClick={onRetry}>
          {t('Try again')}
        </Button>
      }
    >
      {children}
    </EmptyState>
  );
}

/** Thường thì mã có ngay, nên chỉ nói khi phải chờ lâu để màn hình không nháy. */
function Waiting() {
  return useSlow(true) && <EmptyState title={t('Writing the code…')} />;
}
