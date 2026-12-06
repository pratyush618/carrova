import { expect, test } from '@playwright/test';
import { consoleErrors, expectAccessible } from './support';

test.use({ viewport: { width: 412, height: 860 } });

// The phone app over the fake port: its Desk PC lets the phone ask for its
// screen and says yes a few steps later. The fake's frames are not real
// video, so this checks what the UI says, not the picture.
test('phone: share this screen with a computer, view its screen, stop each (fake port)', async ({
  page,
}) => {
  const errors = consoleErrors(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/?fake=linked&os=android');
  await page.getByRole('button', { name: /Desk PC/ }).click();
  await expect(page.getByRole('button', { name: 'Share screen' })).toBeVisible();
  await expectAccessible(page, 'phone device page with screen actions');

  await page.getByRole('button', { name: 'Share screen' }).click();
  await expect(
    page.getByText('Desk PC asks its user first. Then Android asks you to start sharing.'),
  ).toBeVisible();
  const bar = page.getByRole('region', { name: 'Desk PC is viewing this screen' });
  await expect(bar).toBeVisible();
  await expect(bar.getByText(/\d\d:\d\d/)).toBeVisible();
  await expectAccessible(page, 'phone share indicator');
  await page.screenshot({ path: 'test-results/phone-screen-sharing.png' });
  await bar.getByRole('button', { name: 'Stop' }).click();
  await expect(bar).toHaveCount(0);
  await expect(page.getByText('Desk PC stopped viewing this screen')).toBeVisible();
  await page.screenshot({ path: 'test-results/phone-screen-ended.png' });
  await page.getByRole('button', { name: 'Dismiss' }).click();

  await page.getByRole('button', { name: 'View screen' }).click();
  const viewer = page.getByRole('region', { name: "Desk PC's screen" });
  await expect(viewer).toBeVisible();
  await expect(viewer.getByRole('img', { name: "Desk PC's screen, live" })).toBeAttached();
  await expectAccessible(page, 'phone viewer');
  await page.screenshot({ path: 'test-results/phone-screen-viewer.png' });
  await viewer.getByRole('button', { name: 'End' }).click();
  await expect(viewer).toHaveCount(0);
  await expect(page.getByText('Desk PC stopped showing its screen')).toBeVisible();
  expect(errors).toEqual([]);
});

test('phone: Settings › Screen sharing (fake port)', async ({ page }) => {
  const errors = consoleErrors(page);
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto('/?fake=linked&os=android');
  await page.getByRole('button', { name: 'Settings' }).click();
  const who = page.getByRole('radiogroup', { name: 'Who can ask to see this screen' });
  await who.getByRole('radio', { name: 'No one' }).click();
  await expect(who.getByRole('radio', { name: 'No one' })).toBeChecked();
  await expect(page.getByText('Sharing indicator')).toBeVisible();
  await who.scrollIntoViewIfNeeded();
  await expectAccessible(page, 'phone screen settings');
  await page.screenshot({ path: 'test-results/phone-screen-settings.png' });
  expect(errors).toEqual([]);
});
