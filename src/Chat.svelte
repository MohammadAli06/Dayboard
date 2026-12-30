<script lang="ts">
  import { localInput } from './lib/dates';
  import { dispatch, type Reminder, type Run } from './lib/api';
  let saved = $state('');
  let reminder = $state<Reminder | null>(null);
  import { tick } from 'svelte';
  import {
    askProvider,
    supportsVoiceTyping,
    startVoiceTyping,
    providerNames,
    type Draft,
    type Provider,
  } from './lib/api';
  let {
    run,
    timezone,
    providers,
    voiceTyping,
    configure,
    apply,
    busy,
    error,
  }: {
    run: Run;
    timezone: string;
    providers: Provider[];
    voiceTyping: boolean;
    configure: () => void;
    apply: (draft: Draft) => Promise<boolean>;
    busy: boolean;
    error: string;
  } = $props();
  let selected = $state<Provider>();
  let provider = $derived(
    selected && providers.includes(selected) ? selected : providers[0],
  );
  let message = $state('');
  let pending = $state(false);
  let problem = $state('');
  let draft = $state<Draft | null>(null);
  let turns = $state<{ role: string; text: string; proposal?: Draft | null }[]>(
    [],
  );
  let log: HTMLDivElement;
  let generation = 0;
  let composer = $state<HTMLTextAreaElement>();
  let opening = $state(false);
  let voiceHint = $state(false);
  async function dictate() {
    if (!voiceTyping) return configure();
    if (!composer || opening || pending || busy) return;
    const current = generation;
    opening = true;
    problem = '';
    composer.focus();
    try {
      await startVoiceTyping();
      if (generation === current) voiceHint = true;
    } catch (e) {
      if (generation === current) problem = String(e);
    } finally {
      opening = false;
    }
  }
  function reset() {
    saved = '';
    reminder = null;
    voiceHint = false;
    generation++;
    turns = [];
    draft = null;
    problem = '';
    message = '';
    pending = false;
  }
  $effect(() => {
    if (selected && !providers.includes(selected)) {
      selected = undefined;
      reset();
    }
  });
  async function bottom() {
    await tick();
    if (log) log.scrollTop = log.scrollHeight;
  }
  async function send() {
    if (pending || busy || !message.trim()) return;
    if (/^remind\s+me\b/i.test(message.trim())) {
      pending = true;
      problem = '';
      const version = generation;
      try {
        const result = await dispatch({
          command: 'parse_reminder',
          input: { text: message.trim() },
        });
        if (version === generation && result.type === 'reminder') {
          reminder = result.data;
          await bottom();
        }
      } catch (e) {
        if (version === generation) problem = String(e);
      } finally {
        if (version === generation) pending = false;
      }
      return;
    }
    if (!provider) {
      problem = 'Set up a provider for other messages.';
      return;
    }
    selected = provider;
    const current = generation;
    const turn = { role: 'You', text: message.trim() };
    pending = true;
    problem = '';
    try {
      const reply = await askProvider(
        provider,
        JSON.stringify([...turns, turn]),
      );
      if (current !== generation) return;
      turns.push(turn, {
        role: providerNames[provider],
        text: reply.message,
        proposal: reply.draft,
      });
      draft = reply.draft;
      message = '';
      voiceHint = false;
      await bottom();
    } catch (e) {
      if (current === generation) problem = String(e);
    } finally {
      if (current === generation) pending = false;
    }
  }
  async function approve() {
    if (!draft || pending || busy) return;
    const current = generation;
    if ((await apply(draft)) && generation === current) {
      draft = null;
      turns.push({ role: 'Dayboard', text: 'Saved to your workspace.' });
      await bottom();
    }
  }
</script>

<section class="chat" aria-label="AI Chat">
  <div class="section-title">
    <h2>AI Chat</h2>
    <button onclick={configure}>Providers</button>
    {#if provider}
      <select
        aria-label="Chat provider"
        value={provider}
        disabled={pending || busy}
        onchange={(e) => {
          reset();
          selected = e.currentTarget.value as Provider;
        }}
      >
        {#each providers as id (id)}<option value={id}
            >{providerNames[id]}</option
          >{/each}
      </select>
      <button onclick={reset} disabled={pending || busy}>New chat</button>
    {/if}
  </div>
  <div class="history" role="log" bind:this={log}>
    {#if !turns.length}
      <div class="intro">
        <div class="spark">&#10022;</div>
        <h2>What are you working on?</h2>
        {#if provider}
          <p>
            Describe a project or paste a list. Review the draft before saving.
          </p>
          <button
            onclick={() =>
              (message =
                'Create a coding project called Portfolio with tasks for design, development and launch.')}
            >Plan a portfolio project</button
          >
          <button
            onclick={() =>
              (message =
                'Add two tasks for tomorrow: buy groceries and call the dentist.')}
            >Add tasks for tomorrow</button
          >
        {:else}
          <p>Reminders work offline. Connect a provider for other messages.</p>
          <button class="primary" onclick={configure}>Set up providers</button>
        {/if}
      </div>
    {/if}
    {#each turns as turn, i (i)}
      <article class:mine={turn.role === 'You'}>
        <strong>{turn.role}</strong>
        <p>{turn.text}</p>
      </article>
    {/each}
    {#if draft}
      <div class="panel">
        <div class="eyebrow">REVIEW BEFORE SAVING</div>
        {#each draft.projects as project, i (i)}
          <h3>New project ? {project.name} <small>({project.kind})</small></h3>
          <ul>
            {#each project.tasks as task, j (j)}<li>{task}</li>{/each}
          </ul>
        {/each}
        {#if draft.tasks.length}<h3>Standalone tasks</h3>
          <ul>
            {#each draft.tasks as task, i (i)}<li>{task}</li>{/each}
          </ul>{/if}
        <button class="primary" disabled={busy || pending} onclick={approve}
          >Save to Dayboard</button
        >
        <button
          disabled={busy || pending}
          onclick={() => {
            draft = null;
            turns.push({ role: 'Dayboard', text: 'Draft discarded.' });
          }}>Discard</button
        >
      </div>
    {/if}
  </div>
  {#if saved}<p role="status">{saved}</p>{/if}
  {#if reminder}
    <article>
      <strong>{reminder.title}</strong>
      <p>
        {localInput(reminder.at, timezone).replace('T', ' · ')} · {timezone}
      </p>
      <button
        class="primary"
        disabled={busy}
        onclick={async () => {
          if (
            reminder &&
            (await run({
              command: 'create_reminders',
              input: {
                title: reminder.title,
                times: [localInput(reminder.at, timezone)],
                task_id: null,
              },
            }))
          ) {
            reminder = null;
            message = '';
            saved = 'Reminder saved locally.';
          }
        }}>Save reminder</button
      >
      <button onclick={() => (reminder = null)}>Cancel</button>
    </article>
  {/if}
  <small
    >Local reminder · Try “Remind me to leave for the dentist tomorrow at 4 PM.”</small
  >
  {#if pending && provider}<p role="status">
      Waiting for {providerNames[provider]}?
    </p>{/if}
  {#if problem || error}<p class="error" role="alert">
      {problem || error}
    </p>{/if}
  <form
    onsubmit={(e) => {
      e.preventDefault();
      void send();
    }}
  >
    <textarea
      bind:this={composer}
      oninput={() => {
        saved = '';
        reminder = null;
        problem = '';
      }}
      aria-label="Message"
      rows="3"
      placeholder={provider
        ? 'Ask for a plan or set a reminder'
        : 'Remind me to…'}
      bind:value={message}
      disabled={pending}
      onkeydown={(e) => {
        if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) {
          e.preventDefault();
          void send();
        }
      }}
    ></textarea>
    {#if supportsVoiceTyping()}
      <button
        type="button"
        class="mic"
        disabled={pending || busy || opening}
        aria-label={voiceTyping ? 'Dictate message' : 'Set up voice typing'}
        title={voiceTyping
          ? 'Dictate with Windows voice typing'
          : 'Enable voice typing in Preferences'}
        onclick={dictate}
      >
        <svg
          aria-hidden="true"
          width="21"
          height="21"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
        >
          <rect x="9" y="2" width="6" height="12" rx="3" />
          <path d="M5 10a7 7 0 0 0 14 0M12 17v5M8 22h8" />
        </svg>
      </button>
    {/if}
    <button class="primary" disabled={pending || busy || !message.trim()}
      >Send</button
    >
  </form>
  {#if voiceHint && voiceTyping}
    <small role="status"
      >Stop with the Windows mic or Win+H. If dictation is unavailable, check
      Microphone and Speech in Windows privacy settings.</small
    >
  {/if}
  {#if provider}<small
      >Other messages share this conversation with {providerNames[provider]}.
      Its tools and external services may process or store it. Changing provider
      clears this chat.</small
    >
  {/if}
</section>

<style>
  .chat {
    display: flex;
    flex-direction: column;
    gap: 14px;
    max-width: 860px;
    margin: auto;
    min-height: 65vh;
  }
  .section-title {
    flex-wrap: wrap;
    gap: 8px;
  }
  h2 {
    margin-right: auto;
  }
  .history {
    overflow: auto;
    max-height: 55vh;
    flex: 1 0 auto;
    overflow-wrap: anywhere;
    padding: 5px;
  }
  .intro {
    text-align: center;
    padding: 6vh 0;
  }
  .intro button {
    margin: 5px;
    border: 1px solid var(--border);
  }
  .spark,
  strong {
    color: var(--accent);
  }
  .spark {
    font-size: 32px;
  }
  article {
    margin: 12px 0;
    padding: 14px 18px;
    border-radius: 14px;
    max-width: 88%;
    background: var(--surface);
  }
  article p {
    white-space: pre-wrap;
    line-height: 1.5;
    margin: 7px 0 0;
  }
  .mine {
    margin-left: auto;
    background: #28312c;
  }
  .panel {
    padding: 20px;
  }
  li {
    margin: 8px 0;
  }
  form {
    display: flex;
    align-items: end;
    gap: 12px;
    padding: 12px;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 14px;
  }
  .mic {
    display: grid;
    place-items: center;
    width: 40px;
    height: 40px;
    border: 1px solid var(--border);
    border-radius: 50%;
    color: var(--accent);
  }
  textarea {
    flex: 1;
    min-width: 0;
    resize: vertical;
    font: inherit;
    background: transparent;
    border: 0;
    color: inherit;
    padding: 8px;
  }
  small,
  .intro p {
    color: var(--muted);
    line-height: 1.6;
  }
</style>
