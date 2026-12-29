import clsx from 'clsx';
import { useRef } from 'react';
import type { VisibleVariable } from '@/engine/api';
import { t } from '@/i18n';
import { openItem } from '@/state/tabs';
import { TRIAL } from '@/state/trials';
import { findVariable, originOf, whereOf } from '@/state/variables';
import { useVaultItems, VAULT, vaultItemOf, vaultTrouble } from '@/state/vault';
import { Button } from '@/ui/Button';
import { Floating } from '@/ui/Floating';
import { useDynamicVariables, useVariableFunctions } from './dynamic';
import { type Expression, plainName, readExpression } from './expression';
import { useLeave } from './leave';
import { MissingForm } from './MissingForm';
import { nameToEdit, shownValue } from './template';
import { variableTools } from './tools';
import { ValueForm } from './ValueForm';
import styles from './VariableCard.module.css';
import { VaultForm } from './VaultForm';

/** Stores what is half typed in the card. `null` while nothing new was typed. */
export type Keep = (() => void) | null;

interface Props {
  /** What sits between the two pairs of braces. */
  name: string;
  /** The `{{name}}` text this card is about. */
  place: HTMLElement;
  variables: VisibleVariable[];
  /** Opened by a click or a key rather than by hovering, so typing starts at once. */
  editNow?: boolean;
  onClose: () => void;
}

/** The card of one variable: the value in use, where it comes from, what it hides, and editing in place. */
export function VariableCard({ name, place, variables, editNow = false, onClose }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const known = useVariableFunctions();
  const dynamic = useDynamicVariables().find((one) => one.name === name);
  const expression = findVariable(variables, name) ? null : readExpression(name, known);
  const own = nameToEdit(name, variables);
  const variable = own === null ? undefined : findVariable(variables, own);
  /** Declared somewhere in the workspace, as opposed to a trial value or a vault item. */
  const inDataset = variable?.origin === 'dataset' ? variable : undefined;
  const declared =
    variable && !inDataset && ![TRIAL, VAULT].includes(variable.scope) ? variable : undefined;
  const items = useVaultItems();
  /** An environment variable can also take its value from the vault. */
  const inVault = own === null ? null : (vaultItemOf(own) ?? variable?.fromVault ?? null);
  const item = items.find((one) => one.name === inVault);
  const trouble = inVault === null ? null : vaultTrouble(inVault, items);
  const hidden = variables.filter((one) => one.name === own && one.shadowed);
  const typed = useRef<Keep>(null);
  const isClosed = useRef(false);
  // Closing the card returns the cursor, and that does not count as the user leaving the card.
  const close = () => {
    if (isClosed.current) return;
    isClosed.current = true;
    onClose();
  };
  const keepAndClose = () => {
    if (!isClosed.current) typed.current?.();
    close();
  };
  useLeave([place, box], close, keepAndClose);
  const anchor = useAnchor(place);
  return (
    <Floating
      role="dialog"
      aria-label={t('Variable {name}', { name })}
      anchor={anchor}
      className={styles.card}
      data-own-keys="Mod+Enter"
      onKeyDown={(event) => {
        event.stopPropagation();
        if (event.nativeEvent.isComposing) return;
        if (event.key === 'Escape') close();
        else if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) keepAndClose();
        else if (event.key === 'F2' && declared) {
          event.preventDefault();
          keepAndClose();
          void variableTools().rename?.(declared.scope, declared.name);
        }
      }}
    >
      <div ref={box} className={styles.content}>
        <div className={styles.head}>
          <strong className="mono selectable">{own ?? name}</strong>
          <span className={clsx(styles.origin, trouble && styles.trouble)}>
            {trouble ??
              (variable
                ? originOf(variable)
                : dynamic
                  ? t('Built-in variable')
                  : own !== null && t('No such variable yet'))}
          </span>
        </div>
        {variable?.fromVault && (
          <p className={styles.about}>
            {t('Taken from “{name}” in the vault', { name: variable.fromVault })}
          </p>
        )}
        {dynamic && <p className={styles.about}>{dynamic.about}</p>}
        {expression && <About expression={expression} />}
        {inVault !== null && (
          <VaultForm
            key={`${inVault} ${item?.id}`}
            name={inVault}
            item={item}
            editNow={editNow}
            typed={typed}
            onDone={close}
          />
        )}
        {inDataset && (
          <>
            <p className={clsx(styles.about, 'mono', 'selectable')}>{shownValue(inDataset)}</p>
            <p className={styles.about}>{t('This name is replaced with the ID above.')}</p>
            <Button
              size="sm"
              onClick={() => {
                close();
                openItem(inDataset.scope);
              }}
            >
              {t('Open dataset')}
            </Button>
          </>
        )}
        {own !== null &&
          !inDataset &&
          inVault === null &&
          (declared ? (
            <ValueForm
              key={own}
              variable={declared}
              editNow={editNow}
              typed={typed}
              onDone={close}
            />
          ) : (
            <MissingForm
              key={own}
              name={own}
              trial={variable ? shownValue(variable) : null}
              where={whereOf(variables)}
              editNow={editNow}
              typed={typed}
              onDone={close}
            />
          ))}
        {declared && inVault === null && (
          <p className={styles.about}>
            {t('Changes this machine only. The shared file stays as it is.')}
          </p>
        )}
        {hidden.map((one) => (
          <p key={one.scope} className={styles.about}>
            {t('Hides the value in {scope}: {value}', {
              scope: originOf(one),
              value: shownValue(one) || t('empty'),
            })}
          </p>
        ))}
        {declared && <Links variable={declared} onDone={keepAndClose} />}
      </div>
    </Floating>
  );
}

/** Recoloring the text replaces the old element; the card still has to stay put. */
function useAnchor(place: HTMLElement): () => DOMRect {
  const last = useRef(new DOMRect());
  return () => {
    if (place.isConnected) last.current = place.getBoundingClientRect();
    return last.current;
  };
}

function About({ expression: { source, calls, strange } }: { expression: Expression }) {
  return (
    <>
      {source.kind === 'question' && (
        <p className={styles.about}>
          {source.masked
            ? t('Asked on every send, hidden, and never remembered.')
            : t('Asked when you send, and never written to a file.')}
        </p>
      )}
      {source.kind === 'file' && (
        <p className={styles.about}>
          {t('Reads {path} when you send.', { path: source.path || '?' })}
        </p>
      )}
      {source.kind === 'response' && (
        <p className={styles.about}>
          {source.path
            ? t('Takes {path} from the latest response of “{request}”.', {
                path: source.path,
                request: plainName(source.request),
              })
            : t('Takes the whole latest response of “{request}”.', {
                request: plainName(source.request),
              })}
        </p>
      )}
      {strange ? (
        <p className={styles.problem}>
          {t('There is no function named {name}', { name: strange })}
        </p>
      ) : (
        calls.length > 0 && (
          <p className={styles.about}>{t('Then applies: {calls}', { calls: calls.join(' → ') })}</p>
        )
      )}
    </>
  );
}

function Links({ variable, onDone }: { variable: VisibleVariable; onDone: () => void }) {
  const { open, rename, findUses } = variableTools();
  const { scope, name } = variable;
  const link = (label: string, run: typeof open) =>
    run && (
      <button
        type="button"
        onClick={() => {
          onDone();
          void run(scope, name);
        }}
      >
        {label}
      </button>
    );
  return (
    <div className={styles.links}>
      {link(t('Open where it is defined'), open)}
      {link(t('Rename…'), rename)}
      {link(t('Find uses'), findUses)}
    </div>
  );
}
