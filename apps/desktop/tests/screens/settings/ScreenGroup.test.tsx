import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { ScreenGroup } from '@/screens/settings/ScreenGroup';
import { renderScreen } from '../../support/render';

describe('ScreenGroup', () => {
  it('changes who can ask and how new links start; states the bar and the lock', async () => {
    const onChange = vi.fn();
    renderScreen(
      <ScreenGroup
        screen={{
          settings: { who_can_ask: 'linked', new_links: 'ask' },
          failed: false,
          onChange,
        }}
      />,
    );
    const user = userEvent.setup();
    await user.click(screen.getByRole('radio', { name: 'No one' }));
    expect(onChange).toHaveBeenLastCalledWith({ who_can_ask: 'no_one' });
    await user.click(screen.getByRole('radio', { name: 'Always allow viewing' }));
    expect(onChange).toHaveBeenLastCalledWith({ new_links: 'on' });
    expect(screen.getByText('Always on')).toBeInTheDocument();
    expect(screen.getByText('Always')).toBeInTheDocument();
  });

  it('says so when a change was not saved', () => {
    renderScreen(<ScreenGroup screen={{ settings: null, failed: true, onChange: vi.fn() }} />);
    expect(screen.getByText("Couldn't change that. Try again.")).toBeInTheDocument();
  });
});
