import type { OptionTexts } from '@/features/parts/OptionFields';
import { t } from '@/i18n';

/** Names of the formats, by the `id` the engine gives. */
export const FORMATS: Record<string, { name: () => string; about: () => string }> = {
  postman: {
    name: () => 'Postman v2.1',
    about: () => t('For Postman, Newman and apps that read Postman files'),
  },
  'postman-dump': {
    name: () => t('Postman data dump (ZIP)'),
    about: () => t('Everything in one ZIP file, the way Postman exports all data'),
  },
  s1post: {
    name: () => t('{app} ZIP'),
    about: () => t('Imports back into {app} with nothing lost, except secret values'),
  },
  http: {
    name: () => t('.http file'),
    about: () => t('For JetBrains HTTP Client and VS Code REST Client'),
  },
};

export const optionTexts: OptionTexts = {
  split: {
    title: () => t('Each .http file holds'),
    values: {
      collection: () => t('One collection'),
      folder: () => t('One folder'),
    },
  },
  variables: {
    title: () => t('Where collection variables go'),
    values: {
      inline: () => t('At the top of each file, as @name'),
      envFile: () => 'http-client.env.json',
    },
  },
};
