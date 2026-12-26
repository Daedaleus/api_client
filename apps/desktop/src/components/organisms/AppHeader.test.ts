import { render, screen } from '@testing-library/svelte';
import { describe, expect, it } from 'vitest';

import AppHeader from './AppHeader.svelte';

describe('AppHeader', () => {
  it('shows the short name and the full one on hover', () => {
    render(AppHeader);
    expect(screen.getByText('CDog')).toHaveAttribute('title', 'Courierdog');
  });
});
