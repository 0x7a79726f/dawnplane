import { createI18n } from "vue-i18n";
import en from "@/locales/en.json";

export type Translate = (
    key: string,
    params?: Record<string, unknown>,
) => string;

export const i18n = createI18n({
    legacy: false,
    locale: "en",
    fallbackLocale: "en",
    messages: { en },
});
