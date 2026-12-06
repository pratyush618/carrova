import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import type { ShareBarView } from '@/bindings/ShareBarView';
import { ShareBar } from '@/screens/screen/ShareBar';
import { renderScreen } from '../../support/render';

const bar: ShareBarView = {
  id: 1,
  peer_name: 'Pixel 8',
  elapsed: '03:10',
  paused: false,
  note: 'everything_visible',
};

describe('ShareBar', () => {
  it('share_bar_shows_timer_and_stop', async () => {
    const onStop = vi.fn();
    renderScreen(<ShareBar bar={bar} onStop={onStop} />);
    expect(screen.getByRole('status')).toHaveTextContent('Pixel 8 is viewing this screen');
    expect(screen.getByText(/03:10/)).toBeInTheDocument();
    expect(
      screen.getByText('Everything on this screen is visible to Pixel 8.'),
    ).toBeInTheDocument();
    await userEvent.setup().click(screen.getByRole('button', { name: 'Stop' }));
    expect(onStop).toHaveBeenCalledOnce();
  });

  it('says it is paused while locked, and what protected apps show', () => {
    renderScreen(<ShareBar bar={{ ...bar, paused: true, note: 'protected' }} onStop={vi.fn()} />);
    expect(screen.getByRole('status')).toHaveTextContent('Paused while this computer is locked');
    expect(screen.queryByText(/03:10/)).not.toBeInTheDocument();
    expect(
      screen.getByText('Apps that protect their content show black to Pixel 8.'),
    ).toBeInTheDocument();
  });
});
