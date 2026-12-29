import { KeyRound } from 'lucide-react';
import { useState } from 'react';
import type { ExportPlan } from '@/engine/api';
import { attempt } from '@/features/parts/items';
import { announce, move } from '@/features/parts/moveSecrets';
import { t } from '@/i18n';
import { openPlace } from '@/shell/openPlace';
import { docOf, openDoc } from '@/state/docs';
import { textAt } from '@/state/reveal';
import { Button } from '@/ui/Button';
import { Banner } from '@/ui/Notice';
import { Checkbox } from '@/ui/Toggle';
import styles from './ExportDialog.module.css';
import { Folded } from './Folded';
import { placeName, plainLabel, secretCount, secretNames } from './texts';

interface Props {
  plan: ExportPlan;
  secrets: boolean;
  localValues: boolean;
  onSecrets: (on: boolean) => void;
  onLocalValues: (on: boolean) => void;
  /** Closes the dialog to go to a place. */
  onLeave: () => void;
  /** A workspace file just changed, so it has to be computed again. */
  onMoved: () => void;
}

export function Secrets(props: Props) {
  const { plan, secrets, localValues, onSecrets, onLocalValues, onLeave, onMoved } = props;
  const [isMoving, setMoving] = useState(false);
  const count = secretCount(plan);
  // A place recognized only by field name, unclear which part is secret, is left for the user to fix.
  const movable = plan.plain.flatMap(({ item, pointer, from }) =>
    from === undefined ? [] : [{ item, pointer, from }],
  );
  const keep = async () => {
    setMoving(true);
    await attempt(t("Couldn't store it"), async () => {
      announce([{ moved: await move(movable, { kind: 'variable' }) }]);
    });
    setMoving(false);
    onMoved();
  };
  const names = secretNames(plan);
  const go = async (item: string, pointer: string) => {
    onLeave();
    // A saved body has no field of its own; it has to be extracted in the Body section.
    if (pointer.startsWith('/savedBodies/')) {
      return openPlace(item, { pointer: '/body', from: 0, to: 0 });
    }
    await openDoc(item);
    const doc = docOf(item)?.doc;
    await openPlace(item, { pointer, from: 0, to: doc ? textAt(doc, pointer).length : 0 });
  };
  return (
    <>
      {count > 0 && (
        <section className={styles.part}>
          {/* The picker comes first: the text below changes with it without pushing it around. */}
          <Checkbox label={t('Include secret values')} checked={secrets} onChange={onSecrets} />
          {secrets ? (
            <Banner kind="warn">
              {t(
                '{count} secret {count:value|values} will be readable in the file: {names}. Anyone with the file can use them.',
                { count, names },
              )}
            </Banner>
          ) : (
            <p>
              {t(
                '{count} secret {count:value is|values are} left out of the file: {names}. The variables are there, empty.',
                { count, names },
              )}
            </p>
          )}
        </section>
      )}
      {plan.localValues > 0 && (
        <section className={styles.part}>
          <Checkbox
            label={t("Write this machine's own values ({count} {count:variable|variables})", {
              count: plan.localValues,
            })}
            checked={localValues}
            onChange={onLocalValues}
          />
          <p className={styles.hint}>
            {t('When unchecked, the file holds the shared values that everyone sees.')}
          </p>
        </section>
      )}
      {plan.plain.length > 0 && (
        <section className={styles.part} aria-label={t('Secrets typed in plain text')}>
          <Banner
            kind="warn"
            actions={
              movable.length > 0 && (
                <Button size="sm" icon={KeyRound} busy={isMoving} onClick={() => void keep()}>
                  {t('Move to a secret variable')}
                </Button>
              )
            }
          >
            {plan.blocked
              ? t(
                  '{count} {count:place holds|places hold} plain-text passwords or tokens. This workspace blocks them, so resolve them before exporting.',
                  { count: plan.plain.length },
                )
              : t(
                  '{count} {count:place has|places have} a password or token typed straight in, and it will be in the file. Move it into a secret variable first to keep it out.',
                  { count: plan.plain.length },
                )}
          </Banner>
          <Folded
            entries={plan.plain}
            render={(secret) => (
              <li key={`${secret.item}${secret.pointer}`}>
                <span>
                  {placeName(secret)} <span className={styles.hint}>· {plainLabel(secret)}</span>
                </span>
                <button
                  type="button"
                  className={`${styles.link} ${styles.go}`}
                  onClick={() => void go(secret.item, secret.pointer)}
                >
                  {t('Go there')}
                </button>
              </li>
            )}
          />
        </section>
      )}
    </>
  );
}
