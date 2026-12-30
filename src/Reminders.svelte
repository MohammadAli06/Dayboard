<script lang="ts">
  import { onMount } from 'svelte';
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { localInput } from './lib/dates';
  import type { Snapshot, Run } from './lib/api';
  let {
    snapshot,
    run,
    busy,
    initialTask = '',
    popup = false,
    today = false,
  }: {
    snapshot: Snapshot;
    run: Run;
    busy: boolean;
    initialTask?: string;
    popup?: boolean;
    today?: boolean;
  } = $props();
  let title = $state(''),
    times = $state(['']),
    task = $state(''),
    minutes = $state(15);
  onMount(() => {
    if (initialTask) {
      task = initialTask;
      title = snapshot.tasks.find((x) => x.id === task)?.title ?? '';
    }
  });
  let tz = $derived(snapshot.settings.timezone);
  let rows = $derived(
    (snapshot.reminders ?? []).filter(
      (r) =>
        r.pending ||
        (!popup && (!today || localInput(r.at, tz).startsWith(snapshot.today))),
    ),
  );
  async function save() {
    if (
      await run({
        command: 'create_reminders',
        input: { title, times: [...times], task_id: task || null },
      })
    ) {
      title = '';
      times = [''];
      task = '';
    }
  }
  async function act(id: string, snooze_min: number | null) {
    await run({
      command: 'reminder_action',
      input: { id, snooze_min, dry_run: false },
    });
  }
  $effect(() => {
    if (popup && !rows.length) void getCurrentWindow().hide();
  });
</script>

{#if !today || rows.length}
  <section class="travel" class:popup>
    {#if !popup && !today}
      <header>
        <h1>Reminders</h1>
        <p>
          Choose one or more times in {tz}. Keep Dayboard running in the tray.
        </p>
      </header>
      <form
        onsubmit={(e) => {
          e.preventDefault();
          void save();
        }}
      >
        <label
          >Remind me to<input
            required
            bind:value={title}
            placeholder="Leave for the dentist"
          /></label
        >
        <label
          >Linked task<select
            bind:value={task}
            onchange={(e) => {
              let t = snapshot.tasks.find(
                (t) => t.id === e.currentTarget.value,
              );
              if (t) title = t.title;
            }}
            ><option value="">Independent reminder</option
            >{#each snapshot.tasks.filter((t) => !['done', 'dropped'].includes(t.status)) as t (t.id)}<option
                value={t.id}>{t.title}</option
              >{/each}</select
          ></label
        >
        {#each times as time, i (i)}<div class="line">
            <label
              >Time {i + 1}<input
                required
                type="datetime-local"
                value={time}
                oninput={(e) => (times[i] = e.currentTarget.value)}
              /></label
            >{#if times.length > 1}<button
                type="button"
                onclick={() => times.splice(i, 1)}>Remove</button
              >{/if}
          </div>{/each}
        <div class="line">
          <button
            disabled={times.length >= 32}
            type="button"
            onclick={() => times.push('')}>+ Add another time</button
          ><button class="primary" disabled={busy}>Save reminders</button>
        </div>
      </form>
    {/if}
    <h2>
      {popup
        ? 'Dayboard · Reminder'
        : today
          ? 'Today’s reminders'
          : 'Upcoming reminders'}
    </h2>
    {#each rows as r (r.id)}
      <article>
        <div class="line">
          <strong>{r.title}</strong><small
            >{localInput(r.at, tz).replace('T', ' · ')}</small
          >
        </div>
        <div class="line">
          {#if r.pending}
            {#each [5, 10, 30] as m (m)}<button
                disabled={busy}
                onclick={() => act(r.id, m)}>Snooze {m}m</button
              >{/each}
            <input
              aria-label="Custom snooze minutes"
              type="number"
              min="1"
              max="10080"
              bind:value={minutes}
            /><button
              disabled={busy || !minutes}
              onclick={() => act(r.id, minutes)}>Snooze (min)</button
            >
          {/if}
          <button
            class:primary={r.pending}
            disabled={busy}
            onclick={() => act(r.id, null)}
            >{r.pending ? 'Dismiss' : 'Cancel reminder'}</button
          >
        </div>
      </article>
    {:else}<p>No reminders waiting.</p>{/each}
  </section>
{/if}

<style>
  .popup {
    padding: 18px;
    margin: 0;
  }
  .line input[type='number'] {
    width: 76px;
  }
</style>
