import type { ObjectCardDto } from './types';

export function extractPlainText(raw: string | null | undefined): string {
  if (!raw) return '';
  return raw
    .replace(/<br\s*\/?>/gi, ' ')
    .replace(/<\/(p|div|li|h[1-6]|blockquote|pre)>/gi, ' ')
    .replace(/<[^>]+>/g, '')
    .replace(/&nbsp;/gi, ' ')
    .replace(/&amp;/gi, '&')
    .replace(/&lt;/gi, '<')
    .replace(/&gt;/gi, '>')
    .replace(/&quot;/gi, '"')
    .replace(/\s+/g, ' ')
    .trim();
}

export function extractWikiLinkTokens(rawText: string | null | undefined): string[] {
  const text = extractPlainText(rawText);
  if (!text) return [];
  const out: string[] = [];
  const re = /\[\[([^\[\]\n]{1,140})\]\]/g;
  let m: RegExpExecArray | null;
  while ((m = re.exec(text)) !== null) {
    const label = m[1].trim();
    if (label) out.push(label);
  }
  return out;
}

export function parseWikiLinkMentions(
  rawText: string | null | undefined,
  allObjects: ObjectCardDto[],
  selfId: string,
): Map<string, number> {
  const counts = new Map<string, number>();
  const tokens = extractWikiLinkTokens(rawText);
  if (tokens.length === 0) return counts;

  const byTitle = new Map<string, string>();
  const byId = new Set<string>();
  for (const obj of allObjects) {
    if (obj.id === selfId) continue;
    byId.add(obj.id);
    const key = obj.title.trim().toLowerCase();
    if (key && !byTitle.has(key)) {
      byTitle.set(key, obj.id);
    }
  }

  for (const token of tokens) {
    const targetId = byId.has(token) ? token : byTitle.get(token.toLowerCase());
    if (targetId && targetId !== selfId) {
      counts.set(targetId, (counts.get(targetId) ?? 0) + 1);
    }
  }
  return counts;
}

export function countMentionsOfTarget(
  sourceText: string | null | undefined,
  targetObj: Pick<ObjectCardDto, 'id' | 'title'>,
): number {
  const tokens = extractWikiLinkTokens(sourceText);
  if (tokens.length === 0) return 0;
  const targetTitle = targetObj.title.trim().toLowerCase();
  let count = 0;
  for (const tok of tokens) {
    if (tok === targetObj.id || (targetTitle && tok.toLowerCase() === targetTitle)) {
      count += 1;
    }
  }
  return count;
}

export function deriveDisplayTitle(
  obj: Pick<ObjectCardDto, 'title' | 'description'>,
  fallbackTypeLabel: string,
  maxWords = 4,
): string {
  const cleanTitle = (obj.title || '').trim();
  if (cleanTitle) return cleanTitle;
  const plain = extractPlainText(obj.description);
  if (plain) {
    const words = plain.split(/\s+/).filter(Boolean).slice(0, maxWords);
    if (words.length > 0) {
      return words.join(' ');
    }
  }
  return fallbackTypeLabel;
}
