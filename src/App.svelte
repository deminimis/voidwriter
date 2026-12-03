<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import Editor from './lib/Editor.svelte';
  import type FormattedEditor from './lib/FormattedEditor.svelte';
  import { sameCursor } from './lib/writingView';
  import Sidebar from './lib/Sidebar.svelte';
  import Settings from './lib/Settings.svelte';
  import WritingTimer from './lib/WritingTimer.svelte';
  import ProjectDialog from './lib/ProjectDialog.svelte';
  import ManuscriptSearch from './lib/ManuscriptSearch.svelte';
  import SnapshotDialog from './lib/SnapshotDialog.svelte';
  import Outline from './lib/Outline.svelte';
  import {
    defaultPreferences, desktop, formatName, message,
    type Cursor, type Draft, type ExportFormat, type Format, type Preferences, type Project, type SearchHit, type Summary,
  } from './lib/desktop';

  const SAVE_DELAY = 450;
  const MAX_SAVE_DELAY = 2_000;
  const number = new Intl.NumberFormat();
  const fonts = {
    serif: 'Georgia, Cambria, serif',
    sans: '"Segoe UI", system-ui, sans-serif',
    mono: '"Cascadia Mono", Consolas, monospace',
  };

  let documents = $state<Summary[]>([]);
  let projects = $state<Project[]>([]);
  let recent = $state<string[]>([]);
  let active = $state<Draft | null>(null);
  let preferences = $state<Preferences>(defaultPreferences);
  let title = $state('');
  let busy = $state(true);
  let closing = $state(false);
  let ready = $state(false);
  let actionError = $state('');
  let saveError = $state('');
  let status = $state<'pending' | 'saving' | 'saved' | 'failed'>('saved');

  let savedText = '';
  let savedCursor: Cursor = { start: 0, end: 0 };
  let timer: ReturnType<typeof setTimeout> | undefined;
  let dirtySince: number | undefined;
  let saveFlight: Promise<boolean> | undefined;
  let titleFlight: Promise<boolean> | undefined;
  let preferencesFlight = Promise.resolve();

  let sourceEditor: Editor | undefined = $state();
  let formattedEditor: FormattedEditor | undefined = $state();
  let sourceOverride = $state(false);
  let fullscreen = $state(false);
  let changingFullscreen = false;
  const formatted = $derived(active?.summary.format === 'markdown' && preferences.formattedMarkdown && !sourceOverride);
  const editor = $derived(formatted ? formattedEditor : sourceEditor);
  let settings: Settings;
  let writingTimer: WritingTimer;
  let projectDialog: ProjectDialog;
  let manuscriptSearch: ManuscriptSearch;
  let snapshotDialog: SnapshotDialog;
  let moveDialog: HTMLDialogElement;
  let moveTarget = $state('');
  let outlineOpen = $state(false);
  let outlineButton: HTMLButtonElement;
  let closeDialog: HTMLDialogElement;
  let renameDialog: HTMLDialogElement;
  let renameInput: HTMLInputElement;
  let renameTitle = $state('');
  let renameError = $state('');
  let renaming = $state(false);
  let exportMenu: HTMLDetailsElement;
  let documentMenu: HTMLDetailsElement;
  let sidebarButton: HTMLButtonElement;
  let findInput = $state<HTMLInputElement>();
  let innerWidth = $state(window.innerWidth);
  let mobileSidebar = $state(false);
  let findOpen = $state(false);
  let showReplace = $state(false);
  let query = $state('');
  let replacement = $state('');
  const narrow = $derived(innerWidth < 700);
  const sidebarOpen = $derived(!fullscreen && !preferences.focus && (narrow ? mobileSidebar : preferences.sidebar));
  const outlineVisible = $derived(!fullscreen && outlineOpen && !preferences.focus && !(narrow && sidebarOpen));
  const activeProject = $derived(projects.find(project => project.id === active?.summary.projectId));
  const activeChapters = $derived(activeProject?.chapters.flatMap(id => {
    const chapter = documents.find(doc => doc.id === id && !doc.archived);
    return chapter ? [chapter] : [];
  }) ?? []);
  const chapterIndex = $derived(activeChapters.findIndex(chapter => chapter.id === active?.summary.id));
  const previousChapter = $derived(chapterIndex > 0 ? activeChapters[chapterIndex - 1] : undefined);
  const nextChapter = $derived(chapterIndex >= 0 ? activeChapters[chapterIndex + 1] : undefined);
  const atStart = $derived(active?.cursor.end === 0 && (!formatted || (active.cursor.formatted?.end ?? 1) <= 1));
  const atEnd = $derived(active && (formatted
    ? active.cursor.end === active.text.length && active.cursor.formatted?.start === active.cursor.formatted?.end
    : active.cursor.start === active.text.length));
  const quickDrafts: SearchHit[] = $derived(recent.flatMap(id => {
    const doc = documents.find(doc => doc.id === id && !doc.archived);
    return doc ? [{ id, title: doc.title, cursor: null, line: null, excerpt: null }] : [];
  }).slice(0, 12));
  const words = $derived.by(() => {
    let count = 0;
    for (const _ of (active?.text ?? '').matchAll(/[\p{L}\p{N}]+(?:['’\-][\p{L}\p{N}]+)*/gu)) count++;
    return count;
  });
  const characters = $derived((active?.text ?? '').length);
  const matchCount = $derived.by(() => {
    if (!findOpen || !active || !query) return 0;
    let count = 0;
    for (let index = active.text.indexOf(query); index >= 0; index = active.text.indexOf(query, index + query.length)) count++;
    return count;
  });

  $effect(() => { document.documentElement.dataset.theme = preferences.theme; });

  onMount(() => {
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let stopResize: (() => void) | undefined;
    let resizeTimer: ReturnType<typeof setTimeout> | undefined;
    const native = getCurrentWindow();
    async function init() {
      try {
        const stop = await native.onCloseRequested(async event => {
          event.preventDefault();
          if (busy || closing) return;
          closing = true;
          try {
            const titleSaved = await commitTitle();
            const draftSaved = await flushDraft();
            if (titleSaved && draftSaved) {
              await preferencesFlight;
              await native.destroy();
            } else {
              closeDialog.showModal();
            }
          } catch (error) {
            actionError = message(error);
          } finally {
            closing = false;
          }
        });
        if (disposed) {
          stop();
          return;
        }
        unlisten = stop;
        void native.onResized(() => {
          clearTimeout(resizeTimer);
          resizeTimer = setTimeout(async () => {
            if (disposed || changingFullscreen) return;
            try {
              const state = await native.isFullscreen();
              if (!disposed && !changingFullscreen) fullscreen = state;
            } catch (error) {
              console.warn('Could not read full-screen state.', error);
            }
          }, 100);
        }).then(stop => {
          if (disposed) stop();
          else stopResize = stop;
        }).catch(error => console.warn('Could not watch window size.', error));
        await loadWorkspace();
      } catch (error) {
        actionError = `Could not start the editor. ${message(error)}`;
        busy = false;
      }
    }
    void init();
    return () => {
      disposed = true;
      unlisten?.();
      stopResize?.();
      clearTimeout(resizeTimer);
      clearTimeout(timer);
    };
  });

  async function loadWorkspace() {
    busy = true;
    actionError = '';
    try {
      const workspace = await desktop.workspace();
      preferences = workspace.preferences;
      documents = workspace.documents;
      projects = workspace.projects;
      recent = workspace.recent;
      ready = true;
      await activate(workspace.active);
    } catch (error) {
      actionError = `Could not open the library. ${message(error)}`;
    } finally {
      busy = false;
    }
  }

  async function activate(draft: Draft | null, selection?: Cursor) {
    clearTimeout(timer);
    dirtySince = undefined;
    active = draft;
    sourceOverride = !!selection;
    title = draft?.summary.title ?? '';
    savedText = draft?.text ?? '';
    savedCursor = draft?.cursor ?? { start: 0, end: 0 };
    saveError = '';
    status = 'saved';
    closeFind(false);
    mobileSidebar = false;
    if (draft) {
      updateSummary(draft.summary);
      recent = [draft.summary.id, ...recent.filter(id => id !== draft.summary.id)].slice(0, 30);
      await tick();
      editor?.select(selection ?? draft.cursor, true, !selection);
    }
  }

  function updateSummary(summary: Summary) {
    documents = [summary, ...documents.filter(doc => doc.id !== summary.id)];
    if (active?.summary.id === summary.id) active.summary = summary;
  }

  function updateProject(project: Project) {
    projects = [...projects.filter(item => item.id !== project.id), project].sort((a, b) => a.title.localeCompare(b.title));
  }

  function isDirty() {
    return active && (active.text !== savedText || !sameCursor(active.cursor, savedCursor));
  }

  function receiveEdit(text: string, cursor: Cursor) {
    if (!active) return;
    active.text = text;
    active.cursor = cursor;
    scheduleSave();
  }

  function receiveCursor(cursor: Cursor) {
    if (!active || sameCursor(active.cursor, cursor)) return;
    active.cursor = cursor;
    scheduleSave();
  }

  function scheduleSave() {
    clearTimeout(timer);
    if (!isDirty() && !saveFlight) {
      dirtySince = undefined;
      status = 'saved';
      saveError = '';
      return;
    }
    const now = performance.now();
    dirtySince ??= now;
    if (!saveFlight && !saveError) status = 'pending';
    const delay = Math.max(0, Math.min(SAVE_DELAY, dirtySince + MAX_SAVE_DELAY - now));
    timer = setTimeout(() => void flushDraft(), delay);
  }

  async function flushDraft() {
    clearTimeout(timer);
    if (saveFlight) return saveFlight;
    saveFlight = drainDraft();
    try {
      return await saveFlight;
    } finally {
      saveFlight = undefined;
    }
  }

  async function drainDraft() {
    while (active && isDirty()) {
      const { text, summary: { id } } = active;
      const cursor = { ...active.cursor };
      const contentChanged = text !== savedText;
      dirtySince = undefined;
      status = 'saving';
      try {
        const modified = await desktop.save(id, contentChanged ? text : null, cursor);
        savedText = text;
        savedCursor = cursor;
        if (contentChanged && active?.summary.id === id) updateSummary({ ...active.summary, modified });
      } catch (error) {
        saveError = message(error);
        status = 'failed';
        return false;
      }
    }
    dirtySince = undefined;
    saveError = '';
    status = 'saved';
    return true;
  }

  async function commitTitle(requestedTitle?: string, reportError = (error: string) => { actionError = error; }): Promise<boolean> {
    while (titleFlight) await titleFlight;
    if (!active) return true;
    const editingTitle = title;
    const requested = requestedTitle ?? editingTitle;
    if (requested.trim() === active.summary.title) {
      if (requestedTitle !== undefined) title = active.summary.title;
      return true;
    }
    const id = active.summary.id;
    titleFlight = (async () => {
      try {
        const summary = await desktop.rename(id, requested);
        updateSummary(summary);
        if (title === editingTitle) title = summary.title;
        actionError = '';
        return true;
      } catch (error) {
        reportError(message(error));
        return false;
      }
    })();
    try {
      return await titleFlight;
    } finally {
      titleFlight = undefined;
    }
  }

  async function showRename() {
    if (!active || busy || closing || renameDialog.open) return;
    renameTitle = title;
    renameError = '';
    documentMenu.open = false;
    documentMenu.querySelector('summary')?.focus();
    renameDialog.showModal();
    await tick();
    renameInput.focus();
    renameInput.select();
  }

  async function submitRename(event: SubmitEvent) {
    event.preventDefault();
    if (renaming || closing) return;
    renaming = true;
    renameError = '';
    try {
      if (await commitTitle(renameTitle, error => { renameError = error; })) renameDialog.close();
    } finally {
      renaming = false;
    }
  }

  async function perform(task: () => Promise<void>) {
    if (!ready || busy || closing) return;
    busy = true;
    actionError = '';
    exportMenu.open = false;
    documentMenu.open = false;
    try {
      const titleSaved = await commitTitle();
      if (await flushDraft() && titleSaved) await task();
    } catch (error) {
      actionError = message(error);
    } finally {
      busy = false;
    }
  }

  function create(format: Format = 'markdown', projectId: string | null = null) {
    return perform(async () => {
      const draft = await desktop.create(format, projectId);
      await activate(draft);
      if (projectId) projects = await desktop.projects();
    });
  }
  async function open(id: string, selection?: Cursor) {
    if (active?.summary.id === id) {
      mobileSidebar = false;
      if (selection && formatted) await useSource();
      await tick();
      const cursor = selection ?? editor?.selection();
      if (cursor) editor?.select(cursor);
      return;
    }
    return perform(async () => activate(await desktop.open(id), selection));
  }
  function importFile(projectId: string | null = null) {
    return perform(async () => {
      const draft = await desktop.import(projectId);
      if (draft) {
        await activate(draft);
        if (projectId) projects = await desktop.projects();
      }
    });
  }
  function exportFile(format: ExportFormat) {
    return perform(async () => { if (active) await desktop.export(active.summary.id, format); });
  }
  function duplicate() {
    return perform(async () => {
      if (!active) return;
      const draft = await desktop.duplicate(active.summary.id);
      await activate(draft);
      if (draft.summary.projectId) projects = await desktop.projects();
    });
  }
  function star() {
    return perform(async () => {
      if (active) updateSummary(await desktop.star(active.summary.id, !active.summary.starred));
    });
  }
  function archive() {
    return perform(async () => {
      if (!active) return;
      const siblings = activeChapters;
      updateSummary(await desktop.archive(active.summary.id, true));
      const nextChapter = siblings.find(doc => doc.id !== active?.summary.id);
      await activate(null);
      const next = nextChapter ?? documents.filter(doc => !doc.archived).sort((a, b) => b.modified - a.modified)[0];
      if (next) await activate(await desktop.open(next.id));
    });
  }
  function restore(id: string) {
    return perform(async () => {
      updateSummary(await desktop.archive(id, false));
      await activate(await desktop.open(id));
    });
  }

  function showProject(id?: string) {
    if (!ready || busy || closing) return;
    documentMenu.open = false;
    void projectDialog.show(id);
  }

  function importProject() {
    return perform(async () => {
      const imported = await desktop.importProject();
      if (!imported) return;
      const workspace = await desktop.workspace();
      projects = workspace.projects;
      documents = workspace.documents;
      const first = imported.chapters.find(id => documents.some(doc => doc.id === id && !doc.archived));
      if (first) await activate(await desktop.open(first));
      else await projectDialog.show(imported.id);
    });
  }

  function showMove() {
    if (!active || busy || closing) return;
    moveTarget = active.summary.projectId ?? '';
    documentMenu.open = false;
    moveDialog.showModal();
  }

  function moveChapter(event: SubmitEvent) {
    event.preventDefault();
    moveDialog.close();
    return perform(async () => {
      if (!active) return;
      updateSummary(await desktop.moveChapter(active.summary.id, moveTarget || null));
      projects = await desktop.projects();
    });
  }

  function showSearch() {
    return perform(async () => { await manuscriptSearch.show(); });
  }

  function showSnapshots() {
    return perform(async () => { if (active) snapshotDialog.show(); });
  }

  async function jumpToHeading(offset: number) {
    if (innerWidth <= 900) outlineOpen = false;
    if (formatted) await useSource();
    editor?.select({ start: offset, end: offset });
  }

  async function useSource() {
    sourceOverride = true;
    await tick();
  }

  async function toggleEditorMode() {
    if (!active || busy || closing) return;
    const enable = !formatted;
    const position = editor?.selection();
    closeFind(false);
    sourceOverride = !enable;
    updatePreferences({ formattedMarkdown: enable });
    if (!enable) {
      await tick();
      if (position) editor?.select(position);
    }
  }

  function fallbackToSource(reason: string) {
    sourceOverride = true;
    actionError = reason + ' Showing Markdown source.';
  }

  async function toggleFullscreen() {
    if (!ready || changingFullscreen) return;
    changingFullscreen = true;
    try {
      await getCurrentWindow().setFullscreen(!fullscreen);
      fullscreen = !fullscreen;
      if (fullscreen) {
        closeFind(false);
        exportMenu.open = false;
        documentMenu.open = false;
        await tick();
        if (active) editor?.select(active.cursor, true, true);
      }
    } catch (error) {
      actionError = message(error);
    } finally {
      changingFullscreen = false;
    }
  }

  function updatePreferences(patch: Partial<Preferences>, persist = true) {
    preferences = { ...preferences, ...patch };
    if (!persist) return;
    const snapshot = $state.snapshot(preferences);
    preferencesFlight = preferencesFlight.then(() => desktop.savePreferences(snapshot)).catch(error => {
      actionError = `Could not save preferences. ${message(error)}`;
    });
  }

  function toggleSidebar() {
    const wasFocused = preferences.focus;
    if (narrow) mobileSidebar = !mobileSidebar;
    updatePreferences({
      focus: false,
      sidebar: narrow ? preferences.sidebar : wasFocused || !preferences.sidebar,
    });
  }

  async function showFind(replace: boolean) {
    if (!active || busy) return;
    if (formatted) await useSource();
    findOpen = true;
    showReplace = replace;
    await tick();
    findInput?.focus();
    findInput?.select();
  }

  function closeFind(focus = true) {
    findOpen = false;
    if (focus && editor) editor.select(editor.selection());
  }

  function find(backwards = false) {
    if (!active || !editor || !query) return;
    const { start, end } = editor.selection();
    const text = active.text;
    let index = backwards
      ? (start > 0 ? text.lastIndexOf(query, start - 1) : -1)
      : text.indexOf(query, end);
    if (index < 0) index = backwards ? text.lastIndexOf(query) : text.indexOf(query);
    if (index >= 0) editor.select({ start: index, end: index + query.length }, false);
  }

  function replace(all: boolean) {
    const editor = sourceEditor;
    if (!active || !editor || !query || !matchCount) return;
    if (all) {
      editor.replace(0, active.text.length, active.text.replaceAll(query, () => replacement));
      return;
    }
    let cursor = editor.selection();
    if (active.text.slice(cursor.start, cursor.end) !== query) {
      find();
      cursor = editor.selection();
    }
    editor.replace(cursor.start, cursor.end, replacement);
    find();
  }

  function handleKeys(event: KeyboardEvent) {
    const shortcut = event.ctrlKey || event.metaKey;
    if (event.defaultPrevented || event.isComposing || document.querySelector('dialog[open]')) return;
    if (event.key === 'F11') {
      event.preventDefault();
      if (!event.repeat) void toggleFullscreen();
      return;
    }
    if (!shortcut && event.key !== 'Escape') return;
    if (event.key === 'Escape') {
      if (exportMenu?.open || documentMenu?.open) {
        const menu = exportMenu.open ? exportMenu : documentMenu;
        menu.open = false;
        menu.querySelector('summary')?.focus();
      }
      else if (findOpen) closeFind();
      else if (fullscreen) void toggleFullscreen();
      else if (mobileSidebar) {
        mobileSidebar = false;
        sidebarButton.focus();
      } else if (outlineVisible) {
        outlineOpen = false;
        outlineButton.focus();
      } else if (preferences.focus) updatePreferences({ focus: false });
      return;
    }
    if (!shortcut || event.altKey || !ready) return;
    if (event.shiftKey && (event.key === 'PageUp' || event.key === 'PageDown')) {
      const chapter = event.key === 'PageUp' ? previousChapter : nextChapter;
      if (chapter) {
        event.preventDefault();
        void open(chapter.id);
      }
      return;
    }
    switch (event.key.toLowerCase()) {
      case 'n': if (event.shiftKey) void create('text'); else void create(); break;
      case 'o': void importFile(); break;
      case 's':
        if (event.shiftKey && active && !busy && !closing) {
          exportMenu.open = !exportMenu.open;
          exportMenu.querySelector(exportMenu.open ? 'button' : 'summary')?.focus();
        }
        else if (!event.shiftKey) void perform(async () => {});
        break;
      case 'f':
        if (event.metaKey && event.ctrlKey) void toggleFullscreen();
        else if (event.shiftKey) updatePreferences({ focus: !preferences.focus });
        else void showFind(false);
        break;
      case 'h':
        if (event.metaKey && !event.shiftKey) return;
        void showFind(true);
        break;
      case 'k': void showSearch(); break;
      case 't':
        if (!event.shiftKey) return;
        writingTimer.show();
        break;
      case '\\': void toggleSidebar(); break;
      default: return;
    }
    event.preventDefault();
  }

  function closeMenus(event: MouseEvent) {
    if (!(event.target instanceof Node)) return;
    if (exportMenu?.open && !exportMenu.contains(event.target)) exportMenu.open = false;
    if (documentMenu?.open && !documentMenu.contains(event.target)) documentMenu.open = false;
  }

  function hidden() {
    if (document.hidden) void flushDraft();
  }

  function discardAndClose() {
    void getCurrentWindow().destroy().catch(error => { actionError = message(error); });
  }
</script>

<svelte:window bind:innerWidth onkeydown={handleKeys} onclick={closeMenus} />
<svelte:document onvisibilitychange={hidden} />

<div class="app" class:narrow class:fullscreen class:focused={preferences.focus}>
  {#if sidebarOpen}
    {#if narrow}
      <button class="side-overlay" aria-label="Close library" onclick={() => { mobileSidebar = false; sidebarButton.focus(); }}></button>
    {/if}
    <Sidebar {documents} {projects} {recent} current={active?.summary.id} busy={busy || closing} onopen={open}
      oncreate={() => create()} onimport={() => importFile()} onrestore={restore} onproject={showProject} />
  {/if}

  <div class="main-pane">
    <header class="toolbar" aria-label="Editor controls">
      <div class="toolbar-start">
        <button bind:this={sidebarButton} class="quiet-button icon-button" title="Toggle library" aria-label="Toggle library" aria-expanded={sidebarOpen} aria-controls={sidebarOpen ? 'library' : undefined} onclick={toggleSidebar} disabled={!ready || closing}>
          <span class="icon panel" aria-hidden="true"></span>
        </button>
        <button class="quiet-button icon-button" title="Manuscript search" aria-label="Manuscript search" aria-haspopup="dialog" onclick={showSearch} disabled={!ready || busy || closing}>
          <span class="icon search" aria-hidden="true"></span>
        </button>
      </div>

      <div class="toolbar-right">
        <button class="quiet-button toolbar-action" title="Find in document" aria-label="Find in document" onclick={() => showFind(false)} disabled={!active || busy || closing}>
          <span class="icon search" aria-hidden="true"></span><span class="tool-label">Find</span>
        </button>
        <button class="quiet-button toolbar-action" title="Toggle focus mode" aria-label="Focus mode" aria-pressed={preferences.focus} onclick={() => updatePreferences({ focus: !preferences.focus })} disabled={!ready || closing}>
          <span class="icon focus" aria-hidden="true"></span><span class="tool-label">Focus</span>
        </button>
        <button bind:this={outlineButton} class="quiet-button icon-button" title="Toggle outline" aria-label="Writing outline" aria-expanded={outlineVisible}
          aria-controls={outlineVisible ? 'writing-outline' : undefined} onclick={() => {
            outlineOpen = preferences.focus || !outlineOpen;
            if (preferences.focus) updatePreferences({ focus: false });
          }} disabled={!active || closing}>
          <span class="icon outline-icon" aria-hidden="true"></span>
        </button>
        <details class="toolbar-menu" bind:this={exportMenu}>
          <summary class="quiet-button toolbar-action" title="Export document" aria-label="Export document" aria-disabled={!active || busy || closing} onclick={event => { if (!active || busy || closing) event.preventDefault(); }}>
            <span class="icon export" aria-hidden="true"></span><span class="tool-label">Export</span>
          </summary>
          <div class="menu-options">
            <button onclick={() => exportFile('markdown')}>Markdown (.md)</button>
            <button onclick={() => exportFile('text')}>Plain text (.txt)</button>
          </div>
        </details>
        <span class="toolbar-divider" aria-hidden="true"></span>
        <details class="toolbar-menu" bind:this={documentMenu}>
          <summary class="quiet-button icon-button" title="Document actions" aria-label="Document actions">
            <span class="icon more" aria-hidden="true"></span>
          </summary>
          <div class="menu-options">
            <button onclick={() => create('text')} disabled={!ready || busy || closing}>New plain-text document</button>
            <button onclick={() => importFile()} disabled={!ready || busy || closing}>Import file</button>
            <button onclick={() => showProject()} disabled={!ready || busy || closing}>New project</button>
            <button onclick={importProject} disabled={!ready || busy || closing}>Import project backup</button>
            <button onclick={toggleFullscreen} disabled={!ready || closing}>Full-screen writing</button>
            {#if activeProject}
              <button onclick={() => showProject(activeProject?.id)} disabled={busy || closing}>Manage project</button>
            {/if}
            {#if active}
              <hr />
              <button onclick={showRename} disabled={busy || closing}>Rename document</button>
              <button onclick={star} disabled={busy || closing}>{active.summary.starred ? 'Remove star' : 'Star document'}</button>
              <button onclick={duplicate} disabled={busy || closing}>Duplicate document</button>
              <button onclick={showMove} disabled={busy || closing || !projects.length}>Move to project…</button>
              <button onclick={showSnapshots} disabled={busy || closing}>Snapshots</button>
              <button class="danger-text" onclick={archive} disabled={busy || closing}>Move to Trash</button>
            {/if}
          </div>
        </details>
        {#if active?.summary.format === 'markdown'}
          <button class="quiet-button icon-button editor-mode" title={formatted ? 'Show Markdown source' : 'Switch to formatted editing'}
            aria-label={formatted ? 'Show Markdown source' : 'Switch to formatted editing'}
            aria-pressed={formatted} onclick={toggleEditorMode} disabled={busy || closing}>MD</button>
        {/if}
        <WritingTimer bind:this={writingTimer} minutes={preferences.timerMinutes} target={preferences.wordGoal} count={words} draftId={active?.summary.id}
          disabled={!ready || closing} onminutes={timerMinutes => updatePreferences({ timerMinutes })} ongoal={wordGoal => updatePreferences({ wordGoal })} />
        <button class="quiet-button icon-button" title="Writing preferences" aria-label="Writing preferences" onclick={() => settings.show()} disabled={!ready || closing}>
          <span class="icon settings" aria-hidden="true"></span>
        </button>
      </div>
    </header>

    {#if findOpen && active}
      <div class="find-bar" role="search" aria-label="Find in document">
        <input bind:this={findInput} type="search" placeholder="Find in document" aria-label="Find text" bind:value={query}
          onkeydown={event => { if (event.key === 'Enter') { event.preventDefault(); find(event.shiftKey); } }} />
        <span class="match-count" aria-live="polite">{query ? `${number.format(matchCount)} ${matchCount === 1 ? 'match' : 'matches'}` : ''}</span>
        <button class="quiet-button icon-button" aria-label="Previous match" title="Previous match" disabled={!matchCount} onclick={() => find(true)}><span class="icon up" aria-hidden="true"></span></button>
        <button class="quiet-button icon-button" aria-label="Next match" title="Next match" disabled={!matchCount} onclick={() => find()}><span class="icon down" aria-hidden="true"></span></button>
        <button class="quiet-button" aria-pressed={showReplace} onclick={() => showReplace = !showReplace}>Replace</button>
        <button class="quiet-button icon-button" aria-label="Close find" title="Close find" onclick={() => closeFind()}><span class="icon cross" aria-hidden="true"></span></button>
        {#if showReplace}
          <div class="replace-row">
            <input placeholder="Replace with" aria-label="Replacement text" bind:value={replacement} />
            <button class="quiet-button" disabled={!matchCount || busy} onclick={() => replace(false)}>Replace next</button>
            <button class="quiet-button" disabled={!matchCount || busy} onclick={() => replace(true)}>Replace all</button>
          </div>
        {/if}
      </div>
    {/if}

    {#if actionError && ready}
      <div class="notice" role="alert"><span>{actionError}</span><button class="quiet-button icon-button" aria-label="Dismiss message" onclick={() => actionError = ''}><span class="icon cross" aria-hidden="true"></span></button></div>
    {/if}
    {#if saveError}
      <div class="notice" role="alert"><span>Could not save the draft. {saveError}</span><button class="quiet-button" onclick={() => flushDraft()}>Retry save</button></div>
    {/if}

    <div class="writing-layout">
    <main class="writing-pane" inert={narrow && sidebarOpen}
      style:--editor-width={`${preferences.editorWidth}px`}
      style:--editor-font-size={`${preferences.fontSize}px`}
      style:--title-font-size={`${preferences.titleFontSize}px`}
      style:--editor-leading={preferences.lineHeight}
      style:--editor-font-family={fonts[preferences.font]}>
      {#if active}
        {#key active.summary.id}
          <div class="paper">
            {#if preferences.showTitle}
              <input class="draft-title" aria-label="Document title" placeholder="Untitled" bind:value={title} readonly={busy || closing}
                onblur={() => commitTitle()}
                onkeydown={event => {
                  if (event.key === 'Escape') {
                    event.stopPropagation();
                    if (active) title = active.summary.title;
                    editor?.select(editor.selection());
                  } else if (event.key === 'Enter') {
                    event.preventDefault();
                    editor?.select(editor.selection());
                  }
                }} />
              <div class="title-rule"></div>
            {/if}
            {#if formatted}
              {#await import('./lib/FormattedEditor.svelte')}
                <p role="status">Opening formatted editor…</p>
              {:then {default: Formatted}}
                <Formatted bind:this={formattedEditor} text={active.text} cursor={active.cursor} view={preferences} typingGuide={preferences.typingGuide}
                  controls={!fullscreen && !preferences.focus} spellcheck={preferences.spellcheck} readOnly={busy || closing}
                  onchange={receiveEdit} oncursor={receiveCursor} onfallback={fallbackToSource} />
              {:catch}
                <button class="quiet-button" onclick={toggleEditorMode}>Open Markdown source</button>
              {/await}
            {:else}
              <Editor bind:this={sourceEditor} text={active.text} cursor={active.cursor} view={preferences} typingGuide={preferences.typingGuide}
                spellcheck={preferences.spellcheck} readOnly={busy || closing} onchange={receiveEdit} oncursor={receiveCursor} />
            {/if}
          </div>
        {/key}
      {:else if busy}
        <div class="empty-editor" role="status">Opening the library…</div>
      {:else if !ready}
        <div class="empty-editor">
          <h1>Library unavailable</h1><p>{actionError}</p>
          <button class="quiet-button" onclick={loadWorkspace}>Retry</button>
        </div>
      {:else}
        <div class="empty-editor">
          <h1>No document open</h1>
          <button class="quiet-button" onclick={() => create()}><span class="icon plus" aria-hidden="true"></span>New document</button>
        </div>
      {/if}
      {#if !fullscreen && ((atStart && previousChapter) || (atEnd && nextChapter))}
        <nav class="chapter-edges" aria-label="Adjacent chapters">
          {#if atStart && previousChapter}
            <button class="quiet-button" onclick={() => previousChapter && open(previousChapter.id)} disabled={busy}>← {previousChapter.title}</button>
          {/if}
          {#if atEnd && nextChapter}
            <button class="quiet-button next-chapter" onclick={() => nextChapter && open(nextChapter.id)} disabled={busy}>{nextChapter.title} →</button>
          {/if}
        </nav>
      {/if}
    </main>
    {#if outlineVisible}
      <Outline draft={active} project={activeProject} chapters={activeChapters}
        onopen={id => { if (innerWidth <= 900) outlineOpen = false; void open(id); }}
        onjump={jumpToHeading} onclose={() => { outlineOpen = false; outlineButton.focus(); }} />
    {/if}
    </div>

    {#if preferences.showStatusBar}
      <footer class="status-bar" aria-label="Document statistics">
        {#if active}
          <div class="statistics">
            <span>{number.format(words)} {words === 1 ? 'word' : 'words'}</span>
            <span class="character-count">{number.format(characters)} {characters === 1 ? 'character' : 'characters'}</span>
            <span class="reading-time">{number.format(Math.ceil(words / 225))} min read</span>
          </div>
          <div class="status-end">
            <span class="status-format">{formatName(active.summary.format)}</span>
            <span class="save-state" class:failed={status === 'failed'}>
              <span class="status-dot" class:pending={status === 'pending' || status === 'saving'} aria-hidden="true"></span>
              {{ pending: 'Unsaved edits', saving: 'Saving…', saved: 'Saved locally', failed: 'Save failed' }[status]}
            </span>
          </div>
        {/if}
      </footer>
    {/if}
  </div>
  {#if fullscreen}
    <button class="quiet-button fullscreen-exit" onclick={toggleFullscreen} title="Exit full screen (Esc or F11)">Exit full screen</button>
  {/if}
</div>

<Settings bind:this={settings} {preferences} onupdate={updatePreferences} />
<ProjectDialog bind:this={projectDialog} {projects} {documents} onupdate={updateProject}
  onchapter={project => create('markdown', project)} onimport={importFile}
  onflush={async () => { const titleSaved = await commitTitle(); return await flushDraft() && titleSaved; }} />
<ManuscriptSearch bind:this={manuscriptSearch} project={activeProject} {projects} {documents} quick={quickDrafts} onchoose={hit => open(hit.id, hit.cursor ?? undefined)} />
<SnapshotDialog bind:this={snapshotDialog} draft={active} onrestore={activate} />

<dialog bind:this={moveDialog} aria-labelledby="move-heading">
  <form onsubmit={moveChapter}>
    <div class="dialog-heading"><h2 id="move-heading">Move draft</h2></div>
    <label class="rename-field"><span>Destination</span>
      <select bind:value={moveTarget}>
        <option value="">Loose drafts</option>
        {#each projects as project (project.id)}
          <option value={project.id}>{project.title}</option>
        {/each}
      </select>
    </label>
    <div class="dialog-actions">
      <button class="quiet-button" type="button" onclick={() => moveDialog.close()}>Cancel</button>
      <button class="quiet-button" type="submit">Move draft</button>
    </div>
  </form>
</dialog>

<dialog bind:this={renameDialog} aria-labelledby="rename-heading" oncancel={event => { if (renaming) event.preventDefault(); }}>
  <form onsubmit={submitRename}>
    <div class="dialog-heading"><h2 id="rename-heading">Rename document</h2></div>
    <label class="rename-field">
      <span>Document title</span>
      <input bind:this={renameInput} bind:value={renameTitle} aria-describedby={renameError ? 'rename-error' : undefined}
        aria-invalid={renameError ? true : undefined} required readonly={renaming} />
    </label>
    {#if renameError}<p id="rename-error" class="dialog-copy danger-text" role="alert">{renameError}</p>{/if}
    <div class="dialog-actions">
      <button class="quiet-button" type="button" onclick={() => renameDialog.close()} disabled={renaming}>Cancel</button>
      <button class="quiet-button" type="submit" disabled={renaming}>Rename</button>
    </div>
  </form>
</dialog>

<dialog bind:this={closeDialog} aria-labelledby="close-heading">
  <form method="dialog">
    <div class="dialog-heading"><h2 id="close-heading">Leave with unsaved changes?</h2></div>
    <p class="dialog-copy">{saveError || actionError}</p>
    <div class="dialog-actions">
      <button class="quiet-button">Keep editing</button>
      <button class="quiet-button danger-text" type="button" onclick={discardAndClose}>Close anyway</button>
    </div>
  </form>
</dialog>
