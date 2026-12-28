import { t } from '@/i18n';
import type { OptionTexts } from '../parts/OptionFields';

export const OPTION_TEXTS: OptionTexts = {
  shell: {
    title: () => t('Run in'),
    hint: () => t('Uses the quotes and line breaks that terminal expects'),
    values: {
      sh: () => 'macOS, Linux',
      cmd: () => 'Windows cmd',
      powershell: () => 'PowerShell 7',
    },
  },
  keepMethod: {
    title: () => t('Keep the method on redirect'),
    hint: () => t('Otherwise POST may turn into GET at the new address'),
  },
  silent: {
    title: () => t('Hide the progress meter'),
    hint: () => t('Prints only the response, no progress or errors'),
  },
  multiLine: { title: () => t('Split over several lines') },
  longFlags: {
    title: () => t('Use long flags'),
    hint: () => t('For example {long} instead of {short}', { long: '--header', short: '-H' }),
  },
  quotes: {
    title: () => t('Quotes'),
    values: { single: () => t('Single'), double: () => t('Double') },
  },
  async: {
    title: () => t('Use async/await'),
    hint: () => t('When off, uses {way}', { way: '.then()' }),
  },
  frame: {
    title: () => t('Include the program around it'),
    hint: () => t('Has the imports and main function needed to run as is'),
  },
  indentType: {
    title: () => t('Indent with'),
    values: { space: () => t('Spaces'), tab: () => 'Tab' },
  },
  indentCount: { title: () => t('Characters per indent level') },
  followRedirects: {
    title: () => t('Follow redirects'),
    values: {
      request: () => t("As in the request's settings"),
      on: () => t('Yes'),
      off: () => t('No'),
    },
  },
  timeout: {
    title: () => t('Time limit, in seconds'),
    hint: () => t("0 means as in the request's settings"),
  },
  trimBody: { title: () => t('Trim spaces around the body') },
};
