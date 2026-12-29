<script lang="ts">
  import { jsonProblem } from '../../lib/body';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { BodyDraft } from '../../lib/types';
  import CodeField from './CodeField.svelte';

  interface Props {
    body: Extract<BodyDraft, { kind: 'graphql' }>;
  }

  let { body = $bindable() }: Props = $props();

  let problem = $derived(jsonProblem(body.variables));
</script>

<div class="graphql-editor">
  <p class="graphql-editor__note">{i18n.t('graphql.note')}</p>
  <CodeField label={i18n.t('graphql.query')} language="graphql" bind:value={body.query} />
  <span class="graphql-editor__label">{i18n.t('graphql.variables')}</span>
  <CodeField
    label={i18n.t('graphql.variables')}
    language="json"
    invalid={problem !== null}
    bind:value={body.variables}
  />
  {#if problem}
    <p class="graphql-editor__problem" role="status">
      {i18n.t('editor.body_invalid_json', { detail: problem })}
    </p>
  {/if}
  <label class="graphql-editor__operation">
    <span class="graphql-editor__label">{i18n.t('graphql.operation')}</span>
    <input
      class="graphql-editor__input"
      type="text"
      spellcheck="false"
      placeholder={i18n.t('graphql.operation_placeholder')}
      bind:value={body.operation}
    />
  </label>
</div>

<style>
  .graphql-editor {
    display: flex;
    flex-direction: column;
    gap: var(--space-s);
  }

  .graphql-editor__note {
    margin: 0;
    color: var(--color-muted);
  }

  .graphql-editor__label {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .graphql-editor__problem {
    margin: 0;
    color: var(--color-warning);
    font-size: var(--font-size-s);
  }

  .graphql-editor__operation {
    display: flex;
    align-items: center;
    gap: var(--space-s);
  }

  .graphql-editor__input {
    flex: 1;
    height: 30px;
    padding: 0 var(--space-s);
    border: 1px solid var(--color-border);
    border-radius: 6px;
    background: var(--color-surface);
    font-family: var(--font-mono);
  }
</style>
