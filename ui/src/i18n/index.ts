import { createContext, createElement, useContext, type ReactNode } from "react";
import { id } from "./id";
import { en } from "./en";

/** Same nested shape as `id`, with every leaf a string. */
type Widen<T> = { [K in keyof T]: T[K] extends string ? string : Widen<T[K]> };
export type Messages = Widen<typeof id>;
export type Locale = "id" | "en";

/** Dotted paths to every string leaf, e.g. "session.myLang". */
type Leaves<T, P extends string = ""> = {
  [K in keyof T & string]: T[K] extends string ? `${P}${K}` : Leaves<T[K], `${P}${K}.`>;
}[keyof T & string];
export type MessageKey = Leaves<Messages>;

export const MESSAGES: Record<Locale, Messages> = { id, en };

export function resolveLocale(setting: string | undefined, systemLanguage: string): Locale {
  if (setting === "id" || setting === "en") return setting;
  return systemLanguage.toLowerCase().startsWith("id") ? "id" : "en";
}

/** Look up `key` and fill `{name}` placeholders from `vars`. */
export function translate(locale: Locale, key: MessageKey, vars?: Record<string, string | number>): string {
  let node: unknown = MESSAGES[locale];
  for (const part of key.split(".")) node = (node as Record<string, unknown> | undefined)?.[part];
  const text = typeof node === "string" ? node : key;
  if (!vars) return text;
  return text.replace(/\{(\w+)\}/g, (m, name: string) => (name in vars ? String(vars[name]) : m));
}

export type T = (key: MessageKey, vars?: Record<string, string | number>) => string;

interface I18n {
  locale: Locale;
  t: T;
}

const Ctx = createContext<I18n>({ locale: "en", t: (k, v) => translate("en", k, v) });

export function I18nProvider({ locale, children }: { locale: Locale; children: ReactNode }) {
  const value: I18n = { locale, t: (k, v) => translate(locale, k, v) };
  return createElement(Ctx.Provider, { value }, children);
}

export const useI18n = () => useContext(Ctx);
