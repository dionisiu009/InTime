export interface TimezoneEntry {
  id: string;
  city: string;
  offsetLabel: string;
  offsetMinutes: number;
  searchBlob: string;
}

const FALLBACK_TIMEZONES = [
  'Europe/Kyiv',
  'UTC',
  'Africa/Abidjan',
  'Africa/Accra',
  'Africa/Addis_Ababa',
  'Africa/Algiers',
  'Africa/Cairo',
  'Africa/Johannesburg',
  'Africa/Nairobi',
  'America/Chicago',
  'America/Denver',
  'America/Los_Angeles',
  'America/New_York',
  'America/Sao_Paulo',
  'America/Toronto',
  'Asia/Almaty',
  'Asia/Dubai',
  'Asia/Hong_Kong',
  'Asia/Jerusalem',
  'Asia/Seoul',
  'Asia/Shanghai',
  'Asia/Singapore',
  'Asia/Tbilisi',
  'Asia/Tokyo',
  'Australia/Sydney',
  'Europe/Amsterdam',
  'Europe/Berlin',
  'Europe/Bucharest',
  'Europe/Istanbul',
  'Europe/London',
  'Europe/Madrid',
  'Europe/Paris',
  'Europe/Prague',
  'Europe/Rome',
  'Europe/Vienna',
  'Europe/Warsaw',
];

const LOCALIZED_CITIES: Record<string, Record<string, string>> = {
  'Europe/Kyiv': { uk: 'Київ', ru: 'Киев', en: 'Kyiv' },
  'Europe/Kiev': { uk: 'Київ', ru: 'Киев', en: 'Kyiv' },
  UTC: { uk: 'Всесвітній координований час', ru: 'Всемирное координированное время', en: 'Coordinated Universal Time' },
  Universal: { uk: 'Всесвітній координований час', ru: 'Всемирное координированное время', en: 'Coordinated Universal Time' },
  'Africa/Abidjan': { uk: 'Абіджан', ru: 'Абиджан', en: 'Abidjan' },
  'Africa/Accra': { uk: 'Аккра', ru: 'Аккра', en: 'Accra' },
  'Africa/Addis_Ababa': { uk: 'Аддис-Абеба', ru: 'Аддис-Абеба', en: 'Addis Ababa' },
  'Africa/Algiers': { uk: 'Алжир', ru: 'Алжир', en: 'Algiers' },
  'Africa/Cairo': { uk: 'Каїр', ru: 'Каир', en: 'Cairo' },
  'Europe/Warsaw': { uk: 'Варшава', ru: 'Варшава', en: 'Warsaw' },
  'Europe/Berlin': { uk: 'Берлін', ru: 'Берлин', en: 'Berlin' },
  'Europe/London': { uk: 'Лондон', ru: 'Лондон', en: 'London' },
  'Europe/Paris': { uk: 'Париж', ru: 'Париж', en: 'Paris' },
  'Europe/Prague': { uk: 'Прага', ru: 'Прага', en: 'Prague' },
  'Europe/Vienna': { uk: 'Відень', ru: 'Вена', en: 'Vienna' },
  'Europe/Istanbul': { uk: 'Стамбул', ru: 'Стамбул', en: 'Istanbul' },
  'America/New_York': { uk: 'Нью-Йорк', ru: 'Нью-Йорк', en: 'New York' },
  'America/Los_Angeles': { uk: 'Лос-Анджелес', ru: 'Лос-Анджелес', en: 'Los Angeles' },
  'Asia/Tokyo': { uk: 'Токіо', ru: 'Токио', en: 'Tokyo' },
  'Asia/Dubai': { uk: 'Дубай', ru: 'Дубай', en: 'Dubai' },
  'Asia/Tbilisi': { uk: 'Тбілісі', ru: 'Тбилиси', en: 'Tbilisi' },
  'Asia/Almaty': { uk: 'Алмати', ru: 'Алматы', en: 'Almaty' },
};

function getSupportedZoneIds(): string[] {
  try {
    const intlAny = Intl as unknown as { supportedValuesOf?: (key: string) => string[] };
    if (typeof intlAny.supportedValuesOf === 'function') {
      const list = intlAny.supportedValuesOf('timeZone');
      if (Array.isArray(list) && list.length > 0) {
        return ['Europe/Kyiv', 'UTC', ...list.filter((z) => z !== 'Europe/Kyiv' && z !== 'Europe/Kiev' && z !== 'UTC')];
      }
    }
  } catch {
    // Fallback below
  }
  return FALLBACK_TIMEZONES;
}

function parseOffsetMinutes(gmtText: string): { label: string; minutes: number } {
  if (gmtText === 'GMT' || gmtText === 'UTC') {
    return { label: 'GMT+0', minutes: 0 };
  }
  const m = gmtText.match(/GMT([+-])(\d{1,2})(?::?(\d{2}))?/i);
  if (!m) {
    return { label: 'GMT+0', minutes: 0 };
  }
  const sign = m[1] === '-' ? -1 : 1;
  const hh = Number(m[2]);
  const mm = Number(m[3] || 0);
  const label = mm > 0 ? `GMT${m[1]}${hh}:${String(mm).padStart(2, '0')}` : `GMT${m[1]}${hh}`;
  return { label, minutes: sign * (hh * 60 + mm) };
}

function computeZoneEntry(id: string, locale: string): TimezoneEntry {
  let gmt = 'GMT+0';
  try {
    const parts = new Intl.DateTimeFormat('en-US', {
      timeZone: id,
      timeZoneName: 'shortOffset',
    }).formatToParts(new Date());
    gmt = parts.find((p) => p.type === 'timeZoneName')?.value ?? 'GMT+0';
  } catch {
    gmt = 'GMT+0';
  }
  const { label, minutes } = parseOffsetMinutes(gmt);

  const loc = locale.slice(0, 2);
  const mappedCity =
    LOCALIZED_CITIES[id]?.[loc] ??
    LOCALIZED_CITIES[id]?.en ??
    (id.includes('/') ? id.split('/').slice(-1)[0].replaceAll('_', ' ') : id);

  const ukCity = LOCALIZED_CITIES[id]?.uk ?? '';
  const ruCity = LOCALIZED_CITIES[id]?.ru ?? '';
  const enCity = LOCALIZED_CITIES[id]?.en ?? '';

  const offsetShort = label.replace(/^GMT/i, '');
  const searchBlob = `${mappedCity} ${ukCity} ${ruCity} ${enCity} ${id} ${label} ${offsetShort}`.toLowerCase();

  return {
    id,
    city: mappedCity,
    offsetLabel: label,
    offsetMinutes: minutes,
    searchBlob,
  };
}

const cacheByLocale = new Map<string, TimezoneEntry[]>();

export function getAllTimezones(locale: string): TimezoneEntry[] {
  const key = locale.slice(0, 2) || 'uk';
  const cached = cacheByLocale.get(key);
  if (cached) return cached;
  const ids = getSupportedZoneIds();
  const entries = ids.map((id) => computeZoneEntry(id, key));
  cacheByLocale.set(key, entries);
  return entries;
}

export function formatTimezoneSummary(tzId: string, locale: string): string {
  const entry = getAllTimezones(locale).find((t) => t.id === tzId) ?? computeZoneEntry(tzId, locale);
  if (entry.id === 'UTC' || entry.id === 'Universal') {
    return `UTC, ${entry.offsetLabel}`;
  }
  return `${entry.city}, ${entry.offsetLabel}`;
}

export function searchTimezones(query: string, locale: string, limit = 80): TimezoneEntry[] {
  const list = getAllTimezones(locale);
  const q = query.trim().toLowerCase();
  if (!q) return list.slice(0, limit);
  return list.filter((entry) => entry.searchBlob.includes(q)).slice(0, limit);
}
