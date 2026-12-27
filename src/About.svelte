<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { version } from '../src-tauri/tauri.conf.json';
  import icon from '../src-tauri/icons/128x128.png';

  let checking = $state(false);
  let status = $state('');
  let linkFailed = $state(false);

  async function check() {
    checking = true;
    status = 'Checking GitHub…';
    try {
      const result = await invoke<{ latest: string; available: boolean }>('check_for_updates');
      status = result.available
        ? `Dayboard v${result.latest} is available. Open GitHub to download it.`
        : 'Dayboard is up to date.';
    } catch {
      status = 'Could not check for updates. Try again or view the latest release on GitHub.';
    } finally {
      checking = false;
    }
  }

  async function releases() {
    linkFailed = false;
    try {
      await invoke('open_releases');
    } catch {
      linkFailed = true;
    }
  }
</script>

<div class="identity">
  <img src={icon} alt="" width="52" height="52" />
  <div>
    <h3>Dayboard</h3>
    <span class="muted">Version {version} · MIT license</span>
  </div>
</div>
<p>Plan your day, organize projects and track habits. Your planner data stays on this device, and no account is required.</p>
<div class="updates">
  <h3>Software updates</h3>
  <p class="muted">Dayboard checks GitHub only when you ask. You choose when to download and install updates.</p>
  <div class="actions">
    <button type="button" class="primary" disabled={checking} onclick={check}>Check for updates</button>
    <button type="button" onclick={releases}>View release on GitHub ↗</button>
  </div>
  <p role="status">{status}</p>
  {#if linkFailed}
    <p role="alert">Open this address in your browser: https://github.com/MohammadAli06/Dayboard/releases/latest</p>
  {/if}
</div>

<style>
  .identity, .actions { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  h3 { margin: 0 0 4px; }
  .updates { margin-top: 20px; padding-top: 18px; border-top: 1px solid var(--border); }
  p { line-height: 1.5; overflow-wrap: anywhere; }
</style>
