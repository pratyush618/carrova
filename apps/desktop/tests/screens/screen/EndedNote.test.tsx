import { screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { EndedNote } from '@/screens/screen/EndedNote';
import { renderScreen } from '../../support/render';

describe('EndedNote', () => {
  it('says who stopped, for how long and why', () => {
    renderScreen(
      <EndedNote
        ended={{
          peer_name: 'Desk PC',
          title_key: 'stopped_viewing',
          why_key: 'locked',
          minutes: 12,
        }}
        onDismiss={vi.fn()}
      />,
    );
    expect(screen.getByRole('status')).toHaveTextContent(
      'Desk PC stopped viewing this screen Watched for 12 min. The screen locked.',
    );
  });
});
