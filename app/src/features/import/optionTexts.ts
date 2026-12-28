import type { OptionTexts } from '@/features/parts/OptionFields';
import { t } from '@/i18n';

/** Tên của các lựa chọn khi nhập, theo `id` trong `options()` của từng định dạng. */
export const optionTexts: OptionTexts = {
  names: {
    title: () => t('Request names from'),
    values: {
      summary: () => t('Summary'),
      operationId: () => 'operationId',
      address: () => t('URL'),
    },
  },
  folders: {
    title: () => t('Folders'),
    values: {
      tags: () => t('By tag'),
      paths: () => t('By URL'),
      none: () => t('No folders'),
    },
  },
  samples: {
    title: () => t('Sample data'),
    values: {
      examples: () => t('Example values'),
      types: () => t('Type names, like {sample}', { sample: '<string>' }),
    },
  },
  optionalParams: {
    title: () => t('Turn on optional parameters'),
    hint: () => t('When off, they stay in the table but are not sent'),
  },
  deprecated: {
    title: () => t('Include deprecated requests'),
    hint: () => t('{word} is added to the name', { word: '(deprecated)' }),
  },
  examples: {
    title: () => t('Create examples from the responses in the spec'),
  },
  apiOnly: {
    title: () => t('API calls only'),
    hint: () => t("Leave out the page's images, CSS, fonts and scripts"),
  },
  groupBy: {
    title: () => t('Folders'),
    values: {
      host: () => t('By host'),
      page: () => t('By page'),
    },
  },
  responses: {
    title: () => t('Keep responses as examples'),
  },
  soapVersion: {
    title: () => t('SOAP version'),
    hint: () => t('Used when the service declares both versions'),
    values: {
      '1.1': () => 'SOAP 1.1',
      '1.2': () => 'SOAP 1.2',
    },
  },
  optionalElements: {
    title: () => t('Fill in optional elements too'),
    hint: () => t('When off, the sample envelope only has the required elements'),
  },
};
