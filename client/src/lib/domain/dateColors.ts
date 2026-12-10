import { i18n } from '$lib/i18n/index.svelte';

export type DateZone = 'overdue' | 'today' | 'soon' | 'month' | 'year' | 'far';

export function getDateZone(tsSec: number | null | undefined, nowSec = Math.floor(Date.now() / 1000)): DateZone {
  if (!tsSec) return 'far';
  const nowDate = new Date(nowSec * 1000);
  const targetDate = new Date(tsSec * 1000);
  const endOfToday = new Date(nowDate.getFullYear(), nowDate.getMonth(), nowDate.getDate(), 23, 59, 59).getTime() / 1000;

  if (tsSec < nowSec) return 'overdue';
  if (tsSec <= endOfToday) return 'today';

  const diffDays = (targetDate.getTime() - nowDate.getTime()) / 86_400_000;
  if (diffDays <= 7) return 'soon';
  if (diffDays <= 30) return 'month';
  if (diffDays <= 360) return 'year';
  return 'far';
}

export function getDateZoneColorClass(zone: DateZone): string {
  switch (zone) {
    case 'overdue':
      return 'text-[#EF4444]';
    case 'today':
      return 'text-[#6BD968]';
    case 'soon':
      return 'text-[#FF7A00]';
    case 'month':
      return 'text-[#4B8BFF]';
    case 'year':
      return 'text-[#A78BFA]';
    case 'far':
      return 'text-[#8E8E93]';
  }
}

export function formatZoneDate(tsSec: number | null | undefined, withTime = false): { label: string; colorClass: string } {
  if (!tsSec) {
    return { label: '', colorClass: 'text-[#8E8E93]' };
  }
  const zone = getDateZone(tsSec);
  const colorClass = getDateZoneColorClass(zone);
  const d = new Date(tsSec * 1000);
  const now = new Date();
  const isSameDay =
    d.getFullYear() === now.getFullYear() &&
    d.getMonth() === now.getMonth() &&
    d.getDate() === now.getDate();

  const tomorrow = new Date(now);
  tomorrow.setDate(now.getDate() + 1);
  const isTomorrow =
    d.getFullYear() === tomorrow.getFullYear() &&
    d.getMonth() === tomorrow.getMonth() &&
    d.getDate() === tomorrow.getDate();

  const timeStr = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
  if (isSameDay) {
    return {
      label: withTime ? `${i18n.t('common.today')}, ${timeStr}` : i18n.t('common.today'),
      colorClass,
    };
  }
  if (isTomorrow) {
    return {
      label: withTime ? `${i18n.t('common.tomorrow')}, ${timeStr}` : i18n.t('common.tomorrow'),
      colorClass,
    };
  }
  if (zone === 'month') {
    return {
      label: `${i18n.formatDate(tsSec, withTime)} · ${i18n.formatRelativeDays(tsSec)}`,
      colorClass,
    };
  }
  return {
    label: i18n.formatDate(tsSec, withTime),
    colorClass,
  };
}

export function formatScheduledRange(
  startTs: number | null | undefined,
  endTs: number | null | undefined,
  isAllDay = false,
): { label: string; colorClass: string } {
  if (!startTs) {
    return { label: '', colorClass: 'text-[#8E8E93]' };
  }
  const base = formatZoneDate(startTs, !isAllDay);
  if (!isAllDay && endTs && endTs > startTs) {
    const startDt = new Date(startTs * 1000);
    const endDt = new Date(endTs * 1000);
    const sameDay =
      startDt.getFullYear() === endDt.getFullYear() &&
      startDt.getMonth() === endDt.getMonth() &&
      startDt.getDate() === endDt.getDate();
    if (sameDay) {
      const endTime = endDt.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
      return { label: `${base.label}–${endTime}`, colorClass: base.colorClass };
    }
    const endInfo = formatZoneDate(endTs, true);
    if (endInfo.label && endInfo.label !== base.label) {
      return { label: `${base.label} – ${endInfo.label}`, colorClass: base.colorClass };
    }
  }
  return base;
}

export function getPriorityTitleClass(priority: number): string {
  switch (priority) {
    case 3:
      return 'text-[#EF4444]';
    case 2:
      return 'text-[#FF7A00]';
    case 1:
      return 'text-[#4B8BFF]';
    default:
      return 'text-[#F5F5F5]';
  }
}
