import { createRef } from 'react';
import { screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { Viewer } from '@/screens/screen/Viewer';
import { renderScreen } from '../../support/render';

const props = {
  peerName: 'Pixel 8',
  paused: false,
  slow: false,
  drawn: true,
  canvas: createRef<HTMLCanvasElement>(),
  onEnd: vi.fn(),
};

describe('Viewer', () => {
  it('shows the picture, and End stops it', async () => {
    const onEnd = vi.fn();
    renderScreen(<Viewer {...props} onEnd={onEnd} />);
    expect(screen.getByRole('region', { name: "Pixel 8's screen" })).toBeInTheDocument();
    expect(screen.getByRole('img', { name: "Pixel 8's screen, live" })).toBeInTheDocument();
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    await userEvent.setup().click(screen.getByRole('button', { name: 'End' }));
    expect(onEnd).toHaveBeenCalledOnce();
  });

  it('says it is connecting until a picture is drawn', () => {
    renderScreen(<Viewer {...props} drawn={false} />);
    expect(screen.getByRole('status')).toHaveTextContent('Connecting…');
  });

  it('says the sharer is locked while paused, and when the network is slow', () => {
    renderScreen(<Viewer {...props} paused slow />);
    expect(screen.getByText('Pixel 8 is locked')).toBeInTheDocument();
    expect(screen.getByText('Lower quality · slow network')).toBeInTheDocument();
  });
});
