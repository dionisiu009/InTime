<script lang="ts">
  import { onDestroy, onMount } from 'svelte';
  import { Editor, Extension } from '@tiptap/core';
  import { Plugin, PluginKey } from '@tiptap/pm/state';
  import { Decoration, DecorationSet } from '@tiptap/pm/view';
  import StarterKit from '@tiptap/starter-kit';
  import type { ObjectCardDto } from '$lib/domain/types';
  import { deriveDisplayTitle } from '$lib/domain/wikiLinks';
  import { i18n } from '$lib/i18n/index.svelte';
  import { getDefaultTypeColor, UI_ICONS } from '$lib/infrastructure/icons';
  import AppIcon from '$lib/presentation/common/AppIcon.svelte';

  interface Props {
    value: string;
    selfId: string;
    allObjects: ObjectCardDto[];
    placeholder?: string;
    onChange: (html: string) => void;
    onBlur?: (html: string) => void;
    onOpenLinkedObject: (objectId: string) => void;
  }

  let {
    value,
    selfId,
    allObjects,
    placeholder = '',
    onChange,
    onBlur,
    onOpenLinkedObject,
  }: Props = $props();

  let editorHostEl: HTMLDivElement | undefined = $state();
  let editor: Editor | null = $state(null);
  let lastSyncedValue = '';
  let activeMarksTick = $state(0);

  // Live `[[` autocomplete state
  let mentionRange = $state<{ from: number; to: number; query: string } | null>(null);
  let mentionIndex = $state(0);

  // Cursor-inside `[[Title]]` quick-jump state
  let activeWikiTarget = $state<ObjectCardDto | null>(null);

  const mentionCandidates = $derived.by(() => {
    if (!mentionRange) return [];
    const q = mentionRange.query.trim().toLowerCase();
    return allObjects
      .filter((o) => {
        if (o.id === selfId) return false;
        if (!q) return true;
        return o.title.toLowerCase().includes(q) || o.description.toLowerCase().includes(q);
      })
      .slice(0, 7);
  });

  function escapeHtml(text: string): string {
    return text
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;');
  }

  function normalizeInitialContent(raw: string): string {
    const trimmed = raw.trim();
    if (!trimmed) return '';
    if (trimmed.startsWith('<')) return raw;
    return trimmed
      .split(/\n{2,}/)
      .map((para) => `<p>${escapeHtml(para).replace(/\n/g, '<br>')}</p>`)
      .join('');
  }

  function findObjectByToken(token: string): ObjectCardDto | null {
    const clean = token.trim();
    if (!clean) return null;
    const lower = clean.toLowerCase();
    return (
      allObjects.find((o) => o.id !== selfId && (o.id === clean || o.title.trim().toLowerCase() === lower)) ??
      null
    );
  }

  function buildWikiDecorations(doc: any): DecorationSet {
    const decos: Decoration[] = [];
    const re = /\[\[([^\[\]\n]{1,140})\]\]/g;
    doc.descendants((node: any, pos: number) => {
      if (!node.isText || !node.text) return;
      re.lastIndex = 0;
      let match: RegExpExecArray | null;
      while ((match = re.exec(node.text)) !== null) {
        const from = pos + match.index;
        const to = from + match[0].length;
        decos.push(
          Decoration.inline(from, to, {
            class: 'wiki-link-token',
            'data-wiki-target': match[1].trim(),
          }),
        );
      }
    });
    return DecorationSet.create(doc, decos);
  }

  function updateCursorContexts(ed: Editor): void {
    const { from, empty } = ed.state.selection;
    if (!empty) {
      mentionRange = null;
      activeWikiTarget = null;
      return;
    }

    const resolvedFrom = ed.state.doc.resolve(from);
    const parentText = resolvedFrom.parent.textBetween(0, resolvedFrom.parentOffset, undefined, '\ufffc');
    const blockStart = from - resolvedFrom.parentOffset;

    // 1. Check if typing an open `[[query`
    const openMatch = /\[\[([^\[\]\n]*)$/.exec(parentText);
    if (openMatch && !openMatch[1].includes(']]')) {
      mentionRange = {
        from: blockStart + openMatch.index,
        to: from,
        query: openMatch[1],
      };
      mentionIndex = 0;
    } else {
      mentionRange = null;
    }

    // 2. Check if cursor is inside a completed `[[Title]]` token for quick-open
    const fullText = resolvedFrom.parent.textContent;
    const offset = resolvedFrom.parentOffset;
    const re = /\[\[([^\[\]\n]{1,140})\]\]/g;
    let found: ObjectCardDto | null = null;
    let m: RegExpExecArray | null;
    while ((m = re.exec(fullText)) !== null) {
      if (offset >= m.index && offset <= m.index + m[0].length) {
        found = findObjectByToken(m[1]);
        break;
      }
    }
    activeWikiTarget = found;
  }

  function insertWikiObject(obj: ObjectCardDto): void {
    if (!editor) return;
    const title = (obj.title || '').trim() || deriveDisplayTitle(obj, i18n.t(`type.${obj.type}`));
    const token = `[[${title}]] `;
    if (mentionRange) {
      editor
        .chain()
        .focus()
        .insertContentAt({ from: mentionRange.from, to: mentionRange.to }, token)
        .run();
    } else {
      editor.chain().focus().insertContent(token).run();
    }
    mentionRange = null;
  }

  function triggerLinkPopup(): void {
    if (!editor) return;
    editor.chain().focus().insertContent('[[').run();
  }

  const WikiLinkExtension = Extension.create({
    name: 'wikiLinkHighlight',
    addProseMirrorPlugins() {
      const key = new PluginKey('wikiLinkHighlight');
      return [
        new Plugin({
          key,
          state: {
            init(_, state) {
              return buildWikiDecorations(state.doc);
            },
            apply(tr, oldSet) {
              if (!tr.docChanged) return oldSet.map(tr.mapping, tr.doc);
              return buildWikiDecorations(tr.doc);
            },
          },
          props: {
            decorations(state) {
              return key.getState(state);
            },
            handleClick(_view, _pos, event) {
              const targetEl = (event.target as HTMLElement | null)?.closest('[data-wiki-target]') as HTMLElement | null;
              if (!targetEl) return false;
              if (event.ctrlKey || event.metaKey) {
                const token = targetEl.getAttribute('data-wiki-target') ?? '';
                const obj = findObjectByToken(token);
                if (obj) {
                  event.preventDefault();
                  onOpenLinkedObject(obj.id);
                  return true;
                }
              }
              return false;
            },
          },
        }),
      ];
    },
  });

  function handleEditorKeydown(e: KeyboardEvent): void {
    if (!mentionRange || mentionCandidates.length === 0) return;
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      mentionIndex = (mentionIndex + 1) % mentionCandidates.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      mentionIndex = (mentionIndex - 1 + mentionCandidates.length) % mentionCandidates.length;
    } else if (e.key === 'Enter' || e.key === 'Tab') {
      e.preventDefault();
      insertWikiObject(mentionCandidates[mentionIndex]);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      mentionRange = null;
    }
  }

  onMount(() => {
    if (!editorHostEl) return;
    const initialHtml = normalizeInitialContent(value);
    lastSyncedValue = value;

    const ed = new Editor({
      element: editorHostEl,
      extensions: [
        StarterKit.configure({
          heading: { levels: [1, 2, 3] },
        }),
        WikiLinkExtension,
      ],
      content: initialHtml,
      editorProps: {
        attributes: {
          class: 'intime-tiptap focus:outline-none min-h-[150px] text-[14.5px] leading-relaxed text-[var(--text-primary)]',
          'data-placeholder': placeholder,
        },
        handleDOMEvents: {
          keydown: (_view, event) => {
            if (mentionRange && mentionCandidates.length > 0) {
              if (
                event.key === 'ArrowDown' ||
                event.key === 'ArrowUp' ||
                event.key === 'Enter' ||
                event.key === 'Tab' ||
                event.key === 'Escape'
              ) {
                handleEditorKeydown(event);
                return true;
              }
            }
            return false;
          },
        },
      },
      onUpdate: ({ editor: cur }) => {
        const html = cur.isEmpty ? '' : cur.getHTML();
        lastSyncedValue = html;
        activeMarksTick += 1;
        updateCursorContexts(cur);
        onChange(html);
      },
      onSelectionUpdate: ({ editor: cur }) => {
        activeMarksTick += 1;
        updateCursorContexts(cur);
      },
      onBlur: ({ editor: cur }) => {
        const html = cur.isEmpty ? '' : cur.getHTML();
        lastSyncedValue = html;
        onBlur?.(html);
      },
    });
    editor = ed;
  });

  $effect(() => {
    const incoming = value;
    if (!editor || incoming === lastSyncedValue) return;
    lastSyncedValue = incoming;
    editor.commands.setContent(normalizeInitialContent(incoming), false);
    mentionRange = null;
    activeWikiTarget = null;
  });

  onDestroy(() => {
    editor?.destroy();
    editor = null;
  });

  function isActive(name: string, attrs?: Record<string, unknown>): boolean {
    void activeMarksTick;
    return editor ? editor.isActive(name, attrs) : false;
  }
</script>

<div class="relative flex flex-col gap-2">
  <!-- Compact AMOLED Block Formatting Toolbar -->
  <div class="flex flex-wrap items-center gap-1 rounded-[11px] bg-[#0D0D0F] border border-[#222226] px-2 py-1">
    {#each [
      { label: 'H1', active: () => isActive('heading', { level: 1 }), run: () => editor?.chain().focus().toggleHeading({ level: 1 }).run() },
      { label: 'H2', active: () => isActive('heading', { level: 2 }), run: () => editor?.chain().focus().toggleHeading({ level: 2 }).run() },
      { label: 'B', active: () => isActive('bold'), run: () => editor?.chain().focus().toggleBold().run(), cls: 'font-bold' },
      { label: 'I', active: () => isActive('italic'), run: () => editor?.chain().focus().toggleItalic().run(), cls: 'italic' },
      { label: 'S', active: () => isActive('strike'), run: () => editor?.chain().focus().toggleStrike().run(), cls: 'line-through' },
      { label: '<>', active: () => isActive('code'), run: () => editor?.chain().focus().toggleCode().run(), cls: 'font-mono-num' },
      { label: '• List', active: () => isActive('bulletList'), run: () => editor?.chain().focus().toggleBulletList().run() },
      { label: '1. List', active: () => isActive('orderedList'), run: () => editor?.chain().focus().toggleOrderedList().run() },
      { label: '❝', active: () => isActive('blockquote'), run: () => editor?.chain().focus().toggleBlockquote().run() },
      { label: 'Code', active: () => isActive('codeBlock'), run: () => editor?.chain().focus().toggleCodeBlock().run(), cls: 'font-mono-num' },
      { label: '—', active: () => false, run: () => editor?.chain().focus().setHorizontalRule().run() },
    ] as btn}
      <button
        type="button"
        onmousedown={(e) => {
          e.preventDefault();
          btn.run();
        }}
        class="px-2 py-1 rounded-[7px] text-[11.5px] transition-colors {btn.cls ?? ''} {btn.active()
          ? 'bg-[var(--accent-tint)] text-[var(--accent)] font-semibold'
          : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)] hover:bg-[#19191D]'}"
      >
        {btn.label}
      </button>
    {/each}

    <button
      type="button"
      onmousedown={(e) => {
        e.preventDefault();
        triggerLinkPopup();
      }}
      title={i18n.t('editor.insert_link')}
      class="ml-auto inline-flex items-center gap-1 px-2.5 py-1 rounded-[7px] text-[11.5px] font-medium bg-[var(--accent-tint)] text-[var(--accent)] hover:brightness-110 transition-all"
    >
      <UI_ICONS.Link2 size={12} />
      <span>[[ ]]</span>
    </button>
  </div>

  <!-- Active [[Wiki Link]] quick-open pill when cursor sits inside token -->
  {#if activeWikiTarget}
    <div class="flex items-center justify-between gap-2 rounded-[10px] bg-[var(--accent-tint)] border border-[var(--accent)]/40 px-3 py-1.5 text-xs">
      <div class="flex items-center gap-2 min-w-0">
        <AppIcon
          name={activeWikiTarget.customIcon}
          fallbackType={activeWikiTarget.type}
          size={13}
          color={activeWikiTarget.accentColor ?? getDefaultTypeColor(activeWikiTarget.type)}
          class="shrink-0"
        />
        <span class="truncate text-[var(--text-primary)] font-medium">{activeWikiTarget.title}</span>
      </div>
      <button
        type="button"
        onclick={() => activeWikiTarget && onOpenLinkedObject(activeWikiTarget.id)}
        class="inline-flex items-center gap-1 text-[var(--accent)] font-medium shrink-0 hover:underline"
      >
        <span>Ctrl+Click</span>
        <UI_ICONS.ArrowUpRight size={13} />
      </button>
    </div>
  {/if}

  <!-- Tiptap Editor Mount -->
  <div
    bind:this={editorHostEl}
    class="rounded-[12px] bg-[#060607] border border-[#1E1E22] focus-within:border-[var(--accent)]/60 px-3.5 py-3 transition-colors"
  ></div>

  <p class="text-[11px] text-[#666] px-1">
    {i18n.t('editor.formatting_hint')}
  </p>

  <!-- Live [[...]] Autocomplete Dropdown -->
  {#if mentionRange && mentionCandidates.length > 0}
    <div
      class="z-40 rounded-[14px] bg-[var(--surface-popover)] border border-[var(--border-default)] shadow-2xl p-1.5 flex flex-col gap-0.5 max-h-56 overflow-y-auto"
    >
      {#each mentionCandidates as cand, idx (cand.id)}
        {@const col = cand.accentColor ?? getDefaultTypeColor(cand.type)}
        <button
          type="button"
          onmousedown={(e) => {
            e.preventDefault();
            insertWikiObject(cand);
          }}
          class="w-full flex items-center justify-between gap-2 rounded-[9px] px-2.5 py-1.5 text-left text-xs transition-colors {idx === mentionIndex
            ? 'bg-[var(--accent-tint)] text-[var(--accent)]'
            : 'text-[var(--text-primary)] hover:bg-[var(--surface-popover-alt)]'}"
        >
          <span class="flex items-center gap-2 min-w-0">
            <AppIcon name={cand.customIcon} fallbackType={cand.type} size={13} color={col} class="shrink-0" />
            <span class="truncate font-medium">
              {cand.title || deriveDisplayTitle(cand, i18n.t(`type.${cand.type}`))}
            </span>
          </span>
          <span class="text-[10.5px] text-[var(--text-secondary)] shrink-0">
            {i18n.t(`type.${cand.type}`)}
          </span>
        </button>
      {/each}
    </div>
  {/if}
</div>

<style>
  :global(.intime-tiptap p.is-editor-empty:first-child::before),
  :global(.intime-tiptap:empty::before) {
    content: attr(data-placeholder);
    color: #555;
    pointer-events: none;
    height: 0;
  }

  :global(.intime-tiptap h1) {
    font-family: var(--font-headline);
    font-size: 1.32rem;
    font-weight: 700;
    line-height: 1.3;
    margin: 0.55rem 0 0.35rem;
    color: #ffffff;
  }

  :global(.intime-tiptap h2) {
    font-family: var(--font-headline);
    font-size: 1.12rem;
    font-weight: 600;
    line-height: 1.35;
    margin: 0.45rem 0 0.25rem;
    color: #f5f5f5;
  }

  :global(.intime-tiptap h3) {
    font-size: 1rem;
    font-weight: 600;
    margin: 0.35rem 0 0.2rem;
    color: #e5e5e5;
  }

  :global(.intime-tiptap p) {
    margin: 0.25rem 0;
  }

  :global(.intime-tiptap ul) {
    list-style: disc;
    padding-left: 1.25rem;
    margin: 0.3rem 0;
  }

  :global(.intime-tiptap ol) {
    list-style: decimal;
    padding-left: 1.25rem;
    margin: 0.3rem 0;
  }

  :global(.intime-tiptap blockquote) {
    border-left: 2.5px solid var(--accent);
    padding-left: 0.75rem;
    margin: 0.4rem 0;
    color: #b4b4bc;
  }

  :global(.intime-tiptap pre) {
    background: #141417;
    border: 1px solid #26262b;
    border-radius: 10px;
    padding: 0.6rem 0.75rem;
    margin: 0.4rem 0;
    overflow-x: auto;
    font-family: var(--font-mono);
    font-size: 0.82rem;
  }

  :global(.intime-tiptap code) {
    background: #1b1b20;
    border-radius: 5px;
    padding: 0.1rem 0.32rem;
    font-family: var(--font-mono);
    font-size: 0.85em;
    color: #e4e4e7;
  }

  :global(.intime-tiptap pre code) {
    background: transparent;
    padding: 0;
  }

  :global(.intime-tiptap hr) {
    border: none;
    border-top: 1px solid #2a2a2e;
    margin: 0.65rem 0;
  }

  :global(.wiki-link-token) {
    color: var(--accent);
    background-color: color-mix(in srgb, var(--accent) 16%, #000000);
    border: 1px solid color-mix(in srgb, var(--accent) 34%, transparent);
    border-radius: 6px;
    padding: 1px 5px;
    font-weight: 500;
    cursor: pointer;
  }
</style>
