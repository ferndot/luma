<script lang="ts">
  import { untrack } from 'svelte'
  import NetworkPanel from './NetworkPanel.svelte'
  import Button from './Button.svelte'
  import type { LeproView } from '../api'

  let {
    hasKey,
    keyStatus,
    onsave,
    subnets,
    onadd,
    onremove,
    lepro,
    onlepro,
    onforget,
  }: {
    hasKey: boolean
    keyStatus: string
    onsave: (key: string) => Promise<boolean>
    subnets: string[]
    onadd: (subnet: string) => Promise<boolean>
    onremove: (subnet: string) => void
    lepro: LeproView
    onlepro: (account: string, password: string, region: string) => Promise<boolean>
    onforget: () => Promise<boolean>
  } = $props()

  const tabs = [
    { id: 'govee', label: 'Govee' },
    { id: 'lepro', label: 'Lepro' },
    { id: 'networks', label: 'Networks' },
  ] as const
  let tab = $state<(typeof tabs)[number]['id']>('govee')

  let key = $state('')
  let showKey = $state(false)

  // Saving an empty value removes the key.
  async function submit(e: SubmitEvent) {
    e.preventDefault()
    if (await onsave(key)) key = ''
  }

  // The account and region are remembered. The password is kept in Credential Manager, not in the settings file.
  let leproAccount = $state(untrack(() => lepro.settings.account))
  let leproRegion = $state(untrack(() => lepro.settings.region || 'na'))
  let leproPassword = $state('')

  async function leproSubmit(e: SubmitEvent) {
    e.preventDefault()
    if (await onlepro(leproAccount.trim(), leproPassword, leproRegion)) leproPassword = ''
  }
</script>

<section class="settings">
  <h2 class="section-title">Settings</h2>

  <div class="tabs" role="tablist">
    {#each tabs as t (t.id)}
      <button
        role="tab"
        id="settings-tab-{t.id}"
        aria-selected={tab === t.id}
        aria-controls="settings-panel"
        class:active={tab === t.id}
        onclick={() => (tab = t.id)}
      >
        {t.label}
      </button>
    {/each}
  </div>

  <div id="settings-panel" role="tabpanel" aria-labelledby="settings-tab-{tab}" class="panel">
    {#if tab === 'govee'}
      <div class="group">
        <h3>Govee API key</h3>
        <p class="muted">
          Lets Luma read each device's name from your Govee account. Create a key in the Govee Home app under
          Settings, then Apply for API Key. The key is stored in Windows Credential Manager on this computer.
        </p>

        <form class="key-row" onsubmit={submit}>
          <input
            type={showKey ? 'text' : 'password'}
            bind:value={key}
            placeholder={hasKey ? 'Key saved. Enter a new one to replace it' : 'Paste your API key'}
            aria-label="Govee API key"
            autocomplete="off"
            spellcheck="false"
          />
          <Button type="button" variant="ghost" onclick={() => (showKey = !showKey)}>
            {showKey ? 'Hide' : 'Show'}
          </Button>
          <Button type="submit" variant="primary" disabled={!key.trim()}>Save</Button>
        </form>

        <div class="row">
          <p class="muted">{hasKey ? 'A key is saved.' : 'No key saved.'} {keyStatus}</p>
          {#if hasKey}
            <Button variant="ghost" size="sm" onclick={() => onsave('')}>Remove key</Button>
          {/if}
        </div>
      </div>
    {:else if tab === 'lepro'}
      <div class="group">
        <h3>Lepro lamps (cloud)</h3>
        <p class="muted">
          Log in with your Lepro account to add B-series lamps such as the treble-clef lamp. Commands go through
          Lepro's cloud, so the internet is needed.
        </p>

        <form class="lepro-form" onsubmit={leproSubmit}>
          <input bind:value={leproAccount} placeholder="Lepro account email" aria-label="Lepro account" autocomplete="off" spellcheck="false" />
          <input type="password" bind:value={leproPassword} placeholder={lepro.password_saved ? 'Saved in Credential Manager. Leave blank to use it' : 'Password'} aria-label="Lepro password" autocomplete="off" />
          <select bind:value={leproRegion} aria-label="Lepro region">
            <option value="na">North America</option>
            <option value="eu">Europe</option>
            <option value="fe">Far East</option>
          </select>
          <div class="row">
            <p class="muted">{lepro.connected ? 'Connected.' : 'Not logged in.'} {lepro.password_saved ? 'Password saved.' : ''}</p>
            {#if lepro.password_saved}
              <Button variant="ghost" size="sm" onclick={() => onforget()}>Forget password</Button>
            {/if}
            <Button type="submit" variant="primary" disabled={!leproAccount.trim() || !(leproPassword || lepro.password_saved)}>
              Log in and add lamps
            </Button>
          </div>
        </form>
      </div>
    {:else}
      <div class="group">
        <h3>Networks</h3>
        <NetworkPanel {subnets} {onadd} {onremove} />
      </div>
    {/if}
  </div>
</section>

<style>
  .settings {
    padding: 16px;
    max-width: 640px;
    user-select: text;
  }
  .settings .section-title {
    margin-bottom: 12px;
  }
  .tabs {
    display: flex;
    gap: 4px;
    border-bottom: 1px solid var(--line);
    margin-bottom: 16px;
  }
  .tabs button {
    padding: 8px 14px;
    margin-bottom: -1px;
    border: none;
    border-bottom: 2px solid transparent;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-weight: 600;
    cursor: pointer;
  }
  .tabs button:hover { color: var(--text); }
  .tabs button.active {
    color: var(--text);
    border-bottom-color: var(--accent);
  }
  .panel {
    min-height: 200px;
  }
  .group {
    display: grid;
    gap: 8px;
  }
  h3 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  .key-row {
    display: flex;
    gap: 6px;
    margin-top: 4px;
  }
  .key-row input {
    flex: 1;
    min-width: 0;
    padding: 7px 9px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface);
    color: var(--text);
    font-family: ui-monospace, 'Cascadia Mono', Consolas, monospace;
  }
  .row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
  }
  .row p {
    margin: 0;
  }
  .lepro-form {
    display: grid;
    gap: 6px;
  }
  .lepro-form input,
  .lepro-form select {
    padding: 7px 9px;
    border: 1px solid var(--line);
    border-radius: 6px;
    background: var(--surface);
    color: var(--text);
    min-width: 0;
  }
</style>
