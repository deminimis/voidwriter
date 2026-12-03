<script lang="ts">
  import { formatName, type Project, type Summary } from './desktop';

  type Section = 'documents' | 'recent' | 'starred' | 'trash';
  let { documents, projects, recent, current, busy, onopen, oncreate, onimport, onrestore, onproject }: {
    documents: Summary[];
    projects: Project[];
    recent: string[];
    current?: string;
    busy: boolean;
    onopen: (id: string) => void;
    oncreate: () => void;
    onimport: () => void;
    onrestore: (id: string) => void;
    onproject: (id?: string) => void;
  } = $props();

  let section = $state<Section>('documents');
  let query = $state('');
  let expanded = $state<Record<string, boolean>>({});
  const currentProject = $derived(documents.find(doc => doc.id === current)?.projectId);
  const sections = [
    { id: 'documents', name: 'Documents', icon: 'library' },
    { id: 'recent', name: 'Recent', icon: 'clock' },
    { id: 'starred', name: 'Starred', icon: 'star' },
    { id: 'trash', name: 'Trash', icon: 'trash' },
  ] as const;

  const filtered = $derived.by(() => {
    const term = query.trim().toLocaleLowerCase();
    const entries = documents.filter(doc => doc.archived === (section === 'trash')
      && (section !== 'documents' || !doc.projectId)
      && (section !== 'starred' || doc.starred)
      && (section !== 'recent' || recent.includes(doc.id))
      && doc.title.toLocaleLowerCase().includes(term));
    return section === 'recent'
      ? entries.sort((a, b) => recent.indexOf(a.id) - recent.indexOf(b.id))
      : entries.sort((a, b) => b.modified - a.modified);
  });

  const groups = $derived.by(() => {
    if (section !== 'documents') return [];
    const term = query.trim().toLocaleLowerCase();
    const byId = new Map(documents.filter(doc => !doc.archived).map(doc => [doc.id, doc]));
    return projects.flatMap(project => {
      const matched = project.title.toLocaleLowerCase().includes(term);
      const chapters = project.chapters.flatMap(id => {
        const chapter = byId.get(id);
        return chapter && (matched || chapter.title.toLocaleLowerCase().includes(term)) ? [chapter] : [];
      });
      return matched || chapters.length ? [{ project, chapters }] : [];
    });
  });

  const emptyText = $derived(query.trim() ? 'No matching titles.' : {
    documents: 'Your drafts will appear here.',
    recent: 'No recently opened documents.',
    starred: 'No starred documents.',
    trash: 'Trash is empty.',
  }[section]);
</script>

{#snippet documentRow(doc: Summary)}
  <li class:current={doc.id === current}>
    {#if doc.archived}
      <div class="archived-entry">
        <span class="entry-name" title={doc.title}>{doc.title}</span>
        <button class="restore" aria-label={`Restore ${doc.title}`} onclick={() => onrestore(doc.id)} disabled={busy}>Restore</button>
      </div>
    {:else}
      <button class="entry" aria-current={doc.id === current ? 'true' : undefined} onclick={() => onopen(doc.id)} disabled={busy} title={doc.title}>
        <span class="icon file" aria-hidden="true"></span>
        <span class="entry-copy">
          <span class="entry-name">{doc.title}</span>
          <span class="entry-format">{formatName(doc.format)}</span>
        </span>
        {#if doc.starred}<span class="icon star entry-star" aria-label="Starred"></span>{/if}
      </button>
    {/if}
  </li>
{/snippet}

<aside class="sidebar" id="library" aria-label="Document library">
  <div class="wordmark"><span class="mark" aria-hidden="true"><i></i><i></i><i></i></span>Void Writer</div>
  <button class="new-button" onclick={oncreate} disabled={busy}>
    <span class="icon plus" aria-hidden="true"></span> New document
  </button>

  <nav class="sections" aria-label="Library views">
    {#each sections as item}
      <button
        class:selected={section === item.id}
        aria-pressed={section === item.id}
        onclick={() => section = item.id}
      >
        <span class="icon {item.icon}" aria-hidden="true"></span>{item.name}
      </button>
    {/each}
  </nav>

  <div class="library-list">
    <label class="library-search">
      <span class="icon search" aria-hidden="true"></span>
      <input type="search" placeholder="Filter by title" aria-label="Filter titles" bind:value={query} />
    </label>
    <ul class="entries" aria-label={sections.find(item => item.id === section)?.name}>
      {#each groups as { project, chapters } (project.id)}
        {@const open = expanded[project.id] ?? (currentProject === project.id || !!query.trim())}
        <li class="project-group">
          <div class="project-row">
            <button class="project-expand" aria-expanded={open} aria-controls={`chapters-${project.id}`} onclick={() => expanded[project.id] = !open} title={project.title}>
              <span class="icon {open ? 'down' : 'library'}" aria-hidden="true"></span>
              <span class="entry-name">{project.title}</span>
            </button>
            <button class="quiet-button icon-button" aria-label={`Manage ${project.title}`} onclick={() => onproject(project.id)} disabled={busy}><span class="icon more" aria-hidden="true"></span></button>
          </div>
          <ul id={`chapters-${project.id}`} class="project-chapters" hidden={!open}>
            {#each chapters as chapter (chapter.id)}
              {@render documentRow(chapter)}
            {:else}
              <li class="empty-list">No chapters yet.</li>
            {/each}
          </ul>
        </li>
      {/each}
      {#if groups.length && filtered.length}<li class="empty-list">Loose drafts</li>{/if}
      {#each filtered as doc (doc.id)}
        {@render documentRow(doc)}
      {:else}
        {#if !groups.length}<li class="empty-list">{emptyText}</li>{/if}
      {/each}
    </ul>
  </div>

  <div class="sidebar-bottom">
    <button class="quiet-button import-button" onclick={onimport} disabled={busy}>
      <span class="icon import" aria-hidden="true"></span> Import file
    </button>
    <button class="quiet-button import-button" onclick={() => onproject()} disabled={busy}>
      <span class="icon library" aria-hidden="true"></span> New project
    </button>
  </div>
</aside>

<style>
  .sidebar {
    width: var(--sidebar-width);
    flex: 0 0 var(--sidebar-width);
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    min-height: 0;
    background: var(--side);
    border-inline-end: 1px solid var(--line);
    padding: var(--space-5) var(--space-4) var(--space-3);
  }
  .wordmark {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--ink);
    font-size: 15px;
    font-weight: 660;
    letter-spacing: -0.025em;
    padding-inline: 2px;
    margin-bottom: 5px;
  }
  .project-row { display: flex; align-items: center; gap: 2px; }
  .project-expand { padding: 5px 7px; flex: 1; min-width: 0; min-height: 33px; border-radius: var(--radius); }
  .project-expand:hover { background: var(--hover); }
  .project-chapters { list-style: none; margin: 0; padding-inline-start: 11px; }
  .mark {
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: #ddcfff;
    background: #372d50;
    display: grid;
    align-content: center;
    gap: 3px;
    padding: 7px 6px 7px 8px;
  }
  .mark i { height: 1.5px; border-radius: 2px; background: currentColor; }
  .mark i:nth-child(2) { width: 76%; }
  .mark i:nth-child(3) { width: 48%; }
  .new-button {
    justify-content: center;
    height: 37px;
    border: 1px solid var(--accent-line);
    border-radius: var(--radius);
    background: var(--accent-fill);
    color: var(--accent-ink);
    font-weight: 640;
  }
  .new-button:hover { background: var(--accent-hover); }
  .new-button .icon { width: 14px; height: 14px; }
  .sections { display: grid; gap: 2px; }
  .sections button {
    padding: 6px 9px;
    min-height: 33px;
    text-align: start;
    border-radius: var(--radius);
    color: var(--muted);
  }
  .sections button:hover, .sections .selected { background: var(--hover); color: var(--ink); }
  .sections .selected .icon { color: var(--accent); }
  .library-list {
    border-top: 1px solid var(--line);
    padding-top: var(--space-4);
    display: flex;
    min-height: 0;
    flex: 1;
    flex-direction: column;
    gap: var(--space-3);
  }
  .library-search {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 0 8px;
    border: 1px solid var(--line);
    border-radius: var(--radius);
    color: var(--muted);
    min-height: 32px;
  }
  .library-search:focus-within { border-color: var(--focus-ring); }
  .library-search input { width: 100%; border: 0; padding: 5px 0; background: transparent; color: var(--ink); }
  .library-search input:focus-visible { outline: none; }
  .entries { overflow-y: auto; min-height: 0; list-style: none; margin: 0 -4px; padding: 2px 4px; }
  .entries li { margin-bottom: 3px; border-radius: var(--radius); }
  .entries .current { background: var(--accent-soft); box-shadow: inset 2px 0 var(--accent); }
  .entry, .archived-entry { min-height: 45px; width: 100%; padding: 6px 9px; border-radius: var(--radius); }
  .entry:hover { background: var(--hover); }
  .current .entry:hover { background: var(--accent-hover-soft); }
  .entry > .icon { color: var(--muted); }
  .current .entry > .icon, .entry .entry-star { color: var(--accent); }
  .entry-copy { display: grid; gap: 2px; flex: 1; text-align: start; min-width: 0; }
  .entry-name { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 560; }
  .entry-format { font-size: 11px; color: var(--muted); }
  .archived-entry { display: flex; justify-content: space-between; align-items: center; gap: 8px; }
  .restore { color: var(--accent); padding: 4px 5px; border-radius: var(--radius); }
  .restore:hover { background: var(--hover); }
  .empty-list { padding: 7px 8px; color: var(--muted); font-size: 12px; }
  .sidebar-bottom { border-top: 1px solid var(--line); padding-top: var(--space-2); }
  .import-button { width: 100%; justify-content: flex-start; }
</style>
