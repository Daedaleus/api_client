<script lang="ts">
  // Variables as rows, the collection and its environments as columns.
  import EnvironmentDot from '../atoms/EnvironmentDot.svelte';
  import Icon from '../atoms/Icon.svelte';
  import IconButton from '../atoms/IconButton.svelte';
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import {
    COLLECTION_COLUMN,
    type Cell,
    type Column,
    type EnvironmentTable,
  } from '../../lib/workspace/environment-table.svelte';

  interface Props {
    table: EnvironmentTable;
    /** The chosen environment's id. */
    active: string | null;
    onedit: (environmentId: string) => void;
    /** Creates an environment that belongs to this one. */
    onadd: (environmentId: string) => void;
  }

  let { table, active, onedit, onadd }: Props = $props();

  const PLACEHOLDERS: Record<Cell['state'], string> = {
    set: 'variables.empty_value',
    off: 'variables.off',
    inherited: 'variables.inherited',
    missing: 'variables.missing',
    empty: 'variables.empty',
  };

  function title(column: Column): string {
    return column.id === COLLECTION_COLUMN ? i18n.t('variables.collection') : column.name;
  }

  function placeholder(cell: Cell): string {
    return cell.stored ? i18n.t('variables.stored_secret') : i18n.t(PLACEHOLDERS[cell.state]);
  }
</script>

<div class="variable-table">
  <table class="variable-table__table" aria-label={i18n.t('variables.title')}>
    <thead>
      <tr>
        <th class="variable-table__head variable-table__name" scope="col">
          {i18n.t('variables.variable')}
        </th>
        {#each table.columns as column (column.id)}
          <th class="variable-table__head" scope="col">
            <span class="variable-table__column">
              <EnvironmentDot color={column.color} />
              {title(column)}
              {#if column.id === active}
                <span class="variable-table__active">{i18n.t('variables.active')}</span>
              {/if}
              {#if column.id !== COLLECTION_COLUMN}
                <IconButton
                  icon="edit"
                  label={i18n.t('variables.edit', { name: column.name })}
                  onclick={() => onedit(column.id)}
                />
                <IconButton
                  icon="plus"
                  label={i18n.t('variables.add_below', { name: column.name })}
                  onclick={() => onadd(column.id)}
                />
              {/if}
            </span>
          </th>
        {/each}
        <th class="variable-table__head">
          <span class="variable-table__hidden">{i18n.t('env.remove_variable')}</span>
        </th>
      </tr>
    </thead>
    <tbody>
      {#each table.names as name (name)}
        <tr>
          <th class="variable-table__name" scope="row">
            <button
              type="button"
              class="variable-table__variable"
              class:variable-table__variable--explained={table.explained === name}
              aria-pressed={table.explained === name}
              title={i18n.t('variables.explain')}
              onclick={() => (table.explained = name)}
            >
              {name}
            </button>
          </th>
          {#each table.columns as column (column.id)}
            {@const cell = table.cell(column.id, name)}
            <td class="variable-table__cell">
              <span class="variable-table__field">
                <input
                  class="variable-table__input variable-table__input--{cell.state}"
                  type={cell.secret ? 'password' : 'text'}
                  spellcheck="false"
                  autocomplete="off"
                  aria-label={i18n.t('variables.value_of', { name, where: title(column) })}
                  placeholder={placeholder(cell)}
                  title={cell.state === 'off'
                    ? i18n.t('variables.off_hint')
                    : cell.secret
                      ? undefined
                      : cell.value}
                  value={cell.state === 'off' ? '' : cell.value}
                  readonly={column.readOnly}
                  onfocus={() => (table.explained = name)}
                  oninput={(event) => table.set(column.id, name, event.currentTarget.value)}
                />
                {#if !column.readOnly && table.canToggleSecret(column.id, name)}
                  <button
                    type="button"
                    class="variable-table__secret"
                    class:variable-table__secret--on={cell.secret}
                    aria-pressed={cell.secret}
                    aria-label={i18n.t('variables.secret_of', { name, where: title(column) })}
                    title={i18n.t('env.variable_secret')}
                    onclick={() => table.toggleSecret(column.id, name)}
                  >
                    <Icon name="lock" />
                  </button>
                {:else if cell.stored}
                  <span class="variable-table__lock" title={i18n.t('variables.stored_secret_hint')}>
                    <Icon name="lock" />
                  </span>
                {/if}
              </span>
            </td>
          {/each}
          <td class="variable-table__cell">
            <IconButton
              icon="trash"
              label={i18n.t('variables.remove', { name })}
              onclick={() => table.remove(name)}
            />
          </td>
        </tr>
      {/each}
    </tbody>
  </table>
</div>

<style>
  .variable-table {
    flex: none;
    overflow-x: auto;
    border: 1px solid var(--color-border);
    border-radius: var(--radius);
  }

  .variable-table__table {
    width: 100%;
    border-collapse: separate;
    border-spacing: 0;
    text-align: left;
  }

  .variable-table__head {
    padding: var(--space-xs) var(--space-m);
    background: var(--color-raised);
    color: var(--color-muted);
    font-size: var(--font-size-s);
    font-weight: 600;
    white-space: nowrap;
  }

  .variable-table__column {
    display: flex;
    align-items: center;
    gap: var(--space-xs);
    min-height: 26px;
  }

  .variable-table__active {
    padding: 0 6px;
    border-radius: 9px;
    background: var(--color-accent);
    color: var(--color-accent-text);
    font-size: 11px;
  }

  .variable-table__name {
    position: sticky;
    left: 0;
    z-index: 1;
    padding: var(--space-xs) var(--space-m);
    background: var(--color-surface);
  }

  .variable-table__head.variable-table__name {
    background: var(--color-raised);
  }

  .variable-table__variable {
    padding: 2px var(--space-s);
    border: 1px solid transparent;
    border-radius: 6px;
    background: var(--color-raised);
    color: var(--color-link);
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    cursor: pointer;
  }

  .variable-table__variable:hover,
  .variable-table__variable--explained {
    border-color: currentColor;
  }

  .variable-table__name,
  .variable-table__cell {
    border-top: 1px solid var(--color-border);
  }

  .variable-table__head {
    border-top: 0;
  }

  .variable-table__cell {
    padding: var(--space-xs);
  }

  .variable-table__field {
    display: flex;
    align-items: center;
    gap: 2px;
  }

  .variable-table__input {
    flex: 1;
    min-width: 130px;
    height: 28px;
    padding: 0 var(--space-s);
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--color-text);
    font-family: var(--font-mono);
    font-size: var(--font-size-s);
    text-overflow: ellipsis;
  }

  .variable-table__input::placeholder {
    color: var(--color-muted);
  }

  .variable-table__input:hover:not(:read-only),
  .variable-table__input:focus {
    border-color: var(--color-border);
    background: var(--color-bg);
  }

  .variable-table__input--missing {
    background: var(--color-error-bg);
  }

  .variable-table__input--missing::placeholder {
    color: var(--color-error);
    font-weight: 600;
  }

  .variable-table__secret,
  .variable-table__lock {
    flex: none;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--color-muted);
  }

  .variable-table__secret {
    cursor: pointer;
    opacity: 0.45;
  }

  .variable-table__secret:hover,
  .variable-table__secret:focus-visible,
  .variable-table__secret--on {
    opacity: 1;
  }

  .variable-table__secret--on {
    color: var(--color-link);
  }

  .variable-table__hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
  }
</style>
