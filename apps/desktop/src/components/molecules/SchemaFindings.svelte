<script lang="ts">
  // Where a response differs from the description its request came from:
  // problems first, then fields nobody documented.
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { SchemaCheckView, SchemaFindingView } from '../../lib/types';

  let { check }: { check: SchemaCheckView } = $props();

  let problems = $derived(check.findings.filter((finding) => !finding.hint));
  let hints = $derived(check.findings.filter((finding) => finding.hint));
</script>

{#snippet list(findings: SchemaFindingView[])}
  <ul class="schema-findings__list">
    {#each findings as finding, index (index)}
      <li class="schema-findings__item" class:schema-findings__item--hint={finding.hint}>
        <code class="schema-findings__place">{finding.place}</code>
        <span class="schema-findings__text">{i18n.text(finding.text)}</span>
        {#if finding.count > 1}
          <span class="schema-findings__note">
            {i18n.t('schema.count', { count: String(finding.count) })}
          </span>
        {/if}
      </li>
    {/each}
  </ul>
{/snippet}

<section class="schema-findings" aria-label={i18n.t('response.schema')}>
  {#if check.error}
    <p class="schema-findings__error" role="alert">{i18n.text(check.error)}</p>
  {:else if problems.length === 0}
    <p class="schema-findings__valid">✓ {i18n.t('schema.valid')}</p>
  {:else}
    {@render list(problems)}
  {/if}
  {#if hints.length > 0}
    <h3 class="schema-findings__title">{i18n.t('schema.hints')}</h3>
    {@render list(hints)}
  {/if}
  {#if check.more > 0}
    <p class="schema-findings__note">{i18n.t('schema.more', { count: String(check.more) })}</p>
  {/if}
</section>

<style>
  .schema-findings {
    padding: var(--space-m) var(--space-l);
  }

  .schema-findings__list {
    margin: 0;
    padding: 0;
    list-style: none;
  }

  .schema-findings__item {
    display: flex;
    flex-wrap: wrap;
    gap: var(--space-xs) var(--space-m);
    padding: var(--space-xs) 0;
    overflow-wrap: anywhere;
  }

  .schema-findings__place {
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
  }

  .schema-findings__text {
    color: var(--color-error);
  }

  .schema-findings__item--hint .schema-findings__text {
    color: var(--color-warning);
  }

  .schema-findings__title {
    margin: var(--space-m) 0 var(--space-xs);
    font-size: var(--font-size-m);
    font-weight: 500;
  }

  .schema-findings__valid {
    margin: 0;
    color: var(--color-success);
  }

  .schema-findings__error {
    margin: 0;
    color: var(--color-error);
  }

  .schema-findings__note {
    margin: 0;
    color: var(--color-muted);
  }
</style>
