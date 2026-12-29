import type { LinkPart } from '@/engine/api';
import { t } from '@/i18n';

/** The name users see for each part, matching the editor's section names. */
export function partName(part: LinkPart): string {
  const names: Record<LinkPart, () => string> = {
    name: () => t('Name'),
    address: () => t('URL'),
    params: () => t('Params'),
    auth: () => t('Authorization'),
    headers: () => t('Headers'),
    body: () => t('Body'),
    // The Checks table goes with the script, so taking back this part takes back both.
    scripts: () => t('Scripts and Checks'),
    settings: () => t('Settings'),
    docs: () => t('Docs'),
    examples: () => t('Examples'),
  };
  return names[part]();
}
