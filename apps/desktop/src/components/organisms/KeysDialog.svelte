<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { UserKey } from '../../lib/types';
  import type { KeysState } from '../../lib/workspace/keys.svelte';

  let { keys }: { keys: KeysState } = $props();

  let copied = $state('');

  function removable(key: UserKey): boolean {
    return key.origin === 'importedAge' || key.origin === 'importedSsh';
  }

  async function copy(key: UserKey) {
    try {
      await navigator.clipboard.writeText(key.public);
      copied = key.public;
    } catch {
      // No clipboard access: the key can still be selected.
    }
  }

  function submit(event: SubmitEvent) {
    event.preventDefault();
    void keys.add();
  }

  function keydown(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      keys.close();
    }
  }
</script>

{#if keys.list}
  <div class="keys-dialog">
    <div
      class="keys-dialog__dialog"
      role="dialog"
      aria-modal="true"
      aria-labelledby="keys-dialog-title"
      tabindex="-1"
      onkeydown={keydown}
    >
      <h2 id="keys-dialog-title" class="keys-dialog__title">{i18n.t('keys.title')}</h2>
      <p class="keys-dialog__note">{i18n.t('keys.intro')}</p>

      {#if keys.list.length === 0}
        <p class="keys-dialog__note">{i18n.t('keys.none')}</p>
      {:else}
        <ul class="keys-dialog__list" aria-label={i18n.t('keys.title')}>
          {#each keys.list as key (key.public)}
            <li class="keys-dialog__item">
              <div class="keys-dialog__about">
                <code class="keys-dialog__key" title={key.public}>{key.public}</code>
                <span class="keys-dialog__origin">{i18n.t(`keys.origin_${key.origin}`)}</span>
              </div>
              {#if key.origin === 'importedAge'}
                <Button onclick={() => keys.useAsOwn(key)} disabled={keys.busy}>
                  {i18n.t('keys.use')}
                </Button>
              {/if}
              <Button onclick={() => copy(key)}>
                {copied === key.public ? i18n.t('recipients.copied') : i18n.t('recipients.copy')}
              </Button>
              {#if removable(key)}
                <IconButton
                  icon="trash"
                  label={i18n.t('keys.remove')}
                  onclick={() => keys.remove(key)}
                />
              {/if}
            </li>
          {/each}
        </ul>
      {/if}

      <form class="keys-dialog__form" onsubmit={submit}>
        <h3 class="keys-dialog__heading">{i18n.t('keys.add')}</h3>
        {#if keys.file === null}
          <label class="keys-dialog__field">
            <span>{i18n.t('keys.text')}</span>
            <textarea
              class="keys-dialog__input keys-dialog__input--text"
              rows="4"
              spellcheck="false"
              autocomplete="off"
              placeholder="AGE-SECRET-KEY-1… / -----BEGIN OPENSSH PRIVATE KEY-----"
              bind:value={keys.text}></textarea>
          </label>
        {:else}
          <p class="keys-dialog__file">{keys.file}</p>
        {/if}
        {#if keys.protected}
          <label class="keys-dialog__field">
            <span>{i18n.t('keys.passphrase')}</span>
            <!-- svelte-ignore a11y_autofocus -->
            <input
              class="keys-dialog__input"
              type="password"
              autocomplete="off"
              autofocus
              bind:value={keys.passphrase}
            />
          </label>
          <p class="keys-dialog__note">{i18n.t('keys.passphrase_note')}</p>
        {/if}
        {#if keys.error}
          <p class="keys-dialog__error" role="alert">{i18n.text(keys.error)}</p>
        {/if}
        <div class="keys-dialog__actions">
          {#if keys.protected}
            <Button onclick={() => keys.discard()}>{i18n.t('dialog.cancel')}</Button>
          {:else}
            <Button onclick={() => keys.addFile()} disabled={keys.busy}>
              {i18n.t('keys.from_file')}
            </Button>
          {/if}
          <Button
            type="submit"
            variant="primary"
            disabled={keys.busy ||
              (keys.file === null && keys.text.trim() === '') ||
              (keys.protected && keys.passphrase === '')}
          >
            {i18n.t('keys.add_button')}
          </Button>
        </div>
      </form>
      <div class="keys-dialog__actions keys-dialog__actions--end">
        <Button onclick={() => keys.close()}>{i18n.t('keys.close')}</Button>
      </div>
    </div>
  </div>
{/if}

<style>
  /* Above the dialogs it is opened from, below questions (DialogHost). */
  .keys-dialog {
    position: fixed;
    inset: 0;
    z-index: 7;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.35);
  }

  .keys-dialog__dialog {
    width: min(680px, calc(100% - 2 * var(--space-l)));
    max-height: calc(100% - 2 * var(--space-l));
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-xl);
    overflow-y: auto;
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
  }

  .keys-dialog__title {
    margin: 0;
    font-size: var(--font-size-l);
  }

  .keys-dialog__heading {
    margin: 0;
    font-size: inherit;
    font-weight: 600;
  }

  .keys-dialog__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .keys-dialog__list {
    flex-shrink: 0;
    margin: 0;
    padding: 0;
    list-style: none;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .keys-dialog__item {
    display: flex;
    align-items: center;
    gap: var(--space-s);
    padding: var(--space-s);
  }

  .keys-dialog__item + .keys-dialog__item {
    border-top: 1px solid var(--color-border);
  }

  .keys-dialog__about {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .keys-dialog__key {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    user-select: text;
  }

  .keys-dialog__origin {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .keys-dialog__form {
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .keys-dialog__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    color: var(--color-muted);
  }

  .keys-dialog__input {
    min-height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
    font-family: var(--font-mono);
  }

  .keys-dialog__input--text {
    padding: var(--space-s) var(--space-m);
    resize: vertical;
    font-size: var(--font-size-s);
  }

  .keys-dialog__file {
    margin: 0;
    overflow-wrap: anywhere;
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  .keys-dialog__error {
    margin: 0;
    color: var(--color-error);
  }

  .keys-dialog__actions {
    display: flex;
    gap: var(--space-s);
  }

  .keys-dialog__actions--end {
    justify-content: flex-end;
  }
</style>
