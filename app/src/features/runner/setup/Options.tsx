import { OptionGroup as Group } from '@/features/parts/OptionGroup';
import { TagsField } from '@/features/parts/TagsField';
import { t } from '@/i18n';
import { contributions } from '@/shell/registry';
import { nameOf, nodeOf, useTree } from '@/state/tree';
import { useActiveEnvironment } from '@/state/variables';
import { Select } from '@/ui/Select';
import { Field, NumberField } from '@/ui/TextField';
import { Checkbox } from '@/ui/Toggle';
import { LONGEST_WAIT, MOST_THREADS } from '../config';
import { changeConfig, useRunTab } from '../tab';
import styles from './Options.module.css';
import { RunData } from './RunData';

/**
 * The select value for "follow the active environment", since `null` and an empty string already mean
 * something else.
 */
const FOLLOW = 'follow';

/** How to run. Every field has a usable default. */
export function Options({ id: tab }: { id: string }) {
  const { config, targets } = useRunTab(tab);
  const change = (some: Parameters<typeof changeConfig>[1]) => changeConfig(tab, some);
  const seconds = (ms: number) => (ms ? ms / 1000 : null);
  return (
    <>
      <Group title={t('Data')}>
        <Environment tab={tab} />
        <RunData tab={tab} />
      </Group>
      <Group title={t('When a request fails')}>
        <Choice
          label={t('Then')}
          value={config.stop}
          options={[
            { value: 'never', label: t('Keep going to the end') },
            {
              value: 'onError',
              label: t("Stop when it can't be sent"),
              description: t('Or when a script breaks. Failed tests do not stop the run.'),
            },
            { value: 'onFailure', label: t('Stop at the first failure') },
          ]}
          onChange={(stop) => change({ stop })}
        />
        <div className={styles.pair}>
          <NumberField
            label={t('Send again')}
            value={config.retryTimes || null}
            placeholder={t('No')}
            max={1000}
            unit={t('times')}
            onChange={(times) => change({ retryTimes: times ?? 0 })}
          />
          <NumberField
            label={t('Wait between')}
            value={config.retryWaitMs || null}
            placeholder="0"
            max={LONGEST_WAIT}
            unit="ms"
            onChange={(wait) => change({ retryWaitMs: wait ?? 0 })}
          />
        </div>
        {config.retryTimes > 0 && (
          <>
            <p className={styles.hint}>
              {t('Sends again until every test passes, useful when waiting for a background job.')}
            </p>
            <Checkbox
              label={t('Status 400 and up also counts as failed')}
              checked={config.retryOnErrorStatus}
              onChange={(retryOnErrorStatus) => change({ retryOnErrorStatus })}
            />
          </>
        )}
      </Group>
      <Group title={t('Pace')}>
        <div className={styles.pair}>
          <NumberField
            label={t('Delay between requests')}
            value={config.delayMs || null}
            placeholder="0"
            max={LONGEST_WAIT}
            unit="ms"
            onChange={(delay) => change({ delayMs: delay ?? 0 })}
          />
          <NumberField
            label={t('Time limit for the run')}
            value={seconds(config.timeoutMs)}
            placeholder={t('No limit')}
            max={86_400}
            unit="s"
            onChange={(limit) => change({ timeoutMs: (limit ?? 0) * 1000 })}
          />
        </div>
        <NumberField
          label={t('Iterations at the same time')}
          value={config.threads}
          min={1}
          max={MOST_THREADS}
          hint={
            config.threads > 1
              ? t(
                  "Each iteration has its own copy of the variables and can't see changes from others.",
                )
              : undefined
          }
          onChange={(threads) => change({ threads: threads ?? 1 })}
        />
        {config.threads > 1 && (
          <Field id="run-together" label={t('Tags of requests that run side by side')}>
            <TagsField
              tags={config.togetherTags}
              onChange={(togetherTags) => change({ togetherTags })}
              className={styles.tags}
            />
          </Field>
        )}
      </Group>
      <Group title={t('Cookies and variables')}>
        <Choice
          label={t('Cookies')}
          value={config.cookies}
          options={[
            { value: 'shared', label: t('Share with other requests') },
            { value: 'own', label: t('Start with an empty jar') },
          ]}
          onChange={(cookies) => change({ cookies })}
        />
        {config.threads > 1 && (
          <Checkbox
            label={t('Parallel iterations share cookies')}
            checked={config.threadsShareCookies}
            onChange={(threadsShareCookies) => change({ threadsShareCookies })}
          />
        )}
        <Checkbox
          label={t('Keep variable changes made by scripts')}
          checked={config.keepVariables}
          onChange={(keepVariables) => change({ keepVariables })}
        />
        {config.threads > 1 && config.keepVariables && (
          <p className={styles.hint}>
            {t(
              'With iterations running at the same time, only the last finished iteration keeps its variables, and pressing Stop keeps nothing from the collection still running.',
            )}
          </p>
        )}
      </Group>
      <Group title={t('What to keep')}>
        <Choice
          label={t('Response body')}
          value={config.bodies}
          options={[
            { value: 'all', label: t('Keep all') },
            { value: 'failed', label: t('Only for failed requests') },
            {
              value: 'none',
              label: t("Don't keep"),
              description: t('Lightest, for very large runs.'),
            },
          ]}
          onChange={(bodies) => change({ bodies })}
        />
      </Group>
      {contributions('runOptions').map(({ id, component: Part }) => (
        <Part key={id} targets={targets} config={config} onChange={change} />
      ))}
    </>
  );
}

export function Choice<T extends string>(props: Parameters<typeof Select<T>>[0]) {
  const id = `run-${props.label}`;
  return (
    <Field id={id} label={props.label}>
      <Select id={id} {...props} />
    </Field>
  );
}

function Environment({ tab }: { tab: string }) {
  const { config } = useRunTab(tab);
  const active = useActiveEnvironment();
  const environments = useTree((state) => state.environments);
  const nameFor = (id: string | null) => {
    const node = nodeOf(id);
    return node ? nameOf(node) : t('No environment');
  };
  const { environment } = config;
  return (
    <Choice
      label={t('Environment')}
      value={environment ?? FOLLOW}
      options={[
        {
          value: FOLLOW,
          label: active
            ? t('Active: {name}', { name: nameFor(active) })
            : t('Same as the app, none active now'),
          description: t("Follows the app's active environment."),
        },
        { value: '', label: nameFor(null) },
        ...environments.map((id) => ({ value: id, label: nameFor(id) })),
        ...(environment && !nodeOf(environment)
          ? [{ value: environment, label: t('Deleted environment') }]
          : []),
      ]}
      onChange={(chosen) => changeConfig(tab, { environment: chosen === FOLLOW ? null : chosen })}
    />
  );
}
