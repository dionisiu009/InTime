import type { ProjectSchedule } from './types';

function parseYmdToDays(ymd: string): number | null {
  const parts = ymd.trim().split('-');
  if (parts.length !== 3) return null;
  const y0 = Number(parts[0]);
  const m = Number(parts[1]);
  const d = Number(parts[2]);
  if (!Number.isInteger(y0) || !Number.isInteger(m) || !Number.isInteger(d)) return null;
  if (m < 1 || m > 12 || d < 1 || d > 31) return null;
  const y = y0 - (m <= 2 ? 1 : 0);
  const era = Math.floor((y >= 0 ? y : y - 399) / 400);
  const yoe = y - era * 400;
  const doy = Math.floor((153 * (m + (m > 2 ? -3 : 9)) + 2) / 5) + d - 1;
  const doe = yoe * 365 + Math.floor(yoe / 4) - Math.floor(yoe / 100) + doy;
  return era * 146097 + doe - 719468;
}

function dateToEpochDays(date: Date): number {
  return Math.floor(Date.UTC(date.getFullYear(), date.getMonth(), date.getDate()) / 86_400_000);
}

function remEuclid(a: number, n: number): number {
  return ((a % n) + n) % n;
}

export function getActiveProjectWindow(
  schedule: ProjectSchedule | null | undefined,
  date: Date = new Date(),
): { startMin: number; endMin: number } | null {
  if (!schedule) return null;
  const targetDay = dateToEpochDays(date);

  if (schedule.mode === 'weekly') {
    if (!schedule.weeks || schedule.weeks.length === 0) return null;
    const startDay = parseYmdToDays(schedule.startDate);
    if (startDay === null) return null;
    const targetMonday = targetDay - remEuclid(targetDay + 3, 7);
    const startMonday = startDay - remEuclid(startDay + 3, 7);
    const weekDiff = Math.floor((targetMonday - startMonday) / 7);
    const weekIdx = remEuclid(weekDiff, schedule.weeks.length);
    const week = schedule.weeks[weekIdx];
    if (!week) return null;
    const isoWeekday = remEuclid(targetDay + 3, 7) + 1;
    if (week.days.includes(isoWeekday) && week.endMin > week.startMin) {
      return {
        startMin: Math.min(1440, Math.max(0, week.startMin)),
        endMin: Math.min(1440, Math.max(0, week.endMin)),
      };
    }
    return null;
  }

  const period = schedule.workDays + schedule.offDays;
  if (schedule.workDays <= 0 || period <= 0 || schedule.endMin <= schedule.startMin) {
    return null;
  }
  const anchorDay = parseYmdToDays(schedule.anchorDate);
  if (anchorDay === null) return null;
  const phase = remEuclid(targetDay - anchorDay, period);
  if (phase < schedule.workDays) {
    return {
      startMin: Math.min(1440, Math.max(0, schedule.startMin)),
      endMin: Math.min(1440, Math.max(0, schedule.endMin)),
    };
  }
  return null;
}

export function todayYmd(date: Date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, '0');
  const d = String(date.getDate()).padStart(2, '0');
  return `${y}-${m}-${d}`;
}

export function minToHhMm(min: number): string {
  const clamped = Math.min(1440, Math.max(0, Math.round(min)));
  const h = Math.floor(clamped / 60);
  const m = clamped % 60;
  return `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}`;
}

export function hhMmToMin(val: string, fallback = 540): number {
  const [hs, ms] = val.split(':');
  const h = Number(hs);
  const m = Number(ms);
  if (!Number.isFinite(h) || !Number.isFinite(m)) return fallback;
  return Math.min(1440, Math.max(0, h * 60 + m));
}
