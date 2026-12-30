<script lang="ts">
  import { formatBytes, formatElapsed, formatExactTime } from '../../lib/format';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { SocketConnection } from '../../lib/workspace/socket.svelte';
  import { jsonProblem, bodyContent } from '../../lib/body';
  import type { BodyDraft } from '../../lib/types';
  import Button from '../atoms/Button.svelte';
  import CodeField from '../molecules/CodeField.svelte';

  interface Props {
    /** The tab's connection with its log; none before the first. */
    connection: SocketConnection | null;
    /** The request's body, which is the message. */
    body: BodyDraft;
    /** The other side is a SignalR hub: messages are calls in JSON. */
    hub?: boolean;
    /** Sends it. */
    onsend: () => void;
  }

  let { connection, body = $bindable(), hub = false, onsend }: Props = $props();

  const HUB_EXAMPLE = '{"target": "SendMessage", "arguments": ["Hello"]}';

  let list = $state<HTMLOListElement>();
  let status = $derived(connection?.status ?? 'closed');
  let entries = $derived(connection?.entries ?? []);

  // Counts on while the connection is open.
  let now = $state(Date.now());
  $effect(() => {
    if (status !== 'open') return;
    now = Date.now();
    const timer = setInterval(() => (now = Date.now()), 1000);
    return () => clearInterval(timer);
  });
  let since = $derived(status === 'open' ? (connection?.openedAt ?? null) : null);

  /** GraphQL and files are edited under "Body". */
  let editable = $derived(body.kind === 'none' || body.kind === 'json' || body.kind === 'text');
  let invalid = $derived(body.kind === 'json' && jsonProblem(body.content) !== null);

  function edit(content: string) {
    if (body.kind === 'json' || body.kind === 'text') body = { kind: body.kind, content };
    else if (content !== '') body = { kind: hub ? 'json' : 'text', content };
  }

  const direction = (sent: boolean) => i18n.t(sent ? 'socket.sent' : 'socket.received');

  // The newest entry stays in view.
  $effect(() => {
    if (entries.at(-1) && list) list.scrollTop = list.scrollHeight;
  });
</script>

<section class="socket" aria-label={i18n.t('socket.title')}>
  <div class="socket__bar">
    <span class="socket__status socket__status--{status}" role="status">
      {since === null
        ? i18n.t(`socket.status_${status}`)
        : i18n.t('socket.open_for', { time: formatElapsed(now - since) })}
    </span>
    <Button disabled={entries.length === 0} onclick={() => connection?.clear()}>
      {i18n.t('socket.clear')}
    </Button>
  </div>
  {#if entries.length === 0}
    <p class="socket__empty">{i18n.t('socket.empty')}</p>
  {:else}
    <ol class="socket__log" bind:this={list}>
      {#each entries as { key, at, message, note } (key)}
        <li class="socket__entry">
          <time class="socket__time">{formatExactTime(at)}</time>
          {#if message}
            <span class="socket__direction" class:socket__direction--sent={message.sent}>
              {direction(message.sent)}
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
  <div class="socket__message">
    <span class="socket__hint">
      {#if hub && editable}
        {i18n.t('socket.hub_message', { example: HUB_EXAMPLE })}
      {:else}
        {i18n.t(editable ? 'socket.message' : 'socket.hint')}
      {/if}
    </span>
    {#if editable}
      <CodeField
        label={i18n.t('socket.message')}
        language={body.kind === 'json' ? 'json' : 'plain'}
        {invalid}
        bind:value={() => bodyContent(body), edit}
      />
    {/if}
    <div class="socket__actions">
      <Button
        variant="primary"
        disabled={status !== 'open'}
        title={i18n.t('shortcut.hint', {
          action: i18n.t('socket.send'),
          keys: i18n.t('shortcut.send'),
        })}
        onclick={onsend}
      >
        {i18n.t('socket.send')}
      </Button>
    </div>
  </div>
</section>

<style>
  .socket {
    flex: 1 0 0;
    min-height: 440px;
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
    flex: 1;
    font-weight: 600;
    color: var(--color-muted);
  }

  .socket__status--open {
    color: var(--color-success);
  }

  .socket__hint {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .socket__empty {
    flex: 1;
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

  .socket__time,
  .socket__size,
  .socket__note {
    color: var(--color-muted);
    white-space: nowrap;
  }

  .socket__note {
    white-space: normal;
  }

  .socket__time {
    font-family: var(--font-mono);
  }

  .socket__direction {
    flex: none;
    min-width: 72px;
    color: var(--color-success);
  }

  .socket__direction--sent {
    color: var(--color-warning);
  }

  .socket__message {
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
    padding: var(--space-m) var(--space-l);
    border-top: 1px solid var(--color-border);
  }

  .socket__actions {
    align-self: flex-end;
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
