import { create } from "zustand";
import ru from "./ru.json";
import en from "./en.json";

// Минимальный i18n. Язык из настроек применяет стор настроек (src/store/settings.ts).

export type Language = "ru" | "en";
export type TranslationKey = keyof typeof ru;

const dictionaries: Record<Language, Record<TranslationKey, string>> = { ru, en };

/** Варианты для переключателя языка. Названия — в самих языках: тот, кто случайно сменил язык, должен найти свой. */
export const LANGUAGE_OPTIONS: readonly { value: Language; label: string }[] = [
  { value: "ru", label: "Русский" },
  { value: "en", label: "English" },
];

function detectLanguage(): Language {
  return navigator.language.toLowerCase().startsWith("ru") ? "ru" : "en";
}

/** Язык интерфейса для значения из настроек: `null` означает «по языку системы». */
export function resolveLanguage(setting: Language | null): Language {
  return setting ?? detectLanguage();
}

// Язык лежит в сторе (zustand): компоненты, взявшие перевод через useT(), перерисовываются при его смене.
// Стартовое значение — по языку системы; из настроек его применяет стор настроек.
export const useLanguageStore = create<{ language: Language }>(() => ({
  language: detectLanguage(),
}));

export function setLanguage(language: Language): void {
  useLanguageStore.setState({ language });
}

/** Перевод для текущего языка, без подписки на смену. В компонентах — только useT(). */
export function t(key: TranslationKey): string {
  const language = useLanguageStore.getState().language;
  return dictionaries[language][key] ?? dictionaries.en[key] ?? key;
}

/** Тот же t(), но компонент перерисовывается при смене языка. */
export function useT(): typeof t {
  useLanguageStore((state) => state.language);
  return t;
}

// <html lang> — для спеллчекера, подсказок ввода и скринридеров.
function syncDocumentLanguage(language: Language): void {
  document.documentElement.lang = language;
}

syncDocumentLanguage(useLanguageStore.getState().language);
useLanguageStore.subscribe((state) => syncDocumentLanguage(state.language));
