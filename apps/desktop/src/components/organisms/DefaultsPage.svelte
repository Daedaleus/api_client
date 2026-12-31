<script lang="ts">
  import Button from '../atoms/Button.svelte';
  import Alert from '../molecules/Alert.svelte';
  import AuthEditor from '../molecules/AuthEditor.svelte';
  import CertificateCheckField from '../molecules/CertificateCheckField.svelte';
  import DocsEditor from '../molecules/DocsEditor.svelte';
  import RowsEditor, { type RowLabels } from '../molecules/RowsEditor.svelte';
  import ScriptsEditor from '../molecules/ScriptsEditor.svelte';
  import TransportFields from '../molecules/TransportFields.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { ScriptAssist } from '../../lib/script-assist';
  import { provideVariables } from '../../lib/variable-context';
  import type { VariableInfo } from '../../lib/variables';
  import BuiltInValues from '../molecules/BuiltInValues.svelte';
  import { DEFAULTS_SECTIONS, type DefaultsTab } from '../../lib/workspace/defaults-tab.svelte';

  interface Props {
    page: DefaultsTab;
    onsave: () => void;
    /** The variables that apply here, for the fields. */
    variableInfo?: ReadonlyMap<string, VariableInfo>;
    /** Opens the manual's page about variables. */
    onmanual?: (() => void) | undefined;
    /** Checker and completion for the scripts. */
    assist?: ScriptAssist | undefined;
  }

  let { page, onsave, variableInfo = new Map(), onmanual, assist }: Props = $props();

  provideVariables({
    get variables() {
      return variableInfo;
    },
  });

  const LABELS: RowLabels = {
    enabled: 'env.variable_enabled',
    name: 'env.variable_name',
    value: 'env.variable_value',
    add: 'env.add_variable',
    remove: 'env.remove_variable',
    empty: 'env.no_variables',
    secret: { toggle: 'env.variable_secret', placeholder: 'env.secret_placeholder' },
  };
</script>

<div class="defaults-page">
  <header class="defaults-page__header">
    <div class="defaults-page__heading">
      <span class="defaults-page__kind">
        {i18n.t(page.isCollection ? 'defaults.collection' : 'defaults.folder')}
      </span>
      <h2 class="defaults-page__title">{page.name}</h2>
    </div>
    <Button variant="primary" disabled={!page.dirty || page.saving} onclick={onsave}>
      {page.saving ? i18n.t('editor.saving') : i18n.t('editor.save')}
    </Button>
  </header>
  {#if page.error}
    <Alert text={page.error} ondismiss={() => (page.error = null)} />
  {/if}
  <div class="defaults-page__sections" role="tablist" aria-label={page.name}>
    {#each DEFAULTS_SECTIONS as name (name)}
      <button
        type="button"
        role="tab"
        class="defaults-page__section"
        class:defaults-page__section--active={page.section === name}
        aria-selected={page.section === name}
        onclick={() => (page.section = name)}
      >
        {i18n.t(`defaults.${name}`)}
      </button>
    {/each}
  </div>
  <div class="defaults-page__panel" role="tabpanel">
    {#if page.section === 'variables'}
      <p class="defaults-page__note">
        {i18n.t(page.isCollection ? 'variables.hint_collection' : 'variables.hint_folder')}
      </p>
      <RowsEditor bind:rows={page.draft.variables} labels={LABELS} />
      <BuiltInValues {onmanual} />
    {:else if page.section === 'auth'}
      <AuthEditor bind:auth={page.draft.auth} root={page.isCollection} />
    {:else if page.section === 'scripts'}
      <p class="defaults-page__note">{i18n.t('scripts.hint_around')}</p>
      <ScriptsEditor bind:scripts={page.draft.scripts} {assist} />
    {:else if page.section === 'docs'}
      <DocsEditor bind:docs={page.draft.docs} />
    {:else}
      <CertificateCheckField bind:check={page.draft.certificateCheck} root={page.isCollection} />
      <TransportFields bind:transport={page.draft.transport} root={page.isCollection} />
    {/if}
  </div>
</div>

<style>
  .defaults-page {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
    padding: var(--space-l);
    overflow-y: auto;
  }

  .defaults-page__header {
    display: flex;
    align-items: center;
    gap: var(--space-m);
  }

  .defaults-page__heading {
    flex: 1;
    min-width: 0;
  }

  .defaults-page__kind {
    color: var(--color-muted);
    font-size: var(--font-size-s);
  }

  .defaults-page__title {
    margin: 0;
    overflow: hidden;
    font-size: var(--font-size-l);
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .defaults-page__note {
    margin: 0;
    color: var(--color-muted);
    line-height: 1.5;
  }

  .defaults-page__sections {
    display: flex;
    gap: var(--space-xs);
    border-bottom: 1px solid var(--color-border);
  }

  .defaults-page__section {
    padding: var(--space-s);
    border: 0;
    background: transparent;
    color: var(--color-muted);
    font-weight: 500;
    cursor: pointer;
  }

  .defaults-page__section--active {
    color: var(--color-text);
    box-shadow: inset 0 -2px 0 var(--color-accent);
  }

  .defaults-page__panel {
    display: flex;
    flex-direction: column;
    gap: var(--space-m);
  }
</style>
