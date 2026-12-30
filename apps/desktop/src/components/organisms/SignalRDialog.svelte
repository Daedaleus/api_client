<script lang="ts">
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { SignalRState } from '../../lib/workspace/signalr.svelte';
  import Button from '../atoms/Button.svelte';
  import CodeViewer from '../molecules/CodeViewer.svelte';

  let { signalr }: { signalr: SignalRState } = $props();

  let shown = $derived(signalr.reading?.messages[signalr.reading.shown]);

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void signalr.read();
  }

  function keydown(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented) return;
    event.preventDefault();
    signalr.close();
  }
</script>

{#if signalr.reading}
  {@const reading = signalr.reading}
  <div class="signalr">
    <div
      class="signalr__dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="signalr-title"
      tabindex="-1"
      onkeydown={keydown}
    >
      <h2 id="signalr-title" class="signalr__title">{i18n.t('signalr.title')}</h2>
      <p class="signalr__note">{i18n.t('signalr.hint')}</p>
      <form class="signalr__form" onsubmit={submit}>
        <label class="signalr__field">
          <span class="signalr__label">{i18n.t('signalr.input')}</span>
          <!-- svelte-ignore a11y_autofocus -->
          <textarea class="signalr__text" spellcheck="false" autofocus bind:value={reading.text}
          ></textarea>
        </label>
        {#if reading.error}
          <p class="signalr__error" role="alert">{i18n.text(reading.error)}</p>
        {/if}
        <div class="signalr__actions">
          <Button onclick={() => signalr.close()}>{i18n.t('signalr.close')}</Button>
          <Button type="submit" variant="primary" disabled={reading.text.trim() === ''}>
            {i18n.t('signalr.read')}
          </Button>
        </div>
      </form>
      {#if shown}
        {#if reading.unreadBytes > 0}
          <p class="signalr__note" role="status">
            {i18n.t('signalr.unread', { bytes: String(reading.unreadBytes) })}
          </p>
        {/if}
        <div class="signalr__result">
          <ol class="signalr__list" aria-label={i18n.t('signalr.list')}>
            {#each reading.messages as message, index (index)}
              <li>
                <button
                  type="button"
                  class="signalr__message"
                  class:signalr__message--shown={index === reading.shown}
                  aria-current={index === reading.shown}
                  onclick={() => (reading.shown = index)}
                >
                  <span class="signalr__kind">{i18n.t(`signalr.kind_${message.kind}`)}</span>
                  {#if message.target}<span class="signalr__target">{message.target}</span>{/if}
                  {#if message.about}<span class="signalr__about">{message.about}</span>{/if}
                </button>
              </li>
            {/each}
          </ol>
          <div class="signalr__content">
            <CodeViewer text={shown.content} language="json" label={i18n.t('signalr.content')} />
          </div>
        </div>
      {/if}
    </div>
  </div>
{/if}

<style>
  .signalr {
    position: fixed;
    inset: 0;
    z-index: 5;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.35);
  }

  .signalr__dialog {
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    width: min(1100px, calc(100% - 2 * var(--space-l)));
    max-height: calc(100% - 2 * var(--space-l));
    padding: var(--space-xl);
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
    overflow-y: auto;
  }

  .signalr__form,
  .signalr__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .signalr__title {
    margin: 0;
    font-size: var(--font-size-l);
  }

  .signalr__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .signalr__label {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .signalr__text {
    min-height: 110px;
    padding: var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
    font-family: var(--font-mono);
    resize: vertical;
  }

  .signalr__error {
    margin: 0;
    color: var(--color-error);
  }

  .signalr__actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-s);
  }

  .signalr__result {
    display: grid;
    grid-template-columns: minmax(200px, 300px) 1fr;
    flex: none;
    height: min(440px, 50vh);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    overflow: hidden;
  }

  .signalr__list {
    margin: 0;
    padding: 0;
    border-right: 1px solid var(--color-border);
    overflow-y: auto;
    list-style: none;
  }

  .signalr__message {
    display: flex;
    flex-direction: column;
    gap: 2px;
    width: 100%;
    padding: var(--space-s) var(--space-m);
    border: 0;
    border-bottom: 1px solid var(--color-border);
    background: transparent;
    color: var(--color-text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }

  .signalr__message:hover,
  .signalr__message--shown {
    background: var(--color-bg);
  }

  .signalr__kind {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .signalr__target {
    overflow-wrap: anywhere;
    font-weight: 600;
  }

  .signalr__about {
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  .signalr__content {
    min-width: 0;
    min-height: 0;
  }
</style>
