<script lang="ts">
  import { formatBytes, formatTime } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { SocketConnection } from '../../lib/workspace/socket.svelte';
  import Button from '../atoms/Button.svelte';

  interface Props {
    /** The tab's connection with its log; none before the first. */
    connection: SocketConnection | null;
    /** Sends the request's body as a message. */
    onsend: () => void;
  }

  let { connection, onsend }: Props = $props();

  let list = $state<HTMLOListElement>();
  let status = $derived(connection?.status ?? 'closed');
  let entries = $derived(connection?.entries ?? []);

  const direction = (sent: boolean) => i18n.t(sent ? 'socket.sent' : 'socket.received');

  // The newest entry stays in view.
  $effect(() => {
    if (entries.at(-1) && list) list.scrollTop = list.scrollHeight;
  });
</script>

<section class="socket" aria-label={i18n.t('socket.title')}>
  <div class="socket__bar">
    <span class="socket__status socket__status--{status}" role="status">
      {i18n.t(`socket.status_${status}`)}
    </span>
    <span class="socket__hint">{i18n.t('socket.hint')}</span>
    <Button disabled={entries.length === 0} onclick={() => connection?.clear()}>
      {i18n.t('socket.clear')}
    </Button>
    <Button variant="primary" disabled={status !== 'open'} onclick={onsend}>
      {i18n.t('socket.send')}
    </Button>
  </div>
  {#if entries.length === 0}
    <p class="socket__empty">{i18n.t('socket.empty')}</p>
  {:else}
    <ol class="socket__log" bind:this={list}>
      {#each entries as { key, at, message, note } (key)}
        <li class="socket__entry" class:socket__entry--sent={message?.sent}>
          <time class="socket__time">{formatTime(at)}</time>
          {#if message}
            <span class="socket__direction" role="img" aria-label={direction(message.sent)}>
              {message.sent ? '↑' : '↓'}
            </span>
            {#if message.binary}
              <em class="socket__note">{i18n.t('socket.binary')}</em>
            {:else}
              <pre class="socket__text">{message.text}{message.truncated ? ' …' : ''}</pre>
            {/if}
            <span class="socket__size">{formatBytes(message.sizeBytes)}</span>
          {:else if note}
            <em class="socket__note">{i18n.text(note)}</em>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
</section>

<style>
  .socket {
    flex: 1 0 0;
    min-height: 260px;
    display: flex;
    flex-direction: column;
    background: var(--color-surface);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .socket__bar {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: var(--space-m);
    padding: var(--space-s) var(--space-l);
    border-bottom: 1px solid var(--color-border);
  }

  .socket__status {
    font-weight: 600;
    color: var(--color-muted);
  }

  .socket__status--open {
    color: var(--color-success);
  }

  .socket__hint {
    flex: 1;
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .socket__empty {
    margin: 0;
    padding: var(--space-l);
    color: var(--color-muted);
  }

  .socket__log {
    flex: 1;
    min-height: 0;
    margin: 0;
    padding: 0;
    overflow-y: auto;
    list-style: none;
    font-size: var(--font-size-s);
  }

  .socket__entry {
    display: flex;
    align-items: baseline;
    gap: var(--space-s);
    padding: var(--space-xs) var(--space-l);
    border-bottom: 1px solid var(--color-border);
  }

  .socket__entry--sent {
    background: var(--color-raised);
  }

  .socket__time,
  .socket__size,
  .socket__note {
    color: var(--color-muted);
    white-space: nowrap;
  }

  .socket__note {
    white-space: normal;
  }

  .socket__direction {
    font-weight: 700;
  }

  .socket__text {
    flex: 1;
    min-width: 0;
    margin: 0;
    font-family: var(--font-mono);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
</style>
