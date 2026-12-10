import type { EnergyKind } from '$lib/domain/types';

export interface EnergyLevelMeta {
  kind: EnergyKind;
  k: number;
  sign: number;
  digit: number;
  color: string;
  labelKey: string;
}

export const ENERGY_LEVELS: EnergyLevelMeta[] = [
  { kind: 'lotus', k: 1, sign: 1, digit: 0, color: '#6BD968', labelKey: 'duration_modal.effort.lotus' },
  { kind: 'neutral', k: 0, sign: 0, digit: 0, color: '#F5F5F5', labelKey: 'duration_modal.effort.neutral' },
  { kind: 'bolt_1', k: 1, sign: -1, digit: 1, color: '#4B8BFF', labelKey: 'duration_modal.effort.bolt_1' },
  { kind: 'bolt_2', k: 2, sign: -1, digit: 2, color: '#FF7A00', labelKey: 'duration_modal.effort.bolt_2' },
  { kind: 'bolt_3', k: 3, sign: -1, digit: 3, color: '#EF4444', labelKey: 'duration_modal.effort.bolt_3' },
];

export function getEnergyMeta(kind: EnergyKind | null | undefined): EnergyLevelMeta {
  return ENERGY_LEVELS.find((l) => l.kind === kind) ?? ENERGY_LEVELS[1];
}

/**
 * Exact Section 9.2 energy/effort formula matching Rust `calculate_energy_delta`:
 * - Neutral (k = 0): 0
 * - Others: sign * max(1, round_half_up((D * k) / 30))
 */
export function calculateEnergy(
  durationMin: number,
  kind: EnergyKind | null | undefined,
): { magnitude: number; signed: number } {
  const meta = getEnergyMeta(kind);
  if (meta.k === 0) {
    return { magnitude: 0, signed: 0 };
  }
  const d = Math.max(0, Math.round(durationMin));
  const numerator = d * meta.k;
  const magnitude = Math.max(1, Math.floor((numerator + 15) / 30));
  return { magnitude, signed: meta.sign * magnitude };
}

export function formatEnergyDisplay(signed: number): string {
  if (signed > 0) return `+${signed}`;
  return String(Math.abs(signed));
}
