<script lang="ts">
  // Values every request can use without defining them, to look up and copy.
  import LinkButton from '../atoms/LinkButton.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import { withBuiltIn } from '../../lib/variable-text';

  /** Opens the manual's page about variables. */
  let { onmanual }: { onmanual?: (() => void) | undefined } = $props();

  let isOpen = $state(false);
  let copied = $state<string | null>(null);
  // Made when opened, so the times are current.
  let values = $derived(isOpen ? [...withBuiltIn(new Map())] : []);

  async function copy(name: string) {
    try {
      await navigator.clipboard.writeText(`{{${name}}}`);
      copied = name;
    } catch {
      // No clipboard access: the name can still be read and typed.
    }
  }
</script>

<details class="built-in" bind:open={isOpen}>
  <summary class="built-in__summary">{i18n.t('variables.built_in')}</summary>
  <p class="built-in__note">{i18n.t('variables.built_in_note')}</p>
  <ul class="built-in__list">
    {#each values as [name, { value }] (name)}
      <li class="built-in__item">
        <button
          type="button"
          class="built-in__name"
          title={i18n.t('variables.copy')}
          onclick={() => void copy(name)}
        >
          {`{{${name}}}`}
        </button>
        <span class="built-in__value" role={copied === name ? 'status' : undefined}>
          {copied === name ? i18n.t('variables.copied') : value}
        </span>
      </li>
    {/each}
  </ul>
  {#if onmanual}
    <LinkButton onclick={onmanual}>{i18n.t('variables.manual')}</LinkButton>
  {/if}
</details>

<style>
  .built-in {
    font-size: var(--font-size-s);
  }

  .built-in__summary {
    color: var(--color-link);
    cursor: pointer;
  }

  .built-in__note {
    margin: var(--space-s) 0;
    color: var(--color-muted);
  }

  .built-in__list {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(420px, 1fr));
    gap: var(--space-xs) var(--space-l);
    margin: 0 0 var(--space-s);
    padding: 0;
    list-style: none;
  }

  .built-in__item {
    display: grid;
    grid-template-columns: minmax(0, auto) 1fr;
    gap: var(--space-m);
    align-items: baseline;
  }

  .built-in__name {
    padding: 2px var(--space-xs);
    border: 0;
    border-radius: 4px;
    background: var(--color-raised);
    color: var(--color-text);
    font-family: var(--font-mono);
    cursor: copy;
  }

  .built-in__value {
    color: var(--color-muted);
    font-family: var(--font-mono);
  }
</style>
