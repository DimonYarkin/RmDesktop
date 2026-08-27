<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { goto } from '$app/navigation';
  import { onMount, onDestroy } from 'svelte';

  let canvas: HTMLCanvasElement;
  let ctx: CanvasRenderingContext2D | null = null;
  let connected = $state(true);
  let fps = $state(0);
  let resolution = $state('');
  let showToolbar = $state(true);
  let frameCount = $state(0);
  let lastFpsUpdate = $state(Date.now());
  let dropZone = $state(false);
  let transferring = $state(false);
  let transferProgress = $state(0);
  let transferFilename = $state('');

  let frameListener: (() => void) | null = null;
  let disconnectedListener: (() => void) | null = null;
  let fileProgressListener: (() => void) | null = null;
  let fileCompleteListener: (() => void) | null = null;

  onMount(async () => {
    ctx = canvas?.getContext('2d');
    renderLoop();

    frameListener = await listen('screen-frame', () => {
      frameCount++;
      const now = Date.now();
      if (now - lastFpsUpdate >= 1000) {
        fps = frameCount;
        frameCount = 0;
        lastFpsUpdate = now;
      }
    });

    disconnectedListener = await listen('disconnected', () => {
      connected = false;
      goto('/');
    });

    fileProgressListener = await listen('file-transfer-progress', (event: any) => {
      transferring = true;
      transferFilename = event.payload.filename;
      transferProgress = 0;
    });

    fileCompleteListener = await listen('file-transfer-complete', () => {
      transferring = false;
      transferProgress = 0;
      transferFilename = '';
    });

    window.addEventListener('keydown', handleKeyDown);
  });

  onDestroy(() => {
    frameListener?.();
    disconnectedListener?.();
    fileProgressListener?.();
    fileCompleteListener?.();
    window.removeEventListener('keydown', handleKeyDown);
  });

  async function renderLoop() {
    if (!canvas || !ctx) {
      requestAnimationFrame(renderLoop);
      return;
    }

    try {
      const frameData: number[] = await invoke('get_frame');
      if (frameData.length > 0) {
        const blob = new Blob([new Uint8Array(frameData)], { type: 'image/jpeg' });
        const url = URL.createObjectURL(blob);
        const img = new Image();
        img.onload = () => {
          canvas.width = img.width;
          canvas.height = img.height;
          ctx?.drawImage(img, 0, 0);
          resolution = `${img.width}x${img.height}`;
          URL.revokeObjectURL(url);
        };
        img.src = url;
      }
    } catch {}

    requestAnimationFrame(renderLoop);
  }

  function getCanvasCoords(e: MouseEvent): { x: number; y: number } {
    if (!canvas) return { x: 0, y: 0 };
    const rect = canvas.getBoundingClientRect();
    const scaleX = canvas.width / rect.width;
    const scaleY = canvas.height / rect.height;
    return {
      x: (e.clientX - rect.left) * scaleX,
      y: (e.clientY - rect.top) * scaleY,
    };
  }

  async function handleMouseMove(e: MouseEvent) {
    if (!connected) return;
    const { x, y } = getCanvasCoords(e);
    await invoke('send_mouse_move', { x, y });
  }

  async function handleMouseDown(e: MouseEvent) {
    if (!connected) return;
    e.preventDefault();
    const { x, y } = getCanvasCoords(e);
    const button = e.button === 2 ? 'right' : e.button === 1 ? 'middle' : 'left';
    await invoke('send_mouse_click', { button, action: 'press', x, y });
  }

  async function handleMouseUp(e: MouseEvent) {
    if (!connected) return;
    const { x, y } = getCanvasCoords(e);
    const button = e.button === 2 ? 'right' : e.button === 1 ? 'middle' : 'left';
    await invoke('send_mouse_click', { button, action: 'release', x, y });
  }

  function handleKeyDown(e: KeyboardEvent) {
    if (!connected) return;
    e.preventDefault();

    let key = e.key;
    if (key.length === 1) {
      invoke('send_key_press', { key, chars: key });
    } else {
      invoke('send_key_press', { key, chars: null });
    }
  }

  async function disconnect() {
    await invoke('disconnect');
    goto('/');
  }

  function handleDragOver(e: DragEvent) {
    e.preventDefault();
    dropZone = true;
  }

  function handleDragLeave() {
    dropZone = false;
  }

  async function handleDrop(e: DragEvent) {
    e.preventDefault();
    dropZone = false;

    const files = e.dataTransfer?.files;
    if (!files || files.length === 0) return;

    for (const file of Array.from(files)) {
      const path = (file as any).path;
      if (path) {
        try {
          await invoke('send_file', { path });
        } catch (err) {
          console.error('File transfer failed:', err);
        }
      }
    }
  }
</script>

<div
  class="remote-view"
  class:drop-zone={dropZone}
  ondragover={handleDragOver}
  ondragleave={handleDragLeave}
  ondrop={handleDrop}
  role="application"
>
  {#if showToolbar}
    <div class="toolbar">
      <div class="toolbar-left">
        <div class="connection-status" class:connected>
          <div class="status-dot"></div>
          <span>{connected ? 'Connected' : 'Disconnected'}</span>
        </div>
        {#if resolution}
          <span class="resolution">{resolution}</span>
        {/if}
        <span class="fps">{fps} fps</span>
      </div>

      <div class="toolbar-right">
        {#if transferring}
          <div class="transfer-indicator">
            <div class="transfer-spinner"></div>
            <span>{transferFilename}</span>
          </div>
        {/if}

        <button class="toolbar-btn" onclick={disconnect} title="Disconnect">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18.36 6.64a9 9 0 11-12.73 0M12 2v10" />
          </svg>
        </button>

        <button class="toolbar-btn" onclick={() => (showToolbar = false)} title="Hide toolbar">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18 15l-6-6-6 6" />
          </svg>
        </button>
      </div>
    </div>
  {:else}
    <button class="toolbar-toggle" onclick={() => (showToolbar = true)} title="Show toolbar">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M6 9l6 6 6-6" />
      </svg>
    </button>
  {/if}

  <canvas
    bind:this={canvas}
    onmousemove={handleMouseMove}
    onmousedown={handleMouseDown}
    onmouseup={handleMouseUp}
    oncontextmenu={(e) => e.preventDefault()}
  ></canvas>

  {#if dropZone}
    <div class="drop-overlay">
      <div class="drop-content">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
          <path d="M21 15v4a2 2 0 01-2 2H5a2 2 0 01-2-2v-4M17 8l-5-5-5 5M12 3v12" />
        </svg>
        <p>Drop files to transfer</p>
      </div>
    </div>
  {/if}

  {#if !connected}
    <div class="disconnected-overlay">
      <div class="disconnected-content">
        <svg width="48" height="48" viewBox="0 0 24 24" fill="none" stroke="var(--danger)" stroke-width="1.5">
          <path d="M18.36 6.64a9 9 0 11-12.73 0M12 2v10" />
        </svg>
        <h2>Disconnected</h2>
        <p>The remote connection was lost.</p>
        <button class="btn btn-primary" onclick={() => goto('/')}>
          Back to Dashboard
        </button>
      </div>
    </div>
  {/if}
</div>

<style>
  .remote-view {
    width: 100%;
    height: 100%;
    position: relative;
    background: #000;
    overflow: hidden;
  }

  .remote-view.drop-zone {
    outline: 2px dashed var(--accent);
    outline-offset: -4px;
  }

  canvas {
    width: 100%;
    height: 100%;
    object-fit: contain;
    display: block;
    cursor: crosshair;
  }

  .toolbar {
    position: absolute;
    top: 0;
    left: 0;
    right: 0;
    height: 44px;
    background: rgba(10, 14, 23, 0.85);
    backdrop-filter: blur(12px);
    -webkit-backdrop-filter: blur(12px);
    border-bottom: 1px solid var(--border-glass);
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 16px;
    z-index: 10;
  }

  .toolbar-left {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .toolbar-right {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .connection-status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 13px;
    color: var(--text-secondary);
  }

  .connection-status .status-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--danger);
  }

  .connection-status.connected .status-dot {
    background: var(--success);
    box-shadow: 0 0 6px var(--success-glow);
  }

  .resolution, .fps {
    font-size: 12px;
    color: var(--text-muted);
    font-family: var(--font-mono);
  }

  .toolbar-btn {
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: 6px;
    border-radius: var(--radius-sm);
    transition: all 0.15s;
    display: flex;
    align-items: center;
  }

  .toolbar-btn:hover {
    background: rgba(255, 255, 255, 0.08);
    color: var(--text-primary);
  }

  .toolbar-toggle {
    position: absolute;
    top: 8px;
    left: 50%;
    transform: translateX(-50%);
    background: rgba(10, 14, 23, 0.7);
    backdrop-filter: blur(8px);
    border: 1px solid var(--border-glass);
    color: var(--text-secondary);
    cursor: pointer;
    padding: 4px 12px;
    border-radius: 0 0 var(--radius-sm) var(--radius-sm);
    z-index: 10;
    display: flex;
    align-items: center;
    transition: all 0.15s;
  }

  .toolbar-toggle:hover {
    color: var(--text-primary);
    background: rgba(10, 14, 23, 0.9);
  }

  .transfer-indicator {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12px;
    color: var(--accent);
    padding: 4px 10px;
    background: var(--accent-glow);
    border-radius: var(--radius-sm);
  }

  .transfer-spinner {
    width: 12px;
    height: 12px;
    border: 2px solid transparent;
    border-top-color: var(--accent);
    border-radius: 50%;
    animation: spin 0.6s linear infinite;
  }

  @keyframes spin {
    to { transform: rotate(360deg); }
  }

  .drop-overlay {
    position: absolute;
    inset: 0;
    background: rgba(6, 182, 212, 0.08);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 20;
    pointer-events: none;
  }

  .drop-content {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
    color: var(--accent);
  }

  .drop-content p {
    font-size: 16px;
    font-weight: 500;
  }

  .disconnected-overlay {
    position: absolute;
    inset: 0;
    background: rgba(10, 14, 23, 0.95);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 30;
  }

  .disconnected-content {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 16px;
    text-align: center;
  }

  .disconnected-content h2 {
    font-size: 24px;
    font-weight: 600;
  }

  .disconnected-content p {
    color: var(--text-secondary);
    font-size: 14px;
  }

  .btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    padding: 10px 20px;
    border: none;
    border-radius: var(--radius-md);
    font-size: 14px;
    font-weight: 600;
    font-family: inherit;
    cursor: pointer;
    transition: all 0.2s;
    margin-top: 8px;
  }

  .btn-primary {
    background: var(--accent);
    color: var(--bg-primary);
  }

  .btn-primary:hover {
    background: var(--accent-hover);
    box-shadow: 0 0 20px var(--accent-glow);
  }
</style>
