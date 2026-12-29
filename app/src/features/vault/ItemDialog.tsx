import { useId, useState } from 'react';
import type { VaultItemView } from '@/engine/api';
import { call, errorMessage } from '@/engine/client';
import { t } from '@/i18n';
import { readVault, useVault, useVaultItems, type VaultDraft } from '@/state/vault';
import { Dialog } from '@/ui/Dialog';
import { openDialog } from '@/ui/dialogs';
import { Banner } from '@/ui/Notice';
import { SecretField } from '@/ui/SecretField';
import { Field, TextField } from '@/ui/TextField';
import { Segmented } from '@/ui/Toggle';
import { toast } from '@/ui/toast';
import { tellKept } from '../parts/keepInVault';
import { readValue } from '../parts/vaultValue';
import styles from './dialogs.module.css';
import { domainsIn, freeName } from './rows';
import { withStore } from './stores/actions';
import { LinkFields } from './stores/LinkFields';

/** Equal to `SHORTEST` in the engine: masking anything shorter would mask by mistake everywhere. */
const MASKED_FROM = 4;

/** The new item's name, or `null` when the user changes their mind. */
export async function addItem({ name = '', ...draft }: VaultDraft = {}): Promise<string | null> {
  if (!useVault.getState().items) await readVault();
  const free = freeName(name, useVault.getState().items ?? []);
  const added = await openDialog<string>((close) => (
    <ItemDialog draft={{ ...draft, name: free }} close={close} />
  ));
  return added ?? null;
}

/** Where the value lives. */
type Source = 'here' | 'store';

/** `uses` is the number of places in the workspace writing this item's name. */
export async function editItem(item: VaultItemView, uses: number): Promise<void> {
  await openDialog<string>((close) => <ItemDialog item={item} uses={uses} close={close} />);
}

/** No sign-in question: the item is saved, this is only a reminder. */
async function tryNow(name: string, store: string, place: string): Promise<void> {
  try {
    const { length, fields } = await call('vault.tryPlace', { store, place });
    if (length !== null) return;
    toast(t('Saved “{name}” but no field is chosen yet', { name }), {
      kind: 'warn',
      description: t('This secret has several fields: {fields}. Edit the item to choose one.', {
        fields: fields.join(', '),
      }),
      timeout: 20_000,
    });
  } catch (error) {
    toast(t("Saved “{name}”, but couldn't fetch it yet", { name }), {
      kind: 'warn',
      description: errorMessage(error),
      timeout: 20_000,
    });
  }
}

interface Props {
  item?: VaultItemView;
  uses?: number;
  draft?: VaultDraft;
  close: (name?: string) => void;
}

function ItemDialog({ item, uses = 0, draft = {}, close }: Props) {
  const [name, setName] = useState(item?.name ?? draft.name ?? '');
  /** `null` while untouched, so saving does not overwrite the existing value. */
  const [value, setValue] = useState<string | null>(draft.value ?? null);
  const [source, setSource] = useState<Source>(item?.store || draft.external ? 'store' : 'here');
  const [store, setStore] = useState(item?.store ?? null);
  const [place, setPlace] = useState(item?.place ?? '');
  const isLinked = source === 'store';
  /** An item taken from a store keeps nothing on the machine to view. */
  const hasKept = Boolean(item?.hasValue && !item.store);
  const [read, setRead] = useState('');
  const [seen, setSeen] = useState(false);
  const [note, setNote] = useState(item?.note ?? '');
  const [domains, setDomains] = useState((item?.domains ?? []).join('\n'));
  const [problem, setProblem] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const domainsId = useId();
  const sourceId = useId();
  const others = useVaultItems().filter(({ id }) => id !== item?.id);
  const typed = name.trim().normalize();
  const nameProblem = /[{}]/.test(name)
    ? t("The name can't contain braces")
    : others.some((one) => one.name === typed)
      ? t('The vault already has an item with this name')
      : null;

  const show = async (next: boolean) => {
    if (next && item && hasKept && value === null && !read) {
      const saved = await readValue(item);
      if (saved === null) return;
      setRead(saved);
    }
    setSeen(next);
  };

  const save = async (): Promise<string | undefined> => {
    const fields = { name: typed, note, domains: domainsIn(domains) };
    if (isLinked) {
      await call('vault.link', {
        ...fields,
        ...(item ? { id: item.id } : {}),
        store: store ?? '',
        place,
      });
      return typed;
    }
    if (!item) {
      await call('vault.add', { ...fields, ...(value ? { value } : {}) });
      return typed;
    }
    // The host list must take effect before the new value can be used.
    await call('vault.change', { id: item.id, ...fields });
    // Leaving the value field of a store item empty removes the link.
    if (value !== null || item.store) {
      await call('vault.setValue', { id: item.id, value: value ?? '' });
    }
    return typed;
  };
  const submit = async () => {
    setBusy(true);
    setProblem(null);
    try {
      const saved = await withStore(save);
      if (saved === undefined) return;
      // Fetches at once, so a mistyped place shows now rather than at send.
      if (isLinked && store) void tryNow(saved, store, place);
      // Added from an input, that input gets the reference itself, with nothing to explain.
      if (!item && !draft.name && draft.value === undefined) {
        tellKept(saved);
      }
      close(saved);
    } catch (error) {
      setProblem(errorMessage(error));
    } finally {
      setBusy(false);
    }
  };

  const isRenamed = item !== undefined && uses > 0 && typed !== item.name;
  return (
    <Dialog
      title={item ? t('Edit “{name}”', { name: item.name }) : t('Add to the vault')}
      submitLabel={item ? t('Save') : t('Add')}
      submitDisabled={!typed || nameProblem !== null || (isLinked && (!store || !place.trim()))}
      busy={busy}
      onClose={() => close()}
      onSubmit={() => void submit()}
    >
      {problem && <Banner kind="error">{problem}</Banner>}
      <TextField
        label={t('Name')}
        value={name}
        onChange={setName}
        error={nameProblem}
        hint={
          isRenamed
            ? t(
                '{count} {count:place|places} in this workspace still {count:uses|use} the old name and will need updating.',
                {
                  count: uses,
                },
              )
            : undefined
        }
        placeholder={t('e.g. Stripe key')}
        selectOnFocus={!item}
        {...(item || draft.name ? {} : { 'data-first-focus': true })}
      />
      <Field id={sourceId} label={t('Where the value lives')}>
        <span id={sourceId}>
          <Segmented
            label={t('Where the value lives')}
            value={source}
            options={[
              { value: 'here', label: t('In the vault') },
              { value: 'store', label: t('External store') },
            ]}
            onChange={setSource}
          />
        </span>
      </Field>
      {isLinked ? (
        <>
          {hasKept && (
            <Banner kind="warn">
              {t('The value kept in the vault will be deleted when you save.')}
            </Banner>
          )}
          <LinkFields store={store} place={place} onStore={setStore} onPlace={setPlace} />
        </>
      ) : (
        <SecretField
          label={t('Value')}
          value={value ?? (seen ? read : '')}
          onChange={(next) => setValue(next)}
          seen={seen}
          onSeen={(next) => void show(next)}
          hint={
            value !== null && value.length > 0 && value.length < MASKED_FROM
              ? t(
                  "The app can't mask values shorter than {count} characters in history, the console and results.",
                  { count: MASKED_FROM },
                )
              : undefined
          }
          firstFocus={Boolean(!item && draft.name && !draft.value)}
          placeholder={
            hasKept && value === null
              ? t('Has a value. Type here to replace it.')
              : t('You can leave this empty and fill it in later')
          }
        />
      )}
      <Field
        id={domainsId}
        label={t('Only sent to')}
        hint={
          isLinked && !domains.trim()
            ? t('Recommended: a value from a store is only sent to these hosts.')
            : t(
                'One host per line, like api.example.com or *.example.com, with a port if needed. Leave empty to allow any host.',
              )
        }
      >
        <textarea
          id={domainsId}
          rows={Math.min(6, Math.max(2, domains.split('\n').length))}
          value={domains}
          spellCheck={false}
          placeholder="api.example.com"
          className={styles.lines}
          onChange={(event) => setDomains(event.target.value)}
        />
      </Field>
      <TextField
        label={t('Note')}
        value={note}
        onChange={setNote}
        placeholder={t('Where it came from, whose it is, when it expires')}
      />
    </Dialog>
  );
}
