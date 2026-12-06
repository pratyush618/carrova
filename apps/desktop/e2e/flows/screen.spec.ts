import { expect, test } from '@playwright/test';
import { consoleErrors, expectAccessible, openApp } from './support';

// The fake's Pixel 8 allows screen sharing and says yes a few steps after it
// is asked; Desk PC's own setting is Never. The fake's frames are not real
// video, so this checks what the UI says, not the picture.
test('view a phone screen, share this one, then stop each (fake port)', async ({ page }) => {
  const errors = consoleErrors(page);
  await openApp(page, 'linked');
  const nav = page.getByRole('navigation', { name: 'Main' });
  await nav.getByRole('button', { name: 'Nearby' }).click();
  await page.getByRole('radio', { name: 'List' }).click();
  await page.getByRole('button', { name: 'Open: Desk PC' }).click();
  await expect(page.getByRole('button', { name: 'View screen' })).toBeDisabled();
  await expect(page.getByText('Never on Desk PC')).toBeVisible();

  await nav.getByRole('button', { name: 'Nearby' }).click();
  await page.getByRole('radio', { name: 'List' }).click();
  await page.getByRole('button', { name: 'Open: Pixel 8' }).click();
  await expect(page.getByRole('radiogroup', { name: 'Screen sharing' })).toBeVisible();
  await expectAccessible(page, 'device page with screen sharing');

  await page.getByRole('button', { name: 'View screen' }).click();
  await expect(
    page.getByText('Waiting for Pixel 8. Someone there needs to allow it.'),
  ).toBeVisible();
  const viewer = page.getByRole('region', { name: "Pixel 8's screen" });
  await expect(viewer).toBeVisible();
  await expect(viewer.getByRole('img', { name: "Pixel 8's screen, live" })).toBeAttached();
  await expectAccessible(page, 'viewer');
  await viewer.getByRole('button', { name: 'End' }).click();
  await expect(viewer).toHaveCount(0);
  await expect(page.getByText('Pixel 8 stopped showing its screen')).toBeVisible();
  await page.screenshot({ path: 'test-results/screen-ended.png' });
  await page.getByRole('button', { name: 'Dismiss' }).click();

  await page.getByRole('button', { name: 'Share screen' }).click();
  await expect(page.getByText('Pixel 8 asks its user before it shows your screen.')).toBeVisible();
  const bar = page.getByRole('region', { name: 'Pixel 8 is viewing this screen' });
  await expect(bar).toBeVisible();
  await expect(bar.getByText('Everything on this screen is visible to Pixel 8.')).toBeVisible();
  await expect(bar.getByText(/\d\d:\d\d/)).toBeVisible();
  await expectAccessible(page, 'share bar');
  await page.screenshot({ path: 'test-results/screen-sharebar.png' });
  // In its own narrow window a long name is cut, never the timer after it.
  await bar.evaluate((el) => {
    el.classList.add('s-sharebar--window');
    el.style.inlineSize = '260px';
  });
  const text = await bar.locator('.s-sharebar__text').boundingBox();
  const timer = await bar.locator('.s-sharebar__timer').boundingBox();
  expect(timer && text && timer.x + timer.width <= text.x + text.width + 1).toBe(true);
  await bar.getByRole('button', { name: 'Stop' }).click();
  await expect(bar).toHaveCount(0);
  await expect(page.getByText('Pixel 8 stopped viewing this screen')).toBeVisible();
  expect(errors).toEqual([]);
});

test('Settings › Screen sharing: nobody can ask (fake port)', async ({ page }) => {
  const errors = consoleErrors(page);
  await openApp(page, 'linked');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page
    .getByRole('navigation', { name: 'Settings sections' })
    .getByRole('button', { name: 'Screen sharing' })
    .click();
  const who = page.getByRole('radiogroup', { name: 'Who can ask to see this screen' });
  await who.getByRole('radio', { name: 'No one' }).click();
  await expect(who.getByRole('radio', { name: 'No one' })).toBeChecked();
  await expect(page.getByText('Always on')).toBeVisible();
  await expectAccessible(page, 'screen settings');
  expect(errors).toEqual([]);
});
