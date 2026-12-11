import type { ObjectCardDto } from '$lib/domain/types';
import { extractPlainText } from '$lib/domain/wikiLinks';
import { getFileStreamUrl, ipc, isTauriRuntime } from './ipc';

export const GEMINI_EMBEDDING_2_MODEL = 'gemini-embedding-2-preview';
const CLIENT_ID_STORAGE_KEY = 'intime.syncClientId.v1';

export interface ServerEmbeddingStatus {
  online: boolean;
  model: string;
  debounceSeconds: number;
  keyCount: number;
  healthyKeyCount: number;
  totalObjects: number;
  embeddedCount: number;
  pendingCount: number;
  readyNowCount: number;
  nextEligibleInSec: number | null;
  serverTime: number;
}

interface SyncObjectPayload {
  objectId: string;
  objectType: string;
  projectId: string;
  title: string;
  description: string;
  tags: string[];
  metadataJson: string;
  attachmentMime: string | null;
  attachmentBase64: string | null;
  contentHash: string;
  deleted: boolean;
}

interface ServerEmbeddingRow {
  objectId: string;
  model: string;
  vector: number[];
  contentHash: string;
  embeddedAt: number;
}

export function getOrCreateClientId(): string {
  if (typeof localStorage === 'undefined') return 'client-desktop';
  const existing = localStorage.getItem(CLIENT_ID_STORAGE_KEY);
  if (existing) return existing;
  const generated =
    typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function'
      ? crypto.randomUUID()
      : `client-${Math.random().toString(36).slice(2, 11)}`;
  try {
    localStorage.setItem(CLIENT_ID_STORAGE_KEY, generated);
  } catch {
    // Ignore storage restriction
  }
  return generated;
}

function normalizeServerUrl(url?: string): string {
  const clean = (url ?? '').trim().replace(/\/+$/, '');
  return clean || 'http://127.0.0.1:8787';
}

function fnvHashStr(str: string): string {
  let h = 2166136261;
  for (let i = 0; i < str.length; i++) {
    h ^= str.charCodeAt(i);
    h = Math.imul(h, 16777619);
  }
  return (h >>> 0).toString(16);
}

export function computeObjectContentHash(obj: ObjectCardDto): string {
  const tags = obj.tags.map((t) => t.name).join(',');
  const plain = extractPlainText(obj.description);
  const ext = typeof obj.metadata?.ext === 'string' ? obj.metadata.ext : '';
  return fnvHashStr(
    `${GEMINI_EMBEDDING_2_MODEL}|${obj.type}|${obj.title}|${plain}|${tags}|${obj.fileId ?? ''}|${ext}`,
  );
}

function arrayBufferToBase64(buf: ArrayBuffer): string {
  const bytes = new Uint8Array(buf);
  const chunk = 0x8000;
  let binary = '';
  for (let i = 0; i < bytes.length; i += chunk) {
    binary += String.fromCharCode(...bytes.subarray(i, i + chunk));
  }
  return btoa(binary);
}

async function readAttachmentIfSmall(
  obj: ObjectCardDto,
): Promise<{ mime: string | null; base64: string | null }> {
  if (!obj.fileId || obj.fileMissing || !isTauriRuntime()) {
    return { mime: null, base64: null };
  }
  const ext = typeof obj.metadata?.ext === 'string' ? obj.metadata.ext.toLowerCase() : '';
  const mime =
    ext === 'png'
      ? 'image/png'
      : ext === 'jpg' || ext === 'jpeg'
        ? 'image/jpeg'
        : ext === 'webp'
          ? 'image/webp'
          : ext === 'pdf'
            ? 'application/pdf'
            : null;
  if (!mime) return { mime: null, base64: null };

  try {
    const resp = await fetch(getFileStreamUrl(obj.fileId));
    if (!resp.ok) return { mime: null, base64: null };
    const buf = await resp.arrayBuffer();
    if (buf.byteLength > 0 && buf.byteLength <= 4 * 1024 * 1024) {
      return { mime, base64: arrayBufferToBase64(buf) };
    }
  } catch {
    // Ignore local file read issues; text content still syncs
  }
  return { mime: null, base64: null };
}

async function buildSyncPayload(obj: ObjectCardDto): Promise<SyncObjectPayload> {
  const plain = extractPlainText(obj.description);
  const { mime, base64 } = await readAttachmentIfSmall(obj);
  return {
    objectId: obj.id,
    objectType: obj.type,
    projectId: obj.projectId || 'inbox',
    title: obj.title,
    description: plain,
    tags: obj.tags.map((t) => t.name),
    metadataJson: JSON.stringify(obj.metadata ?? {}),
    attachmentMime: mime,
    attachmentBase64: base64,
    contentHash: computeObjectContentHash(obj),
    deleted: false,
  };
}

export async function pushObjectsToServer(
  serverUrl: string | undefined,
  spaceId: string,
  objects: ObjectCardDto[],
  apiKeys: string[] = [],
  deletedIds: string[] = [],
): Promise<{ online: boolean; updated: number; unchanged: number; pendingEmbeddings: number }> {
  const baseUrl = normalizeServerUrl(serverUrl);
  const clientId = getOrCreateClientId();
  const payloads = await Promise.all(objects.map((o) => buildSyncPayload(o)));

  for (const delId of deletedIds) {
    payloads.push({
      objectId: delId,
      objectType: 'task',
      projectId: 'inbox',
      title: '',
      description: '',
      tags: [],
      metadataJson: '{}',
      attachmentMime: null,
      attachmentBase64: null,
      contentHash: 'deleted',
      deleted: true,
    });
  }

  try {
    const resp = await fetch(`${baseUrl}/api/v1/sync/objects`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        spaceId: spaceId || 'default',
        clientId,
        objects: payloads,
        apiKeys: apiKeys.map((k) => k.trim()).filter(Boolean),
      }),
    });
    if (!resp.ok) {
      return { online: false, updated: 0, unchanged: 0, pendingEmbeddings: 0 };
    }
    const data = (await resp.json()) as {
      updated?: number;
      unchanged?: number;
      pendingEmbeddings?: number;
    };
    return {
      online: true,
      updated: data.updated ?? 0,
      unchanged: data.unchanged ?? 0,
      pendingEmbeddings: data.pendingEmbeddings ?? 0,
    };
  } catch {
    return { online: false, updated: 0, unchanged: 0, pendingEmbeddings: 0 };
  }
}

async function applyEmbeddingsLocally(embeddings: ServerEmbeddingRow[]): Promise<number> {
  if (!isTauriRuntime() || embeddings.length === 0) return 0;

  const existing = await ipc.listEmbeddedHashes();
  const toUpsert: {
    objectId: string;
    model: string;
    vector: number[];
    contentHash: string;
  }[] = [];

  for (const item of embeddings) {
    if (item.model !== GEMINI_EMBEDDING_2_MODEL || !Array.isArray(item.vector) || item.vector.length === 0) {
      continue;
    }
    const prev = existing[item.objectId];
    if (prev && prev[0] === GEMINI_EMBEDDING_2_MODEL && prev[1] === item.contentHash) {
      continue;
    }
    toUpsert.push({
      objectId: item.objectId,
      model: GEMINI_EMBEDDING_2_MODEL,
      vector: item.vector,
      contentHash: item.contentHash,
    });
  }

  if (toUpsert.length === 0) return 0;
  return await ipc.upsertObjectEmbeddingsBatch(toUpsert);
}

export async function pullEmbeddingsFromServer(
  serverUrl: string | undefined,
  spaceId: string,
): Promise<{ online: boolean; pulled: number; totalFromServer: number }> {
  const baseUrl = normalizeServerUrl(serverUrl);
  try {
    const url = `${baseUrl}/api/v1/sync/embeddings?space_id=${encodeURIComponent(spaceId || 'default')}`;
    const resp = await fetch(url);
    if (!resp.ok) {
      return { online: false, pulled: 0, totalFromServer: 0 };
    }
    const data = (await resp.json()) as { embeddings?: ServerEmbeddingRow[] };
    const rows = Array.isArray(data.embeddings) ? data.embeddings : [];
    const pulled = await applyEmbeddingsLocally(rows);
    return { online: true, pulled, totalFromServer: rows.length };
  } catch {
    return { online: false, pulled: 0, totalFromServer: 0 };
  }
}

export async function syncWorkspaceWithServer(
  serverUrl: string | undefined,
  spaceId: string,
  objects: ObjectCardDto[],
  apiKeys: string[] = [],
  deletedIds: string[] = [],
): Promise<{ online: boolean; pushed: number; pulled: number; pendingEmbeddings: number }> {
  const pushRes = await pushObjectsToServer(serverUrl, spaceId, objects, apiKeys, deletedIds);
  if (!pushRes.online) {
    return { online: false, pushed: 0, pulled: 0, pendingEmbeddings: 0 };
  }
  const pullRes = await pullEmbeddingsFromServer(serverUrl, spaceId);
  return {
    online: pullRes.online,
    pushed: pushRes.updated,
    pulled: pullRes.pulled,
    pendingEmbeddings: pushRes.pendingEmbeddings,
  };
}

export async function triggerServerEmbeddingsNow(
  serverUrl: string | undefined,
  spaceId: string,
  objects: ObjectCardDto[],
  apiKeys: string[] = [],
): Promise<{
  online: boolean;
  processed: number;
  failed: number;
  pulled: number;
  remainingPending: number;
  lastError: string | null;
}> {
  const baseUrl = normalizeServerUrl(serverUrl);
  const pushRes = await pushObjectsToServer(serverUrl, spaceId, objects, apiKeys);
  if (!pushRes.online) {
    return {
      online: false,
      processed: 0,
      failed: 0,
      pulled: 0,
      remainingPending: 0,
      lastError: null,
    };
  }

  try {
    const resp = await fetch(`${baseUrl}/api/v1/embeddings/process-now`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        spaceId: spaceId || 'default',
        ignoreDebounce: true,
        limit: 100,
      }),
    });
    if (!resp.ok) {
      return {
        online: false,
        processed: 0,
        failed: 0,
        pulled: 0,
        remainingPending: pushRes.pendingEmbeddings,
        lastError: `HTTP ${resp.status}`,
      };
    }
    const data = (await resp.json()) as {
      processed?: number;
      failed?: number;
      remainingPending?: number;
      lastError?: string | null;
      embeddings?: ServerEmbeddingRow[];
    };
    const rows = Array.isArray(data.embeddings) ? data.embeddings : [];
    const pulled = await applyEmbeddingsLocally(rows);
    return {
      online: true,
      processed: data.processed ?? 0,
      failed: data.failed ?? 0,
      pulled,
      remainingPending: data.remainingPending ?? 0,
      lastError: data.lastError ?? null,
    };
  } catch (err) {
    return {
      online: false,
      processed: 0,
      failed: 0,
      pulled: 0,
      remainingPending: pushRes.pendingEmbeddings,
      lastError: err instanceof Error ? err.message : String(err),
    };
  }
}

export async function fetchServerEmbeddingStatus(
  serverUrl: string | undefined,
  spaceId: string,
): Promise<ServerEmbeddingStatus> {
  const baseUrl = normalizeServerUrl(serverUrl);
  try {
    const resp = await fetch(
      `${baseUrl}/api/v1/embeddings/status?space_id=${encodeURIComponent(spaceId || 'default')}`,
    );
    if (!resp.ok) {
      return {
        online: false,
        model: GEMINI_EMBEDDING_2_MODEL,
        debounceSeconds: 3600,
        keyCount: 0,
        healthyKeyCount: 0,
        totalObjects: 0,
        embeddedCount: 0,
        pendingCount: 0,
        readyNowCount: 0,
        nextEligibleInSec: null,
        serverTime: 0,
      };
    }
    const data = (await resp.json()) as Partial<ServerEmbeddingStatus>;
    return {
      online: Boolean(data.online ?? true),
      model: data.model ?? GEMINI_EMBEDDING_2_MODEL,
      debounceSeconds: data.debounceSeconds ?? 3600,
      keyCount: data.keyCount ?? 0,
      healthyKeyCount: data.healthyKeyCount ?? 0,
      totalObjects: data.totalObjects ?? 0,
      embeddedCount: data.embeddedCount ?? 0,
      pendingCount: data.pendingCount ?? 0,
      readyNowCount: data.readyNowCount ?? 0,
      nextEligibleInSec: data.nextEligibleInSec ?? null,
      serverTime: data.serverTime ?? 0,
    };
  } catch {
    return {
      online: false,
      model: GEMINI_EMBEDDING_2_MODEL,
      debounceSeconds: 3600,
      keyCount: 0,
      healthyKeyCount: 0,
      totalObjects: 0,
      embeddedCount: 0,
      pendingCount: 0,
      readyNowCount: 0,
      nextEligibleInSec: null,
      serverTime: 0,
    };
  }
}
