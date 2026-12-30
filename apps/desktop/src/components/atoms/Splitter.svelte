<script lang="ts">
  interface Props {
    /** The line itself: `vertical` between columns, `horizontal` between rows. */
    orientation: 'vertical' | 'horizontal';
    /** Accessible name: what it resizes. */
    label: string;
    /** The size of the area before the line, as it is on screen. */
    measure: () => number;
    /** The size as set; `null` as designed. */
    value: number | null;
    min: number;
    max: number;
    /** How many pixels one unit of the size has. */
    pixels?: () => number;
    /** The new size; `null` after a double click: as designed. */
    onresize: (size: number | null) => void;
  }

  let {
    orientation,
    label,
    measure,
    value,
    min,
    max,
    pixels = () => 1,
    onresize,
  }: Props = $props();

  /** How far an arrow key moves the line, in pixels. */
  const STEP = 16;

  let drag = $state<{ from: number; size: number } | null>(null);

  const along = (event: PointerEvent) =>
    orientation === 'vertical' ? event.clientX : event.clientY;

  function pointerdown(event: PointerEvent) {
    if (event.button !== 0) return;
    // No text is selected on the way.
    event.preventDefault();
    (event.currentTarget as HTMLElement).focus();
    drag = { from: along(event), size: measure() };
  }

  function pointermove(event: PointerEvent) {
    if (drag) onresize(drag.size + (along(event) - drag.from) / pixels());
  }

  function keydown(event: KeyboardEvent) {
    const keys =
      orientation === 'vertical' ? ['ArrowLeft', 'ArrowRight'] : ['ArrowUp', 'ArrowDown'];
    const direction = [-1, 1][keys.indexOf(event.key)];
    if (direction !== undefined) onresize(measure() + (direction * STEP) / pixels());
    else if (event.key === 'Home') onresize(min);
    else if (event.key === 'End') onresize(max);
    else return;
    event.preventDefault();
  }
</script>

<svelte:window
  onpointermove={pointermove}
  onpointerup={() => (drag = null)}
  onpointercancel={() => (drag = null)}
/>

<!-- A focusable separator is a widget (WAI-ARIA window splitter). -->
<!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
<div
  class="splitter splitter--{orientation}"
  class:splitter--dragging={drag !== null}
  role="separator"
  tabindex="0"
  aria-label={label}
  aria-orientation={orientation}
  aria-valuemin={min}
  aria-valuemax={max}
  aria-valuenow={value ?? undefined}
  onpointerdown={pointerdown}
  onkeydown={keydown}
  ondblclick={() => onresize(null)}
></div>

<style>
  /* Wider than the line that is seen, so it is easy to grab. */
  .splitter {
    position: relative;
    z-index: 1;
    flex: none;
    touch-action: none;
  }

  .splitter--vertical {
    width: 9px;
    margin: 0 -4px;
    cursor: col-resize;
  }

  .splitter--horizontal {
    height: 9px;
    margin: -4px 0;
    cursor: row-resize;
  }

  .splitter::after {
    content: '';
    position: absolute;
    inset: 0;
    margin: auto;
    border-radius: 2px;
    background: transparent;
  }

  .splitter--vertical::after {
    width: 3px;
  }

  .splitter--horizontal::after {
    height: 3px;
    width: 100%;
  }

  .splitter:hover::after,
  .splitter:focus-visible::after,
  .splitter--dragging::after {
    background: var(--color-accent);
  }

  .splitter:focus-visible {
    outline: none;
  }
</style>
