<script lang="ts">
  import { onMount } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import type { Settings } from './lib/api';
  let { settings = $bindable(), present = $bindable(false) }: { settings: Settings; present: boolean } = $props();
  let key = $state(''),
    message = $state(''),
    busy = $state(false);
  async function update(action: string) {
    busy = true;
    message = '';
    try {
      if (action) {
        await invoke(action, action === 'set_google_routes_key' ? { key: key.trim() } : {});
        present = action === 'set_google_routes_key';
        key = '';
        return;
      }
      present = await invoke<boolean>('google_routes_status');
    } catch (e) {
      message = String(e);
    } finally {
      busy = false;
    }
  }
  onMount(() => {
    void update('');
  });
</script>

<h3>Google Routes</h3>
<p>
  Manual travel times work offline. Refreshing sends both addresses and travel
  mode to Google. Requests may count toward quota or billing.
</p>
<label class="provider-row"
  ><input type="checkbox" bind:checked={settings.google_routes_enabled} />Enable
  Google Routes</label
>
<label class="provider-row"
  ><input
    type="checkbox"
    disabled={!settings.google_routes_enabled}
    bind:checked={settings.travel_live_refresh}
  />Refresh car traffic once, 15 minutes before leaving</label
>
<label
  >Google Routes API key<input
    type="password"
    autocomplete="off"
    disabled={busy}
    spellcheck="false"
    placeholder={present ? 'Paste a replacement key' : 'Paste your own API key'}
    onkeydown={(event) => {
      if (event.key === 'Enter') {
        event.preventDefault();
        if (!busy && key.trim()) void update('set_google_routes_key');
      }
    }}
    bind:value={key}
  /></label
>
<small role="status"
  >{present ? 'Key saved' : 'No stored key'} · Windows Credential Manager · Key changes
  apply immediately.</small
>
<div>
  <button
    type="button"
    disabled={busy || !key.trim()}
    onclick={() => update('set_google_routes_key')}>{present ? 'Replace key' : 'Save key'}</button
  >
  <button
    type="button"
    disabled={busy || !present}
    onclick={() => update('clear_google_routes_key')}>Remove key</button
  >
</div>
<p>Use a key restricted to the Routes API. It stays out of planner exports and source code. To use it, enable Google Routes and select Save preferences.</p>
{#if message}<p role="alert">{message}</p>{/if}
