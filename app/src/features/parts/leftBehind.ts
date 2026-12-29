import type { LeftVariables } from '@/engine/api';
import { t } from '@/i18n';

export const variableNames = (left: LeftVariables[]): string =>
  left.map(({ name, variables }) => `${variables.join(', ')} (${name})`).join('; ');

/** What could not carry over to the new place, so the user knows what to do next. */
export function leftBehind(
  secrets: LeftVariables[],
  detached = 0,
  kept: string[] = [],
): string | undefined {
  const lines = [
    secrets.length > 0 &&
      t("Secret values didn't come along. Enter them again: {names}.", {
        names: variableNames(secrets),
      }),
    detached > 0 &&
      t(
        '{count} {count:request|requests} left in place used to follow what you moved. Now detached with nothing lost.',
        {
          count: detached,
        },
      ),
    kept.length > 0 &&
      t(
        'The destination already has {names} with different content, so its copy was kept. Check the items that use it.',
        { names: kept.join(', ') },
      ),
  ].filter(Boolean);
  return lines.length ? lines.join(' ') : undefined;
}
