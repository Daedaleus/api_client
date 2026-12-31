import { render, screen } from '@testing-library/svelte';
import userEvent from '@testing-library/user-event';
import { beforeEach, describe, expect, it, vi } from 'vitest';

import { i18n } from '../../lib/i18n/i18n.svelte';
import BuiltInValues from './BuiltInValues.svelte';

describe('BuiltInValues', () => {
  beforeEach(() => i18n.setLocale('en'));

  it('lists the values with what they give now, to copy', async () => {
    const user = userEvent.setup();
    const onmanual = vi.fn();
    render(BuiltInValues, { onmanual });
    await user.click(screen.getByText(/Built-in values/));
    const now = await screen.findByRole('button', { name: '{{$now +1h}}' });
    expect(now.closest('li')).toHaveTextContent(/\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d/);
    expect(screen.getByRole('button', { name: '{{$uuid}}' }).closest('li')).toHaveTextContent(
      'random UUID',
    );

    await user.click(now);
    expect(await screen.findByRole('status')).toHaveTextContent('copied');
    expect(await navigator.clipboard.readText()).toBe('{{$now +1h}}');

    await user.click(screen.getByRole('button', { name: /manual/ }));
    expect(onmanual).toHaveBeenCalled();
  });
});
