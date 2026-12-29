import { shownValue } from '@/editor/template';
import type { VariableDoc, VisibleVariable } from '@/engine/api';
import { ReadRow, ReadTable } from '@/features/parts/ReadTable';
import { t } from '@/i18n';
import { originOf, useVariables } from '@/state/variables';

interface Props {
  /** The environment variables are taken from. */
  from: string;
  rows: VariableDoc[];
  onChange: (rows: VariableDoc[]) => void;
}

/** A variable inherited from another environment. Setting it here makes this value win. */
export function InheritedVariables({ from, rows, onChange }: Props) {
  const inherited = useVariables(null, from).filter(({ origin }) => origin === 'environment');
  if (!inherited.length) return null;
  const own = new Set(rows.filter(({ enabled }) => enabled).map(({ name }) => name));
  const add = ({ name, value, secret }: VisibleVariable) =>
    onChange([...rows, { name, value, description: '', secret, enabled: true }]);
  return (
    <ReadTable
      title={t('Variables from another environment')}
      hint={t('Define a variable yourself and this environment uses the value in the table above.')}
    >
      {inherited.map((variable) => {
        const replaced = own.has(variable.name) || variable.shadowed;
        return (
          <ReadRow
            key={`${variable.scope} ${variable.name}`}
            name={variable.name}
            value={shownValue(variable)}
            dim={replaced}
            note={
              <>
                {originOf(variable)}{' '}
                {!replaced && (
                  <button type="button" onClick={() => add(variable)}>
                    {t('Override')}
                  </button>
                )}
              </>
            }
          />
        );
      })}
    </ReadTable>
  );
}
