import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { renderPhone } from '../../support/phone';

/** From Home, open the linked computer's page. */
async function openComputer(user: ReturnType<typeof userEvent.setup>) {
  await user.click(await screen.findByRole('button', { name: /Desk PC/ }));
  await screen.findByRole('button', { name: 'Share screen' });
}

// The fake's Desk PC lets this phone ask for its screen and says yes a few steps later.
describe('screen sharing on the phone', () => {
  it('share_screen_shows_system_step, then the indicator with Stop', async () => {
    const user = userEvent.setup();
    const { port } = await renderPhone({ scenario: 'linked' });
    await openComputer(user);

    await user.click(screen.getByRole('button', { name: 'Share screen' }));
    expect(
      await screen.findByText(
        'Desk PC asks its user first. Then Android asks you to start sharing.',
      ),
    ).toBeInTheDocument();
    const bar = await screen.findByRole('region', { name: 'Desk PC is viewing this screen' });
    expect(within(bar).getByText(/\d\d:\d\d/)).toBeInTheDocument();

    const stop = vi.spyOn(port, 'screenStop');
    await user.click(within(bar).getByRole('button', { name: 'Stop' }));
    expect(stop).toHaveBeenCalledOnce();
    expect(await screen.findByText('Desk PC stopped viewing this screen')).toBeInTheDocument();
  });

  it('stop_from_notification_ends_session: the indicator goes, the end note shows', async () => {
    const user = userEvent.setup();
    const { port } = await renderPhone({ scenario: 'linked' });
    await openComputer(user);
    await user.click(screen.getByRole('button', { name: 'Share screen' }));
    const bar = await screen.findByRole('region', { name: 'Desk PC is viewing this screen' });

    // The ongoing notification's Stop calls `screen_stop` outside this page.
    const { sharing } = await port.screenSessions(Date.now());
    if (sharing === null) throw new Error('not sharing');
    await port.screenStop(sharing.id);

    expect(await screen.findByText('Desk PC stopped viewing this screen')).toBeInTheDocument();
    expect(bar).not.toBeInTheDocument();
  });

  it('phone_viewer_uses_shared_decoder: shows the computer full screen and answers its frames', async () => {
    const user = userEvent.setup();
    const { port } = await renderPhone({ scenario: 'linked' });
    const attach = vi.spyOn(port, 'screenAttach');
    const done = vi.spyOn(port, 'screenFrameDone');
    await openComputer(user);

    await user.click(screen.getByRole('button', { name: 'View screen' }));
    const viewer = await screen.findByRole('region', { name: "Desk PC's screen" });
    expect(within(viewer).getByRole('img', { name: "Desk PC's screen, live" })).toBeInTheDocument();
    expect(attach).toHaveBeenCalled();
    // No WebCodecs here: the shared decoder answers every frame, so credits come back.
    await vi.waitFor(() => {
      expect(done).toHaveBeenCalled();
    });

    await user.click(within(viewer).getByRole('button', { name: 'End' }));
    expect(await screen.findByText('Desk PC stopped showing its screen')).toBeInTheDocument();
    expect(viewer).not.toBeInTheDocument();
  });

  it('Settings › Screen sharing: who can ask, and the indicator that is always on', async () => {
    const user = userEvent.setup();
    const { port } = await renderPhone({ scenario: 'linked' });
    const save = vi.spyOn(port, 'setScreenSettings');
    await user.click(await screen.findByRole('button', { name: 'Settings' }));

    const who = await screen.findByRole('radiogroup', { name: 'Who can ask to see this screen' });
    await user.click(within(who).getByRole('radio', { name: 'No one' }));
    expect(save).toHaveBeenCalledWith({ who_can_ask: 'no_one', new_links: 'ask' });
    expect(
      screen.getByText('Android shows its own chip too. Neither can be hidden.', { exact: false }),
    ).toBeInTheDocument();
  });
});
