<script lang="ts">
  import { tick } from 'svelte';
  import { desktop, message, type Project, type SearchHit, type Summary } from './desktop';

  let { project, projects, documents, quick, onchoose }: {
    project: Project | undefined;
    projects: Project[];
    documents: Summary[];
    quick: SearchHit[];
    onchoose: (hit: SearchHit) => void;
  } = $props();

  let dialog: HTMLDialogElement;
  let input: HTMLInputElement;
  let visible = $state(false);
  let projectOnly = $state(false);
  let query = $state('');
  let hits = $state<SearchHit[]>([]);
  let selected = $state(0);
  let searching = $state(false);
  let error = $state('');
  const options = $derived(query.trim() ? hits : quick);
  const locations = $derived.by(() => {
    const titles = new Map(projects.map(project => [project.id, project.title]));
    return new Map(documents.map(doc => [doc.id, titles.get(doc.projectId ?? '') ?? 'Loose draft']));
  });

  $effect(() => {
    const term = query.trim();
    const projectId = projectOnly ? project?.id ?? null : null;
    if (!visible || !term) {
      searching = false;
      error = '';
      return;
    }
    let canceled = false;
    hits = [];
    error = '';
    selected = 0;
    searching = true;
    const timer = setTimeout(async () => {
      try {
        const matches = await desktop.search(term, projectId);
        if (!canceled) hits = matches;
      } catch (failure) {
        if (!canceled) error = message(failure);
      } finally {
        if (!canceled) searching = false;
      }
    }, 160);
    return () => { canceled = true; clearTimeout(timer); };
  });

  export async function show() {
    if (dialog.open) return;
    query = '';
    hits = [];
    error = '';
    searching = false;
    selected = 0;
    projectOnly = !!project;
    visible = true;
    dialog.showModal();
    await tick();
    input.focus();
  }

  function choose(hit: SearchHit) {
    dialog.close();
    onchoose(hit);
  }

  async function navigate(event: KeyboardEvent) {
    if (event.isComposing || !options.length) return;
    if (event.key === 'Enter') {
      event.preventDefault();
      const result = options[selected];
      if (result) choose(result);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      const direction = event.key === 'ArrowDown' ? 1 : -1;
      selected = (selected + direction + options.length) % options.length;
      await tick();
      dialog.querySelector('[aria-current="true"]')?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

<dialog class="manuscript-search" bind:this={dialog} aria-labelledby="manuscript-search-heading" onclose={() => visible = false}>
  <div class="dialog-heading">
    <h2 id="manuscript-search-heading">Manuscript search</h2>
    <button class="quiet-button icon-button" aria-label="Close manuscript search" onclick={() => dialog.close()}><span class="icon cross" aria-hidden="true"></span></button>
  </div>
  <input class="search-input" type="search" maxlength="160" aria-label="Search titles and text" placeholder="Search titles and text"
    bind:this={input} bind:value={query} oninput={() => { selected = 0; }} onkeydown={navigate} />
  {#if project}
    <label class="scope"><input type="checkbox" bind:checked={projectOnly} /> Search within {project.title}</label>
  {/if}
  {#if error}
    <p class="search-note danger-text" role="alert">{error}</p>
  {:else if options.length > 0}
    <ul aria-label={query.trim() ? 'Matching drafts and passages' : 'Recent drafts'}>
      {#each options as hit, index}
        <li><button aria-current={index === selected ? 'true' : undefined} onclick={() => choose(hit)}>
          <span class="hit-title">{hit.title}
            <span class="hit-line">{locations.get(hit.id)}{#if hit.line} · Line {hit.line}{/if}</span>
          </span>
          {#if hit.excerpt}<span class="hit-excerpt">{hit.excerpt}</span>{/if}
        </button></li>
      {/each}
    </ul>
  {:else}
    <p class="search-note" role="status">{searching ? 'Searching…' : query.trim() ? 'No matches.' : 'No drafts to open.'}</p>
  {/if}
</dialog>

<style>
  .manuscript-search { width: min(600px, calc(100% - 32px)); }
  .search-input { display: block; width: 100%; min-height: 39px; margin-top: 12px; }
  .scope { display: flex; align-items: center; gap: 6px; margin-top: 10px; color: var(--muted); }
  ul { overflow-y: auto; max-height: min(45vh, 320px); list-style: none; margin: 12px -4px 0; padding: 4px; }
  li + li { margin-top: 3px; }
  li button { display: grid; gap: 3px; width: 100%; padding: 7px 9px; text-align: start; border-radius: var(--radius); color: var(--ink); }
  li button:hover, li button[aria-current] { background: var(--hover); }
  .hit-title { display: flex; align-items: baseline; justify-content: space-between; gap: 6px; font-weight: 600; overflow-wrap: anywhere; }
  .hit-line, .hit-excerpt, .search-note { color: var(--muted); font-size: 12px; }
  .hit-line { max-width: 55%; overflow: hidden; white-space: nowrap; text-overflow: ellipsis; font-weight: 400; }
  .hit-excerpt { overflow-wrap: anywhere; }
  .search-note.danger-text { color: var(--error); }
</style>
