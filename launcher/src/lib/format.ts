import { t, useLanguageStore, type TranslationKey } from "../i18n";

const UNITS: readonly TranslationKey[] = ["unit.b", "unit.kb", "unit.mb", "unit.gb", "unit.tb"];
const LAST = UNITS.length - 1;

/** Знаков после запятой: байты — целые, до 10 единиц — один знак («1,5 МБ»), дальше — целые. */
function fractionDigits(unit: number, value: number): number {
  return unit === 0 || value >= 10 ? 0 : 1;
}

/**
 * Размер для людей: «512 Б», «1,5 МБ», «12 ГБ». Единицы двоичные (1 КБ = 1024 Б), как в
 * Проводнике Windows; подписи и запятая — по языку интерфейса. В компоненте вызывать после
 * `useT()`: тогда строка обновляется при смене языка.
 */
export function formatBytes(bytes: number): string {
  let value = Number.isFinite(bytes) ? Math.max(0, bytes) : 0;
  let unit = 0;
  while (unit < LAST && value >= 1024) {
    value /= 1024;
    unit += 1;
  }
  // 1023,96 КБ при округлении дали бы «1024 КБ» — это уже «1 МБ».
  const digits = fractionDigits(unit, value);
  if (unit < LAST && Math.round(value * 10 ** digits) / 10 ** digits >= 1024) {
    value /= 1024;
    unit += 1;
  }
  const number = new Intl.NumberFormat(useLanguageStore.getState().language, {
    maximumFractionDigits: fractionDigits(unit, value),
  }).format(value);
  return `${number} ${t(UNITS[unit])}`;
}
