<script lang="ts">
  let { minutes, target, count, draftId, disabled, onminutes, ongoal }: {
    minutes: number;
    target: number;
    count: number;
    draftId?: string;
    disabled: boolean;
    onminutes: (minutes: number) => void;
    ongoal: (words: number) => void;
  } = $props();

  const minute = 60_000;
  let dialog: HTMLDialogElement;
  let duration = $state<number>();
  let deadline = $state<number | null>(null);
  let remaining = $state<number | null>(null);
  let goalInput = $state<number>();
  let goal = $state<number | null>(null);
  let progress = $state(0);
  const writing = new Map<string, { start: number; current: number }>();
  const number = new Intl.NumberFormat();
  const running = $derived(deadline !== null);
  const paused = $derived(!running && remaining !== null && remaining > 0);
  const finished = $derived(remaining === 0);
  const seconds = $derived(Math.ceil((remaining ?? (duration ?? minutes) * minute) / 1000));
  const time = $derived(`${String(Math.floor(seconds / 60)).padStart(2, '0')}:${String(seconds % 60).padStart(2, '0')}`);

  $effect(() => {
    const end = deadline;
    if (end === null) return;

    const update = () => {
      remaining = Math.max(0, end - Date.now());
      if (remaining === 0) deadline = null;
    };

    const ticker = window.setInterval(update, 1000);
    document.addEventListener('visibilitychange', update);
    return () => {
      window.clearInterval(ticker);
      document.removeEventListener('visibilitychange', update);
    };
  });

  $effect(() => {
    if (goal === null || !draftId) return;
    const start = writing.get(draftId)?.start ?? count;
    writing.set(draftId, { start, current: count });
    let net = 0;
    for (const entry of writing.values()) net += entry.current - entry.start;
    progress = Math.max(0, net);
  });

  export function show() {
    if (disabled || dialog.open) return;
    if (!running && !paused) duration = minutes;
    if (goal === null) goalInput = target;
    dialog.showModal();
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (deadline !== null) {
      remaining = Math.max(0, deadline - Date.now());
      deadline = null;
      return;
    }

    if (!paused) {
      if (duration === undefined || !Number.isInteger(duration) || duration < 1 || duration > 120) return;
      if (duration !== minutes) onminutes(duration);
      remaining = duration * minute;
    }
    deadline = Date.now() + (remaining ?? 0);
    dialog.close();
  }

  function reset() {
    deadline = null;
    remaining = null;
    duration = minutes;
  }

  function startGoal(event: SubmitEvent) {
    event.preventDefault();
    if (goalInput === undefined || !Number.isInteger(goalInput) || goalInput < 1 || goalInput > 100_000) return;
    if (target !== goalInput) ongoal(goalInput);
    writing.clear();
    if (draftId) writing.set(draftId, { start: count, current: count });
    progress = 0;
    goal = goalInput;
    dialog.close();
  }

  function clearGoal() {
    writing.clear();
    goal = null;
    progress = 0;
    goalInput = target;
  }
</script>

<button class="quiet-button timer-button" class:finished title="Writing timer" aria-label="Writing timer"
  aria-haspopup="dialog" {disabled} onclick={show}>
  <span class="icon clock" aria-hidden="true"></span>
  {#if remaining !== null}<span aria-hidden="true">{finished ? 'Done' : time}</span>{/if}
  {#if remaining === null && goal !== null}<span class="goal-chip" aria-hidden="true">{number.format(progress)}/{number.format(goal)}</span>{/if}
</button>
<span class="visually-hidden" role="status">{finished ? 'Writing session complete.' : ''}</span>

<dialog bind:this={dialog} aria-labelledby="writing-timer-heading">
  <form onsubmit={submit}>
    <div class="dialog-heading">
      <h2 id="writing-timer-heading">Writing timer</h2>
      <button class="quiet-button icon-button" type="button" aria-label="Close writing timer" onclick={() => dialog.close()}>
        <span class="icon cross" aria-hidden="true"></span>
      </button>
    </div>

    {#if running || paused || finished}
      <div class="countdown" role="timer" aria-label="Time remaining">{time}</div>
    {/if}
    {#if paused || finished}
      <p class="timer-note">{paused ? 'Paused' : 'Session complete'}</p>
    {/if}
    {#if !running && !paused}
      <label class="duration">
        <span>Duration (minutes)</span>
        <input type="number" min="1" max="120" step="1" required bind:value={duration} />
      </label>
    {/if}

    <div class="dialog-actions">
      {#if remaining !== null}
        <button class="quiet-button" type="button" onclick={reset}>Reset</button>
      {/if}
      <button class="quiet-button timer-action" type="submit">{running ? 'Pause' : paused ? 'Resume' : 'Start'}</button>
    </div>
  </form>
  <section class="goal-panel" aria-labelledby="word-goal-heading">
    <h3 id="word-goal-heading">Session word goal</h3>
    {#if goal === null}
      <form class="goal-form" onsubmit={startGoal}>
        <label><span>Target words</span><input type="number" min="1" max="100000" step="1" required bind:value={goalInput} /></label>
        <button class="quiet-button bordered" type="submit">Start word goal</button>
      </form>
    {:else}
      <p>{number.format(progress)} of {number.format(goal)} words added{progress >= goal ? ' · Goal reached' : ''}</p>
      <progress aria-label="Session word goal progress" max={goal} value={Math.min(progress, goal)}></progress>
      <div class="dialog-actions"><button class="quiet-button" type="button" onclick={clearGoal}>End word goal</button></div>
    {/if}
  </section>
</dialog>

<style>
  .timer-button {
    min-width: 32px;
    padding-inline: 7px;
    gap: 4px;
    font-variant-numeric: tabular-nums;
  }
  .timer-button.finished { color: var(--success); }
  .duration { display: flex; align-items: center; justify-content: space-between; gap: 16px; margin: 15px 0 20px; }
  .duration input, .goal-form input { width: 90px; min-height: 30px; padding: 5px 8px; border: 1px solid var(--line-strong); border-radius: var(--radius); background: var(--field); }
  .countdown { margin: 14px 0; text-align: center; font-size: 38px; font-variant-numeric: tabular-nums; }
  .timer-note { margin: -6px 0 15px; text-align: center; color: var(--muted); }
  .timer-action { background: var(--accent-fill); color: var(--accent-ink); }
  .timer-action:hover:not(:disabled) { background: var(--accent-hover); }
  .goal-panel { border-top: 1px solid var(--line); margin-top: 16px; padding-top: 13px; }
  .goal-panel h3 { font-size: 13px; margin: 0 0 8px; }
  .goal-panel p { color: var(--muted); margin: 8px 0; }
  .goal-panel progress { width: 100%; accent-color: var(--accent); }
  .goal-panel .dialog-actions { margin-top: 6px; }
  .goal-form, .goal-form label { display: flex; align-items: center; gap: 8px; flex-wrap: wrap; }
  .goal-form { justify-content: space-between; }
  .goal-chip { white-space: nowrap; }
  @media (max-width: 490px) { .goal-chip { display: none; } }
</style>
