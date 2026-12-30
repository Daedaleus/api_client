<script lang="ts">
  // Looks like a link, but asks the app to open something.
  import type { Snippet } from 'svelte';

  let { onclick, children }: { onclick: () => void; children: Snippet } = $props();
</script>

<button type="button" class="link-button" {onclick}>{@render children()}</button>

<style>
  .link-button {
    align-self: start;
    padding: 0;
    border: 0;
    background: none;
    color: var(--color-link);
    font: inherit;
    cursor: pointer;
  }

  .link-button:hover {
    text-decoration: underline;
  }
</style>
