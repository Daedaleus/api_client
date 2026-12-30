<script lang="ts">
  // One line that points out a newer version; nothing is downloaded.
  import Button from '../atoms/Button.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { VersionCheck } from '../../lib/workspace/version-check.svelte';

  let { version }: { version: VersionCheck } = $props();
</script>

{#if version.notice}
  <div class="version-notice" role="status">
    <span>{i18n.t('version.newer', { version: version.notice })}</span>
    <Button onclick={() => void version.open('latestRelease')}>{i18n.t('version.show')}</Button>
    {#if version.error}
      <span class="version-notice__error" role="alert">{i18n.text(version.error)}</span>
    {/if}
    <IconButton icon="close" label={i18n.t('version.dismiss')} onclick={() => version.dismiss()} />
  </div>
{/if}

<style>
  .version-notice {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--space-m);
    padding: var(--space-xs) var(--space-l);
    border-bottom: 1px solid var(--color-border);
    background: var(--color-raised);
  }

  .version-notice__error {
    color: var(--color-error);
  }
</style>
