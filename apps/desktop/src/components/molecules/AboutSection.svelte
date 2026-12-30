<script lang="ts">
  // The version, whether there is a newer one, and the project's pages.
  import Alert from './Alert.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { WebPage } from '../../lib/types';
  import type { VersionCheck } from '../../lib/workspace/version-check.svelte';

  let { version }: { version: VersionCheck } = $props();

  const PAGES: WebPage[] = ['manual', 'repository', 'latestRelease', 'issues', 'license'];

  let state = $derived(
    version.enabled ? i18n.t(`version.${version.state}`, { version: version.newest ?? '' }) : '',
  );
</script>

<section class="about-section" aria-labelledby="settings-about">
  <h3 id="settings-about" class="about-section__heading">{i18n.t('about.title')}</h3>
  <p class="about-section__text">
    <strong>{i18n.t('about.version', { version: version.version })}</strong>
    <span class="about-section__note">{i18n.t('about.name')}</span>
  </p>
  <p class="about-section__note" role="status">{state}</p>
  <label class="about-section__check">
    <input
      type="checkbox"
      checked={version.enabled}
      onchange={(event) => version.setEnabled(event.currentTarget.checked)}
    />
    {i18n.t('version.check')}
  </label>
  <p class="about-section__note">{i18n.t('version.check_note')}</p>
  <ul class="about-section__pages">
    {#each PAGES as page (page)}
      <li>
        <button type="button" class="about-section__link" onclick={() => void version.open(page)}>
          {i18n.t(`about.page_${page}`)}
        </button>
      </li>
    {/each}
  </ul>
  {#if version.error}
    <Alert text={version.error} ondismiss={() => (version.error = null)} />
  {/if}
</section>

<style>
  .about-section {
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .about-section__heading {
    margin: 0;
    font-size: var(--font-size-s);
    font-weight: 600;
    color: var(--color-muted);
  }

  .about-section__text,
  .about-section__note {
    margin: 0;
    line-height: 1.5;
  }

  .about-section__note {
    color: var(--color-muted);
  }

  .about-section__note:empty {
    display: none;
  }

  .about-section__check {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .about-section__pages {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-xs) var(--space-l);
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .about-section__link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-link);
    font: inherit;
    cursor: pointer;
  }

  .about-section__link:hover {
    text-decoration: underline;
  }
</style>
