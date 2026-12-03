<script lang="ts">
  import { tick } from 'svelte';
  import { desktop, message, type Project, type ProjectExportFormat, type Summary } from './desktop';

  let { projects, documents, onupdate, onchapter, onimport, onflush }: {
    projects: Project[];
    documents: Summary[];
    onupdate: (project: Project) => void;
    onchapter: (project: string) => void;
    onimport: (project: string) => void;
    onflush: () => Promise<boolean>;
  } = $props();

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let id = $state<string>();
  let title = $state('');
  let format = $state<ProjectExportFormat>('markdown');
  let error = $state('');
  let exported = $state('');
  let working = $state(false);
  const project = $derived(projects.find(item => item.id === id));
  const chapters = $derived(project?.chapters.flatMap(id => {
    const chapter = documents.find(doc => doc.id === id && !doc.archived);
    return chapter ? [chapter] : [];
  }) ?? []);

  export async function show(value?: string) {
    if (dialog.open) return;
    const chosen = projects.find(item => item.id === value);
    id = chosen?.id;
    title = chosen?.title ?? '';
    error = '';
    exported = '';
    format = 'markdown';
    dialog.showModal();
    if (!chosen) {
      await tick();
      input.focus();
    }
  }

  async function run(task: () => Promise<void>) {
    if (working) return;
    working = true;
    error = '';
    try {
      await task();
    } catch (failure) {
      error = message(failure);
    } finally {
      working = false;
    }
  }

  function save(event: SubmitEvent) {
    event.preventDefault();
    return run(async () => {
      const saved = id ? await desktop.renameProject(id, title) : await desktop.createProject(title);
      id = saved.id;
      title = saved.title;
      onupdate(saved);
    });
  }

  function reorder(chapter: string, step: number) {
    return run(async () => { if (id) onupdate(await desktop.reorderChapter(id, chapter, step)); });
  }

  function exportProject() {
    return run(async () => {
      if (!id) return;
      if (!(await onflush())) throw new Error('Save the current draft before exporting.');
      const path = await desktop.exportProject(id, format);
      if (path) exported = path;
    });
  }

  function add(importFile: boolean) {
    if (!id) return;
    dialog.close();
    if (importFile) onimport(id);
    else onchapter(id);
  }
</script>

<dialog class="project-dialog" bind:this={dialog} aria-labelledby="project-heading" oncancel={event => { if (working) event.preventDefault(); }}>
  <div class="dialog-heading">
    <h2 id="project-heading">{project ? 'Manage project' : 'New project'}</h2>
    <button class="quiet-button icon-button" aria-label="Close project" disabled={working} onclick={() => dialog.close()}><span class="icon cross" aria-hidden="true"></span></button>
  </div>
  <form class="project-name" onsubmit={save}>
    <label><span>Project name</span><input bind:this={input} bind:value={title} maxlength="120" required disabled={working} /></label>
    <button class="quiet-button bordered" disabled={working || !!project && title.trim() === project.title}>{project ? 'Rename' : 'Create project'}</button>
  </form>
  {#if error}<p class="danger-text" role="alert">{error}</p>{/if}
  {#if project}
    <div class="chapter-controls">
      <h3>Chapters</h3>
      <button class="quiet-button" disabled={working} onclick={() => add(false)}><span class="icon plus" aria-hidden="true"></span>New chapter</button>
      <button class="quiet-button" disabled={working} onclick={() => add(true)}>Import chapter</button>
    </div>
    {#if chapters.length}
      <ol class="chapter-list" aria-label="Chapter order">
        {#each chapters as chapter, index (chapter.id)}
          <li>
            <span class="number">{index + 1}</span><span class="chapter-name">{chapter.title}</span>
            <button class="quiet-button icon-button" aria-label={`Move ${chapter.title} up`} disabled={working || index === 0} onclick={() => reorder(chapter.id, -1)}><span class="icon up" aria-hidden="true"></span></button>
            <button class="quiet-button icon-button" aria-label={`Move ${chapter.title} down`} disabled={working || index === chapters.length - 1} onclick={() => reorder(chapter.id, 1)}><span class="icon down" aria-hidden="true"></span></button>
          </li>
        {/each}
      </ol>
    {:else}
      <p class="empty">No chapters yet.</p>
    {/if}
    <div class="project-export">
      <label><span>Export format</span>
        <select bind:value={format} disabled={working}>
          <option value="markdown">Combined manuscript (.md)</option>
          <option value="text">Combined manuscript (.txt)</option>
          <option value="folder">Chapter folder (.md files)</option>
          <option value="backup">Portable project backup (.voidproject)</option>
        </select>
      </label>
      <button class="quiet-button bordered" disabled={working || (!chapters.length && format !== 'backup')} onclick={exportProject}>Export</button>
    </div>
    {#if exported}<p class="exported" role="status">Saved to {exported}</p>{/if}
  {/if}
</dialog>

<style>
  .project-dialog { width: min(490px, calc(100% - 32px)); }
  .project-name, .project-export { display: flex; gap: 8px; align-items: end; margin: 14px 0; }
  label { display: grid; flex: 1; min-width: 0; gap: 5px; }
  input, select { width: 100%; }
  .chapter-controls { display: flex; align-items: center; gap: 3px; border-top: 1px solid var(--line); padding-top: 8px; }
  h3 { margin: 0 auto 0 0; font-size: 13px; }
  .chapter-list { margin: 6px 0 0; max-height: 29vh; padding: 0 2px; list-style: none; overflow-y: auto; }
  li { display: flex; align-items: center; gap: 6px; padding: 2px 0; }
  .chapter-name { flex: 1; overflow-wrap: anywhere; }
  .number { width: 22px; color: var(--muted); font-variant-numeric: tabular-nums; }
  .empty, .exported { color: var(--muted); overflow-wrap: anywhere; }
</style>
