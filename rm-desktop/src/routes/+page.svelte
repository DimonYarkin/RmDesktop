<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { emit, listen } from '@tauri-apps/api/event';
  import { goto } from '$app/navigation';
  import { onMount } from 'svelte';

  interface AvailableIp {
    label: string;
    ip: string;
  }

  let availableIps = $state<AvailableIp[]>([]);
  let selectedIpIndex = $state(0);
  let localIp = $state('');
  let hostPort = $state('5900');
  let hostCode = $state('');
  let hostStatus = $state<'idle' | 'listening' | 'error'>('idle');
  let hostMessage = $state('');

  let clientHost = $state('');
  let clientPort = $state('5900');
  let clientCode = $state('');
  let clientStatus = $state<'idle' | 'connecting' | 'connected' | 'error'>('idle');
  let clientMessage = $state('');

  let copied = $state(false);

  onMount(async () => {
    availableIps = await invoke('get_available_ips');
    localIp = availableIps.length > 0 ? availableIps[0].ip : '127.0.0.1';
    hostCode = await invoke('generate_code');
  });

  function selectIp(index: number) {
    selectedIpIndex = index;
    localIp = availableIps[index].ip;
  }

  async function startHost() {
    hostStatus = 'error';
    hostMessage = '';
    try {
      const msg = await invoke<string>('start_host', {
        port: parseInt(hostPort),
        code: hostCode,
      });
      hostStatus = 'listening';
      hostMessage = msg;
    } catch (e) {
      hostStatus = 'error';
      hostMessage = String(e);
    }
  }

  async function stopHost() {
    try {
      await invoke('stop_host');
      hostStatus = 'idle';
      hostMessage = '';
    } catch (e) {
      hostMessage = String(e);
    }
  }

  async function connectToHost() {
    clientStatus = 'connecting';
    clientMessage = '';
    try {
      await invoke('connect_to_host', {
        host: clientHost,
        port: parseInt(clientPort),
        code: clientCode,
      });
      clientStatus = 'connected';
      goto('/remote');
    } catch (e) {
      clientStatus = 'error';
      clientMessage = String(e);
    }
  }

  async function copyIp() {
    await navigator.clipboard.writeText(`${localIp}:${hostPort}`);
    copied = true;
    setTimeout(() => (copied = false), 2000);
  }

  function regenerateCode() {
    invoke<string>('generate_code').then((c) => (hostCode = c));
  }
</script>

<div class="dashboard">
  <header class="header">
    <div class="logo">
      <div class="logo-icon">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect x="2" y="3" width="20" height="14" rx="2" />
          <path d="M8 21h8M12 17v4" />
        </svg>
      </div>
      <h1>RmDesktop</h1>
    </div>
    <span class="version">v0.1.0</span>
  </header>

  <div class="panels">
    <!-- Host Panel -->
    <div class="panel host-panel">
      <div class="panel-header">
        <div class="panel-icon host">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M2 12h20M12 2v20" />
            <rect x="2" y="2" width="20" height="20" rx="4" />
          </svg>
        </div>
        <div>
          <h2>Host</h2>
          <p class="panel-subtitle">Share your screen</p>
        </div>
      </div>

      <div class="status-row">
        <div class="status-dot" class:listening={hostStatus === 'listening'} class:error={hostStatus === 'error'}></div>
        <span class="status-text">
          {#if hostStatus === 'listening'}Listening{:else if hostStatus === 'error'}Error{:else}Ready{/if}
        </span>
      </div>

      {#if hostStatus === 'listening'}
        {#if availableIps.length > 1}
          <div class="ip-selector">
            {#each availableIps as ipOption, i}
              <button
                class="ip-chip"
                class:selected={i === selectedIpIndex}
                onclick={() => selectIp(i)}
              >
                <span class="ip-chip-label">{ipOption.label}</span>
                <span class="ip-chip-value">{ipOption.ip}:{hostPort}</span>
              </button>
            {/each}
          </div>
        {/if}

        <div class="ip-display">
          <div class="ip-value">{localIp}:{hostPort}</div>
          <button class="copy-btn" onclick={copyIp} title="Copy to clipboard">
            {#if copied}
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="var(--success)" stroke-width="2">
                <path d="M20 6L9 17l-5-5" />
              </svg>
            {:else}
              <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                <rect x="9" y="9" width="13" height="13" rx="2" />
                <path d="M5 15H4a2 2 0 01-2-2V4a2 2 0 012-2h9a2 2 0 012 2v1" />
              </svg>
            {/if}
          </button>
        </div>

        <div class="code-display">
          <span class="code-label">Connection code</span>
          <div class="code-value">{hostCode}</div>
        </div>
      {/if}

      <div class="form-group">
        <label for="host-port">Port</label>
        <input
          id="host-port"
          type="number"
          bind:value={hostPort}
          min="1024"
          max="65535"
          disabled={hostStatus === 'listening'}
        />
      </div>

      {#if hostStatus !== 'listening'}
        <button class="btn btn-primary" onclick={startHost}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polygon points="5 3 19 12 5 21 5 3" />
          </svg>
          Start Host
        </button>
      {:else}
        <button class="btn btn-danger" onclick={stopHost}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="6" y="6" width="12" height="12" rx="1" />
          </svg>
          Stop Host
        </button>
      {/if}

      {#if hostMessage && hostStatus !== 'listening'}
        <div class="message error">{hostMessage}</div>
      {/if}
    </div>

    <!-- Client Panel -->
    <div class="panel client-panel">
      <div class="panel-header">
        <div class="panel-icon client">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M17 21v-2a4 4 0 00-4-4H5a4 4 0 00-4 4v2" />
            <circle cx="9" cy="7" r="4" />
            <path d="M23 21v-2a4 4 0 00-3-3.87M16 3.13a4 4 0 010 7.75" />
          </svg>
        </div>
        <div>
          <h2>Connect</h2>
          <p class="panel-subtitle">Control a remote machine</p>
        </div>
      </div>

      <div class="form-group">
        <label for="client-host">Host IP</label>
        <input
          id="client-host"
          type="text"
          bind:value={clientHost}
          placeholder="e.g. 203.0.113.42"
        />
      </div>

      <div class="form-row">
        <div class="form-group">
          <label for="client-port">Port</label>
          <input
            id="client-port"
            type="number"
            bind:value={clientPort}
            min="1024"
            max="65535"
          />
        </div>
        <div class="form-group">
          <label for="client-code">Code</label>
          <input
            id="client-code"
            type="text"
            bind:value={clientCode}
            placeholder="6-char code"
            maxlength="6"
          />
        </div>
      </div>

      <button
        class="btn btn-accent"
        onclick={connectToHost}
        disabled={clientStatus === 'connecting' || !clientHost || !clientCode}
      >
        {#if clientStatus === 'connecting'}
          <div class="spinner"></div>
          Connecting...
        {:else}
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M15 3h4a2 2 0 012 2v14a2 2 0 01-2 2h-4M10 17l5-5-5-5M13.8 12H3" />
          </svg>
          Connect
        {/if}
      </button>

      {#if clientMessage}
        <div class="message" class:error={clientStatus === 'error'}>{clientMessage}</div>
      {/if}
    </div>
  </div>
</div>

<style>
  .dashboard {
    position: relative;
    z-index: 1;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    padding: 24px 32px;
    gap: 24px;
  }

  .header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .logo {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .logo-icon {
    width: 40px;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--accent-glow);
    border: 1px solid rgba(6, 182, 212, 0.3);
    border-radius: var(--radius-md);
    color: var(--accent);
  }

  .logo h1 {
    font-size: 20px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }

  .version {
    font-size: 12px;
    color: var(--text-muted);
    font-family: var(--font-mono);
  }

  .panels {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 20px;
    flex: 1;
    min-height: 0;
  }

  .panel {
    background: var(--bg-glass);
    backdrop-filter: blur(20px);
    -webkit-backdrop-filter: blur(20px);
    border: 1px solid var(--border-glass);
    border-radius: var(--radius-lg);
    padding: 24px;
    display: flex;
    flex-direction: column;
    gap: 16px;
    transition: border-color 0.2s;
  }

  .panel:hover {
    border-color: var(--border-hover);
  }

  .panel-header {
    display: flex;
    align-items: center;
    gap: 14px;
  }

  .panel-icon {
    width: 44px;
    height: 44px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: var(--radius-md);
  }

  .panel-icon.host {
    background: var(--accent-glow);
    border: 1px solid rgba(6, 182, 212, 0.2);
    color: var(--accent);
  }

  .panel-icon.client {
    background: rgba(139, 92, 246, 0.12);
    border: 1px solid rgba(139, 92, 246, 0.2);
    color: #A78BFA;
  }

  .panel-header h2 {
    font-size: 16px;
    font-weight: 600;
  }

  .panel-subtitle {
    font-size: 13px;
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .status-row {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--text-muted);
    transition: background 0.3s;
  }

  .status-dot.listening {
    background: var(--success);
    box-shadow: 0 0 8px var(--success-glow);
    animation: pulse 2s infinite;
  }

  .status-dot.error {
    background: var(--danger);
    box-shadow: 0 0 8px var(--danger-glow);
  }

  .status-text {
    font-size: 13px;
    color: var(--text-secondary);
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.5; }
  }

  .ip-selector {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }

  .ip-chip {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 14px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--border-glass);
    border-radius: var(--radius-md);
    cursor: pointer;
    transition: all 0.2s;
    color: var(--text-secondary);
    font-family: inherit;
    font-size: 13px;
  }

  .ip-chip:hover {
    background: rgba(6, 182, 212, 0.06);
    border-color: rgba(6, 182, 212, 0.2);
  }

  .ip-chip.selected {
    background: rgba(6, 182, 212, 0.1);
    border-color: var(--accent);
    color: var(--accent);
  }

  .ip-chip-label {
    font-size: 11px;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    opacity: 0.7;
  }

  .ip-chip.selected .ip-chip-label {
    opacity: 1;
  }

  .ip-chip-value {
    font-family: var(--font-mono);
    font-weight: 600;
  }

  .ip-display {
    background: rgba(6, 182, 212, 0.06);
    border: 1px solid rgba(6, 182, 212, 0.15);
    border-radius: var(--radius-md);
    padding: 14px 16px;
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .ip-value {
    font-family: var(--font-mono);
    font-size: 18px;
    font-weight: 600;
    color: var(--accent);
    letter-spacing: 0.02em;
    text-shadow: 0 0 20px var(--accent-glow);
  }

  .copy-btn {
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 6px;
    border-radius: var(--radius-sm);
    transition: all 0.2s;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .copy-btn:hover {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-primary);
  }

  .code-display {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 10px 14px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--border-glass);
    border-radius: var(--radius-sm);
  }

  .code-label {
    font-size: 12px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
  }

  .code-value {
    font-family: var(--font-mono);
    font-size: 16px;
    font-weight: 600;
    letter-spacing: 0.15em;
  }

  .form-group {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .form-group label {
    font-size: 12px;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    font-weight: 500;
  }

  .form-group input {
    background: rgba(255, 255, 255, 0.04);
    border: 1px solid var(--border-glass);
    border-radius: var(--radius-sm);
    padding: 10px 12px;
    color: var(--text-primary);
    font-size: 14px;
    font-family: inherit;
    outline: none;
    transition: border-color 0.2s;
  }

  .form-group input:focus {
    border-color: var(--accent);
    box-shadow: 0 0 0 2px var(--accent-glow);
  }

  .form-group input:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .form-group input::placeholder {
    color: var(--text-muted);
  }

  .form-row {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 12px;
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 12px 20px;
    border: none;
    border-radius: var(--radius-md);
    font-size: 14px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: all 0.2s;
    width: 100%;
  }

  .btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .btn-primary {
    background: var(--accent);
    color: var(--bg-primary);
  }

  .btn-primary:hover:not(:disabled) {
    background: var(--accent-hover);
    box-shadow: 0 0 20px var(--accent-glow);
  }

  .btn-accent {
    background: rgba(139, 92, 246, 0.15);
    color: #A78BFA;
    border: 1px solid rgba(139, 92, 246, 0.3);
  }

  .btn-accent:hover:not(:disabled) {
    background: rgba(139, 92, 246, 0.25);
    box-shadow: 0 0 20px rgba(139, 92, 246, 0.15);
  }

  .btn-danger {
    background: rgba(239, 68, 68, 0.12);
    color: var(--danger);
    border: 1px solid rgba(239, 68, 68, 0.25);
  }

  .btn-danger:hover:not(:disabled) {
    background: rgba(239, 68, 68, 0.2);
  }

  .spinner {
    width: 16px;
    height: 16px;
    border: 2px solid transparent;
    border-top-color: currentColor;
    border-radius: 50%;
    animation: spin 0.6s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .message {
    font-size: 13px;
    color: var(--text-secondary);
    padding: 8px 12px;
    background: rgba(255, 255, 255, 0.03);
    border-radius: var(--radius-sm);
  }

  .message.error {
    color: var(--danger);
    background: var(--danger-glow);
  }
</style>
