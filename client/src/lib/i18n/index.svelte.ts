import type { Locale, TranslationDict } from './types';

const SUPPORTED: readonly Locale[] = ['uk', 'en', 'ru'];
const FALLBACK_LOCALE: Locale = 'uk';

const loaders: Record<Locale, () => Promise<{ default: TranslationDict }>> = {
  uk: () => import('./messages/uk.json'),
  en: () => import('./messages/en.json'),
  ru: () => import('./messages/ru.json'),
};

const BUNDLED_INTL: Record<Locale, string> = {
  uk: 'uk-UA',
  en: 'en-US',
  ru: 'ru-RU',
};

class I18nStore {
  locale = $state<Locale>(FALLBACK_LOCALE);
  private dict = $state<TranslationDict>({});
  ready = $state(false);

  normalize(raw: string | null | undefined): Locale {
    if (!raw) return FALLBACK_LOCALE;
    const prefix = raw.toLowerCase().slice(0, 2) as Locale;
    return SUPPORTED.includes(prefix) ? prefix : FALLBACK_LOCALE;
  }

  async setLocale(next: string | Locale): Promise<void> {
    const target = this.normalize(next);
    const mod = await loaders[target]();
    // Replace object reference so unused dictionary is freed from RAM
    this.dict = mod.default;
    this.locale = target;
    this.ready = true;
    if (typeof document !== 'undefined') {
      document.documentElement.lang = target;
    }
  }

  t(key: string, params?: Record<string, string | number>): string {
    let text = this.dict[key] ?? key;
    if (params) {
      for (const [k, v] of Object.entries(params)) {
        text = text.replaceAll(`{${k}}`, String(v));
      }
    }
    return text;
  }

  formatCurrency(amount: number, currency = 'UAH'): string {
    try {
      return new Intl.NumberFormat(BUNDLED_INTL[this.locale], {
        style: 'currency',
        currency,
        maximumFractionDigits: amount % 1 === 0 ? 0 : 2,
      }).format(amount);
    } catch {
      return `${amount.toFixed(0)} ${currency}`;
    }
  }

  formatDate(tsSec: number, withTime = false): string {
    const date = new Date(tsSec * 1000);
    const opts: Intl.DateTimeFormatOptions = withTime
      ? { day: 'numeric', month: 'short', hour: '2-digit', minute: '2-digit' }
      : { day: 'numeric', month: 'short' };
    return new Intl.DateTimeFormat(BUNDLED_INTL[this.locale], opts).format(date);
  }

  formatRelativeDays(tsSec: number): string {
    const diffDays = Math.round((tsSec * 1000 - Date.now()) / 86_400_000);
    try {
      const rtf = new Intl.RelativeTimeFormat(BUNDLED_INTL[this.locale], { numeric: 'auto' });
      return rtf.format(diffDays, 'day');
    } catch {
      return `${diffDays}d`;
    }
  }

  weekDayLabels(): string[] {
    // Monday..Sunday short labels using Intl.DateTimeFormat
    const baseMonday = new Date(Date.UTC(2024, 0, 1)); // 2024-01-01 is Monday
    const fmt = new Intl.DateTimeFormat(BUNDLED_INTL[this.locale], { weekday: 'short', timeZone: 'UTC' });
    return Array.from({ length: 7 }, (_, i) => {
      const d = new Date(baseMonday.getTime() + i * 86_400_000);
      return fmt.format(d).slice(0, 2);
    });
  }
}

export const i18n = new I18nStore();
export type { Locale };
