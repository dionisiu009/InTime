import type { AppErrorCode, UnscheduledCode } from '$lib/domain/types';

export type Locale = 'uk' | 'en' | 'ru';

export type TranslationDict = Record<string, string>;

export type AppErrorPayload = {
  code: AppErrorCode;
  details?: string | null;
};

export type UnscheduledReasonCode = UnscheduledCode;
