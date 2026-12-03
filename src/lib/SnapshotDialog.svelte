<script lang="ts">
  import { desktop, message, type Draft, type Snapshot } from './desktop';

  let { draft, onrestore }: {
    draft: Draft | null;
    onrestore: (draft: Draft) => Promise<void>;
  } = $props();

  const date = new Intl.DateTimeFormat(undefined, { dateStyle: 'medium', timeStyle: 'short' });
  const kinds = { manual: 'Checkpoint', automatic: 'Autosave checkpoint', beforeRestore: 'Before restore' };
  let dialog: HTMLDialogElement;
  let loading = $state(false);
  let working = $state(false);
  let error = $state('');
  let label = $state('');
  let history = $state<Snapshot[]>([]);
  let selected = $state('');
  let preview = $state<string | null>(null);
  let request = 0;
  let compared = $state(false);

  export function show() {
    if (!draft || dialog.open) return;
    label = '';
    error = '';
    history = [];
    selected = '';
    preview = null;
    compared = false;
    dialog.showModal();
    void reload(draft.summary.id);
  }

  async function reload(id: string) {
    const ticket = ++request;
    loading = true;
    try {
      const snapshots = await desktop.snapshots(id);
      if (ticket !== request) return;
      history = snapshots;
      if (snapshots[0]) await read(snapshots[0].id);
    } catch (failure) {
      if (ticket === request) error = message(failure);
    } finally {
      if (ticket === request) loading = false;
    }
  }

  async function read(id: string) {
    if (!draft) return;
    const ticket = ++request;
    selected = id;
    preview = null;
    error = '';
    loading = true;
    try {
      const text = await desktop.readSnapshot(draft.summary.id, id);
      if (ticket === request) preview = text;
    } catch (failure) {
      if (ticket === request) error = message(failure);
    } finally {
      if (ticket === request) loading = false;
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!draft || working) return;
    working = true;
    error = '';
    try {
      const snapshot = await desktop.makeSnapshot(draft.summary.id, label.trim() || null);
      history = [snapshot, ...history];
      label = '';
      await read(snapshot.id);
    } catch (failure) {
      error = message(failure);
    } finally {
      working = false;
    }
  }

  async function restore() {
    if (!draft || preview === null || working || loading) return;
    working = true;
    error = '';
    try {
      const restored = await desktop.restoreSnapshot(draft.summary.id, selected);
      dialog.close();
      await onrestore(restored);
    } catch (failure) {
      error = message(failure);
    } finally {
      working = false;
    }
  }
</script>

<dialog class="snapshot-dialog" bind:this={dialog} aria-labelledby="snapshot-heading"
  oncancel={event => { if (working) event.preventDefault(); }} onclose={() => ++request}>
  <div class="dialog-heading">
    <h2 id="snapshot-heading">Snapshots</h2>
    <button class="quiet-button icon-button" aria-label="Close snapshots" disabled={working} onclick={() => dialog.close()}><span class="icon cross" aria-hidden="true"></span></button>
  </div>
  <form class="snapshot-form" onsubmit={save}>
    <input placeholder="Checkpoint name (optional)" aria-label="Checkpoint name" maxlength="120" bind:value={label} disabled={working} />
    <button class="quiet-button bordered" type="submit" disabled={working || loading}>Save snapshot</button>
  </form>
  {#if error}<p class="danger-text" role="alert">{error}</p>{/if}
  {#if history.length}
    <div class="snapshot-content">
      <ul aria-label="Saved snapshots">
        {#each history as item (item.id)}
          <li><button aria-current={item.id === selected ? 'true' : undefined} disabled={working} onclick={() => read(item.id)}>
            <span>{item.label || kinds[item.kind]}</span>
            <small>{date.format(item.created)}</small>
          </button></li>
        {/each}
      </ul>
      <div class="previews" class:compared>
        {#if preview !== null}
          <div><h3>Snapshot</h3><pre>{preview || 'Empty draft'}</pre></div>
          {#if compared}<div><h3>Current draft</h3><pre>{draft?.text || 'Empty draft'}</pre></div>{/if}
        {:else if loading}
          <p role="status">Opening snapshot…</p>
        {/if}
      </div>
    </div>
    <div class="dialog-actions">
      <button class="quiet-button" aria-pressed={compared} onclick={() => compared = !compared} disabled={preview === null}>Compare</button>
      <button class="quiet-button" onclick={restore} disabled={preview === null || working || loading}>Restore snapshot</button>
    </div>
  {:else if !error}
    <p class="snapshot-empty" role="status">{loading ? 'Loading snapshots…' : 'No snapshots yet.'}</p>
  {/if}
</dialog>

<style>
  .snapshot-dialog { width: min(740px, calc(100% - 32px)); }
  .snapshot-form { display: flex; gap: 8px; margin: 12px 0; }
  .snapshot-form input { flex: 1; min-width: 0; }
  .snapshot-content { display: grid; grid-template-columns: minmax(108px, 25%) 1fr; gap: 10px; margin: 12px 0; }
  ul { list-style: none; margin: 0; padding: 2px; max-height: 40vh; overflow-y: auto; }
  li button { display: grid; text-align: start; width: 100%; padding: 6px 8px; border-radius: var(--radius); overflow-wrap: anywhere; gap: 3px; }
  li button:hover, li button[aria-current] { background: var(--hover); }
  small, .snapshot-empty { color: var(--muted); }
  .previews { display: grid; grid-template-columns: 1fr; min-width: 0; gap: 7px; }
  .previews.compared { grid-template-columns: repeat(2, minmax(0, 1fr)); }
  h3 { margin: 0 0 5px; font-size: 12px; color: var(--muted); }
  pre { min-height: 80px; max-height: 38vh; overflow: auto; margin: 0; padding: 9px; border: 1px solid var(--line); border-radius: var(--radius); white-space: pre-wrap; overflow-wrap: anywhere; font: 14px/1.45 Georgia, serif; }
  @media (max-width: 520px) {
    .previews.compared { grid-template-columns: 1fr; }
    .previews.compared pre { max-height: 17vh; min-height: 50px; }
  }
</style>
