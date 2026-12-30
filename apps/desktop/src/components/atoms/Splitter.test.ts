import { fireEvent, render, screen } from '@testing-library/svelte';
import { describe, expect, it, vi } from 'vitest';

import Splitter from './Splitter.svelte';

function setup(orientation: 'vertical' | 'horizontal') {
  const onresize = vi.fn();
  render(Splitter, {
    orientation,
    label: 'Width',
    measure: () => 50,
    value: null,
    min: 10,
    max: 90,
    pixels: () => 2,
    onresize,
  });
  return { onresize, line: screen.getByRole('separator', { name: 'Width' }) };
}

describe('Splitter', () => {
  it('follows the pointer while it is held', async () => {
    const { onresize, line } = setup('vertical');
    await fireEvent.pointerMove(window, { clientX: 500 });
    expect(onresize).not.toHaveBeenCalled();
    await fireEvent.pointerDown(line, { button: 0, clientX: 100 });
    await fireEvent.pointerMove(window, { clientX: 120 });
    expect(onresize).toHaveBeenLastCalledWith(60);
    await fireEvent.pointerUp(window);
    await fireEvent.pointerMove(window, { clientX: 200 });
    expect(onresize).toHaveBeenCalledTimes(1);
    await fireEvent.pointerDown(line, { button: 2, clientX: 100 });
    await fireEvent.pointerMove(window, { clientX: 200 });
    expect(onresize).toHaveBeenCalledTimes(1);
  });

  it('moves with the keyboard and back with a double click', async () => {
    const { onresize, line } = setup('horizontal');
    for (const key of ['ArrowUp', 'ArrowDown', 'Home', 'End', 'ArrowLeft', 'a']) {
      await fireEvent.keyDown(line, { key });
    }
    await fireEvent.dblClick(line);
    expect(onresize.mock.calls).toEqual([[42], [58], [10], [90], [null]]);
  });
});
