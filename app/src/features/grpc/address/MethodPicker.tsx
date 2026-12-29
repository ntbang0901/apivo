import clsx from 'clsx';
import { ChevronDown, TriangleAlert } from 'lucide-react';
import { useState } from 'react';
import { t } from '@/i18n';
import { useDoc } from '@/state/docs';
import { Popover } from '@/ui/Popover';
import { Spinner } from '@/ui/Spinner';
import { methodsOf, readDefinition, useDefinitions } from '../definitions';
import { kindName, shortMethod } from '../kinds';
import { MethodList } from './MethodList';
import styles from './MethodPicker.module.css';

/** The selected method, and the list of the server's or files' methods to choose from. */
export function MethodPicker({ id }: { id: string }) {
  const method = useDoc<'grpc'>(id)?.method ?? '';
  const definition = useDefinitions((all) => all[id]);
  const view = definition?.view;
  const [isOpen, setOpen] = useState(false);
  const known = methodsOf(view).find((one) => one.path === method);
  const isMissing = !!method && !!view?.services.length && !known;
  const open = (next: boolean) => {
    setOpen(next);
    // Opening it means wanting the newest list: the file may just have changed, the server may just have
    // started.
    if (next) void readDefinition(id, { ask: !view?.services.length });
  };
  return (
    <Popover
      title={t('Choose a method')}
      bare
      wide
      align="end"
      open={isOpen}
      onOpenChange={open}
      trigger={
        <button
          type="button"
          className={styles.trigger}
          aria-label={t('gRPC method: {method}', { method: method || t('none chosen') })}
          title={isMissing ? t('The definition has no such method') : method || undefined}
        >
          {(isMissing || view?.error) && (
            <TriangleAlert size={14} className={styles.warn} aria-hidden />
          )}
          <span className={clsx(styles.name, isMissing && styles.missing, !method && styles.none)}>
            {method ? shortMethod(method) : t('Choose a method')}
          </span>
          {known && <span className={styles.kind}>{kindName(known.kind)}</span>}
          {definition?.loading && <Spinner size={12} />}
          <ChevronDown size={13} aria-hidden />
        </button>
      }
    >
      <MethodList
        id={id}
        chosen={method}
        view={view ?? null}
        loading={definition?.loading ?? false}
        failed={definition?.failed ?? null}
        onDone={() => setOpen(false)}
      />
    </Popover>
  );
}
