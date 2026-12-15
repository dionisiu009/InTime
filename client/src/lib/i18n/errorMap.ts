import type { AppErrorCode, UnscheduledCode } from '$lib/domain/types';

const ERROR_KEYS: Record<AppErrorCode, string> = {
  NotFound: 'error.not_found',
  ValidationFailed: 'error.validation_failed',
  DatabaseError: 'error.database_error',
  FileNotFound: 'error.file_not_found',
  DeadlineConflict: 'error.deadline_conflict',
  InsufficientTime: 'error.insufficient_time',
  InsufficientEnergy: 'error.insufficient_energy',
  InvalidOperation: 'error.invalid_operation',
  IoError: 'error.io_error',
  SerializationError: 'error.serialization_error',
  LockPoisoned: 'error.lock_poisoned',
};

const UNSCHEDULED_KEYS: Record<UnscheduledCode, string> = {
  InsufficientTime: 'scheduler.reason.insufficient_time',
  InsufficientEnergy: 'scheduler.reason.insufficient_energy',
  DeadlineConflict: 'scheduler.reason.deadline_conflict',
  InsufficientBudget: 'scheduler.reason.insufficient_budget',
  DeepWorkLimit: 'scheduler.reason.deep_work_limit',
};

export function mapErrorToI18nKey(err: unknown): string {
  if (typeof err === 'object' && err !== null && 'code' in err) {
    const code = (err as { code: AppErrorCode }).code;
    if (code in ERROR_KEYS) {
      return ERROR_KEYS[code];
    }
  }
  return 'error.unknown';
}

export function mapUnscheduledToI18nKey(code: UnscheduledCode): string {
  return UNSCHEDULED_KEYS[code] ?? 'scheduler.reason.insufficient_time';
}
