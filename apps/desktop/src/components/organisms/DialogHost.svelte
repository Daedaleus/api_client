<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { Dialogs } from '../../lib/workspace/dialogs.svelte';

  let { dialogs }: { dialogs: Dialogs } = $props();

  let value = $state('');
  let password = $state('');
  let remember = $state(false);
  let input = $state<HTMLInputElement | null>(null);
  let form = $state<HTMLFormElement | null>(null);

  // A name question starts with its suggested value, selected for typing over;
  // a login with the first empty field, a confirmation focuses its OK button. So the keyboard is in the dialog.
  $effect(() => {
    const current = dialogs.current;
    if (current?.kind === 'name') {
      value = current.value;
      queueMicrotask(() => input?.select());
    } else if (current?.kind === 'login') {
      const next = current.username === '' ? 'text' : 'password';
      value = current.username;
      remember = current.remember;
      password = '';
      queueMicrotask(() => form?.querySelector<HTMLInputElement>(`[type=${next}]`)?.focus());
    } else if (current?.kind === 'choose') {
      value = current.value;
      queueMicrotask(() => form?.querySelector<HTMLSelectElement>('select')?.focus());
    } else if (current) {
      queueMicrotask(() => form?.querySelector<HTMLButtonElement>('[type=submit]')?.focus());
    }
  });

  function submit(event: SubmitEvent) {
    event.preventDefault();
    const current = dialogs.current;
    if (current?.kind === 'name' || current?.kind === 'choose') current.answer(value);
    else if (current?.kind === 'login') {
      current.answer({ username: value, password, remember });
    } else current?.answer(true);
  }

  function cancel() {
    const current = dialogs.current;
    if (current?.kind === 'confirm' || current?.kind === 'info') current.answer(false);
    else current?.answer(null);
  }

  // Escape cancels wherever the focus is while a dialog is open.
  function keydown(event: KeyboardEvent) {
    if (dialogs.current && event.key === 'Escape') {
      event.preventDefault();
      cancel();
    }
  }
</script>

<svelte:window onkeydown={keydown} />

{#if dialogs.current}
  {@const current = dialogs.current}
  <div class="dialog-host">
    <div class="dialog-host__dialog" role="dialog" aria-modal="true" aria-labelledby="dialog-title">
      <form class="dialog-host__form" onsubmit={submit} bind:this={form}>
        <h2 id="dialog-title" class="dialog-host__title">{i18n.text(current.title)}</h2>
        {#if current.kind === 'name'}
          <label class="dialog-host__field">
            <span>{i18n.text(current.label)}</span>
            <!-- svelte-ignore a11y_autofocus -->
            <input class="dialog-host__input" type="text" bind:value bind:this={input} autofocus />
          </label>
        {:else if current.kind === 'login'}
          <p class="dialog-host__message">{i18n.text(current.message)}</p>
          <label class="dialog-host__field">
            <span>{i18n.t('auth.username')}</span>
            <input class="dialog-host__input" type="text" autocomplete="off" bind:value />
          </label>
          <label class="dialog-host__field">
            <span>{i18n.t('auth.password')}</span>
            <input
              class="dialog-host__input"
              type="password"
              autocomplete="off"
              bind:value={password}
            />
          </label>
          <label class="dialog-host__option">
            <input type="checkbox" bind:checked={remember} />
            <span>{i18n.t('import.login_remember')}</span>
          </label>
          <p class="dialog-host__note">{i18n.text(current.note)}</p>
        {:else if current.kind === 'choose'}
          <label class="dialog-host__field">
            <span>{i18n.text(current.label)}</span>
            <select class="dialog-host__input" bind:value>
              {#each current.options as option (option.value)}
                <option value={option.value}>{option.label}</option>
              {/each}
            </select>
          </label>
        {:else}
          <p class="dialog-host__message">{i18n.text(current.message)}</p>
          {#if current.items.length > 0}
            <ul class="dialog-host__items">
              {#each current.items as item, index (index)}
                <li>{i18n.text(item)}</li>
              {/each}
            </ul>
          {/if}
        {/if}
        <div class="dialog-host__actions">
          {#if current.kind !== 'info'}
            <Button onclick={cancel}>{i18n.t('dialog.cancel')}</Button>
          {/if}
          <Button type="submit" variant="primary">
            {current.kind === 'confirm' ? i18n.text(current.ok) : i18n.t('dialog.ok')}
          </Button>
        </div>
      </form>
    </div>
  </div>
{/if}

<style>
  .dialog-host {
    position: fixed;
    inset: 0;
    z-index: 10;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(0, 0, 0, 0.35);
  }

  .dialog-host__dialog {
    width: min(420px, calc(100% - 2 * var(--space-l)));
    padding: var(--space-xl);
    border-radius: var(--radius);
    background: var(--color-surface);
    box-shadow: 0 12px 32px rgba(0, 0, 0, 0.35);
  }

  .dialog-host__form {
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
  }

  .dialog-host__title {
    margin: 0;
    font-size: var(--font-size-l);
  }

  .dialog-host__field {
    display: flex;
    flex-direction: column;
    gap: var(--space-xs);
    color: var(--color-muted);
  }

  .dialog-host__input {
    height: var(--control-height);
    padding: 0 var(--space-m);
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
    background: var(--color-bg);
    color: var(--color-text);
  }

  .dialog-host__message {
    margin: 0;
    line-height: 1.5;
  }

  .dialog-host__option {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .dialog-host__note {
    margin: 0;
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .dialog-host__items {
    max-height: 40vh;
    margin: 0;
    padding-left: var(--space-l);
    overflow-y: auto;
    line-height: 1.6;
  }

  .dialog-host__actions {
    display: flex;
    justify-content: flex-end;
    gap: var(--space-s);
  }
</style>
