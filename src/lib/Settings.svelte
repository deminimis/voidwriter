<script lang="ts">
  import type { Preferences } from './desktop';

  let { preferences, onupdate }: {
    preferences: Preferences;
    onupdate: (patch: Partial<Preferences>, persist?: boolean) => void;
  } = $props();

  const ranges = [
    { key: 'fontSize', label: 'Body size', min: 12, max: 48, step: 1 },
    { key: 'titleFontSize', label: 'Title size', min: 18, max: 72, step: 1 },
    { key: 'lineHeight', label: 'Line height', min: 1.2, max: 2.2, step: 0.05 },
    { key: 'editorWidth', label: 'Content width', min: 280, max: 1440, step: 10 },
  ] as const;
  let section = $state<'appearance' | 'writing'>('appearance');
  let dialog: HTMLDialogElement;
  export function show() { dialog.showModal(); }
</script>

<dialog bind:this={dialog} aria-labelledby="settings-heading">
  <form method="dialog">
    <div class="dialog-heading">
      <h2 id="settings-heading">Writing preferences</h2>
      <button class="quiet-button icon-button" aria-label="Close preferences"><span class="icon cross" aria-hidden="true"></span></button>
    </div>
    <div class="settings-sections" role="group" aria-label="Preference sections">
      <button class="quiet-button" type="button" aria-pressed={section === 'appearance'} onclick={() => section = 'appearance'}>Appearance</button>
      <button class="quiet-button" type="button" aria-pressed={section === 'writing'} onclick={() => section = 'writing'}>Writing</button>
    </div>
    {#if section === 'appearance'}
      <div class="settings-fields">
        <label>
          <span>Theme</span>
          <select value={preferences.theme} onchange={event => onupdate({ theme: event.currentTarget.value as Preferences['theme'] })}>
            <option value="system">System</option>
            <option value="light">Light</option>
            <option value="paper">Paper</option>
            <option value="dark">Dark</option>
          </select>
        </label>
        <label>
          <span>Editor font</span>
          <select value={preferences.font} onchange={event => onupdate({ font: event.currentTarget.value as Preferences['font'] })}>
            <option value="serif">Serif</option>
            <option value="sans">Sans serif</option>
            <option value="mono">Monospace</option>
          </select>
        </label>
        <label>
          <span>Show document title</span>
          <input type="checkbox" checked={preferences.showTitle} onchange={event => onupdate({ showTitle: event.currentTarget.checked })} />
        </label>
        {#each ranges as range (range.key)}
          <label for={`preference-${range.key}`}>
            <span>{range.label}</span>
            <span class="range">
              <input id={`preference-${range.key}`} type="range" min={range.min} max={range.max} step={range.step}
                value={preferences[range.key]}
                disabled={range.key === 'titleFontSize' && !preferences.showTitle}
                oninput={event => onupdate({ [range.key]: event.currentTarget.valueAsNumber }, false)}
                onchange={event => onupdate({ [range.key]: event.currentTarget.valueAsNumber })} />
              <output for={`preference-${range.key}`}>{range.key === 'lineHeight' ? preferences.lineHeight.toFixed(2) : `${preferences[range.key]} px`}</output>
            </span>
          </label>
        {/each}
        <label>
          <span>Typing guide</span>
          <select value={preferences.typingGuide} onchange={event => onupdate({ typingGuide: Number(event.currentTarget.value) })}>
            <option value={0}>Off</option>
            <option value={1}>1 px</option>
            <option value={2}>2 px</option>
            <option value={3}>3 px</option>
          </select>
        </label>
      </div>
    {:else}
      <div class="settings-fields">
        <label>
          <span>Typewriter mode</span>
          <input type="checkbox" checked={preferences.typewriter} onchange={event => onupdate({ typewriter: event.currentTarget.checked })} />
        </label>
        <label>
          <span>Typewriter position</span>
          <select value={preferences.typewriterUpper ? 'upper' : 'center'} onchange={event => onupdate({ typewriterUpper: event.currentTarget.value === 'upper' })}>
            <option value="center">Center</option>
            <option value="upper">Upper third</option>
          </select>
        </label>
        <label>
          <span>Visible lines</span>
          <span class="range">
            <input type="range" min="0" max="40" step="1" value={preferences.focusLines} disabled={preferences.paragraphFocus}
              aria-label="Visible lines" aria-valuetext={preferences.focusLines ? String(preferences.focusLines) : 'Full page'}
              oninput={event => onupdate({ focusLines: event.currentTarget.valueAsNumber }, false)}
              onchange={event => onupdate({ focusLines: event.currentTarget.valueAsNumber })} />
            <output>{preferences.focusLines || 'Full page'}</output>
          </span>
        </label>
        <label>
          <span>Focus current paragraph</span>
          <input type="checkbox" checked={preferences.paragraphFocus} onchange={event => onupdate({ paragraphFocus: event.currentTarget.checked })} />
        </label>
        <label>
          <span>Outside focus area</span>
          <select value={preferences.contextMode} onchange={event => onupdate({ contextMode: event.currentTarget.value as Preferences['contextMode'] })}>
            <option value="show">Show</option>
            <option value="dim">Dim</option>
            <option value="hide">Hide</option>
          </select>
        </label>
        <label>
          <span>Spellcheck</span>
          <input type="checkbox" checked={preferences.spellcheck} onchange={event => onupdate({ spellcheck: event.currentTarget.checked })} />
        </label>
        <label>
          <span>Show status bar</span>
          <input type="checkbox" checked={preferences.showStatusBar} onchange={event => onupdate({ showStatusBar: event.currentTarget.checked })} />
        </label>
      </div>
    {/if}
  </form>
</dialog>

<style>
  .settings-sections { display: flex; gap: 4px; margin: 12px 0; padding-bottom: 9px; border-bottom: 1px solid var(--line); }
  .settings-fields { display: grid; gap: 9px; }
  label { display: grid; grid-template-columns: 1fr minmax(140px, 1.25fr); align-items: center; gap: 12px; min-height: 30px; }
  select { width: 100%; }
  .range { display: flex; align-items: center; gap: 10px; }
  .range input { width: 100%; min-width: 0; }
  output { min-width: 49px; text-align: end; color: var(--muted); font-variant-numeric: tabular-nums; }
  input[type="checkbox"] { justify-self: end; width: 17px; height: 17px; margin-inline-end: 1px; }
</style>
