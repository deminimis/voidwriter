<script lang="ts">
  import { markdownHeadings } from './outline';
  import type { Draft, Project, Summary } from './desktop';

  let { draft, project, chapters, onopen, onjump, onclose }: {
    draft: Draft | null;
    project: Project | undefined;
    chapters: Summary[];
    onopen: (id: string) => void;
    onjump: (offset: number) => void;
    onclose: () => void;
  } = $props();

  let section = $state<'headings' | 'chapters'>('headings');
  const headings = $derived(section === 'headings' && draft?.summary.format === 'markdown' ? markdownHeadings(draft.text) : []);
</script>

<aside class="outline-pane" id="writing-outline" aria-label="Writing outline">
  <div class="outline-controls">
    <div class="outline-tabs" role="group" aria-label="Outline views">
      <button class="quiet-button" aria-pressed={section === 'headings'} onclick={() => section = 'headings'}>Headings</button>
      <button class="quiet-button" aria-pressed={section === 'chapters'} onclick={() => section = 'chapters'}>Chapters</button>
    </div>
    <button class="quiet-button icon-button" aria-label="Close outline" title="Close outline" onclick={onclose}><span class="icon cross" aria-hidden="true"></span></button>
  </div>
  {#if section === 'headings'}
    <ul aria-label="Markdown headings">
      {#each headings as heading (heading.offset)}
        <li><button title={heading.text} style:--indent={`${Math.min(heading.level - 1, 4) * 9}px`} onclick={() => onjump(heading.offset)}>{heading.text}</button></li>
      {:else}
        <li class="outline-empty">{draft?.summary.format === 'text' ? 'Headings are available in Markdown drafts.' : 'No headings yet.'}</li>
      {/each}
    </ul>
  {:else}
    {#if project}<p class="outline-project">{project.title}</p>{/if}
    <ol aria-label="Project chapters">
      {#each chapters as chapter, index (chapter.id)}
        <li><button title={chapter.title} aria-current={chapter.id === draft?.summary.id ? 'true' : undefined} onclick={() => onopen(chapter.id)}>
          <span class="chapter-number" aria-hidden="true">{index + 1}</span><span class="chapter-title">{chapter.title}</span>
        </button></li>
      {:else}
        <li class="outline-empty">{project ? 'No chapters yet.' : 'Open a chapter to see its project outline.'}</li>
      {/each}
    </ol>
  {/if}
</aside>

<style>
  .outline-pane { width: 205px; flex: 0 0 205px; min-height: 0; overflow: auto; background: var(--side); border-inline-start: 1px solid var(--line); padding: 10px; }
  .outline-controls, .outline-tabs { display: flex; align-items: center; gap: 3px; }
  .outline-controls { justify-content: space-between; margin-bottom: 9px; }
  .outline-controls button { padding-inline: 5px; }
  ul, ol { display: grid; gap: 2px; padding: 2px; margin: 0; list-style: none; }
  li { min-width: 0; }
  li button { display: block; width: 100%; min-height: 30px; text-align: start; padding: 6px 7px; padding-inline-start: calc(7px + var(--indent, 0px)); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; border-radius: var(--radius); }
  li button:hover, li button[aria-current] { background: var(--hover); }
  li button[aria-current] { color: var(--accent-ink); }
  .outline-empty, .outline-project { color: var(--muted); padding: 6px; margin: 0; overflow-wrap: anywhere; }
  .chapter-number { margin-inline-end: 7px; color: var(--muted); font-variant-numeric: tabular-nums; }
  @media (max-width: 900px) { .outline-pane { position: absolute; z-index: 5; inset: 53px 0 0 auto; box-shadow: var(--shadow); } }
</style>
