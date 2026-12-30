<script lang="ts">
  // The colour an environment is marked with; nothing without one.
  import { i18n } from '../../lib/i18n/i18n.svelte';
  import type { EnvironmentColor } from '../../lib/types';

  let { color }: { color: EnvironmentColor | null } = $props();
</script>

{#if color}
  <span
    class="environment-dot"
    style:background={`var(--color-environment-${color})`}
    role="img"
    aria-label={i18n.t(`env.color_${color}`)}
    title={i18n.t(`env.color_${color}`)}
  ></span>
{/if}

<style>
  .environment-dot {
    flex: none;
    width: 10px;
    height: 10px;
    border-radius: 50%;
  }
</style>
