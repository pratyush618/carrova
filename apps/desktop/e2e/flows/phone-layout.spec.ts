import { expect, test } from '@playwright/test';
import { consoleErrors, expectNoSidewaysOverflow } from './support';

// Every phone page fits the phone's width: nothing is cut off at the right edge.
// Small (320) and common (412) Android widths, over the fake port.
for (const width of [320, 412]) {
  test(`phone pages fit a ${String(width)} px wide screen (fake port)`, async ({ page }) => {
    const errors = consoleErrors(page);
    await page.setViewportSize({ width, height: 860 });
    await page.emulateMedia({ reducedMotion: 'reduce' });
    await page.goto('/?fake=linked&os=android');

    await expect(page.getByRole('button', { name: /Desk PC/ })).toBeVisible();
    await expectNoSidewaysOverflow(page, 'home');

    await page.getByRole('button', { name: /Desk PC/ }).click();
    await expect(page.getByRole('button', { name: 'View screen' })).toBeVisible();
    await expectNoSidewaysOverflow(page, 'computer page');

    await page.getByRole('button', { name: 'Share screen' }).click();
    await expect(
      page.getByRole('region', { name: 'Desk PC is viewing this screen' }),
    ).toBeVisible();
    await expectNoSidewaysOverflow(page, 'share bar');
    await page.getByRole('button', { name: 'Stop' }).click();
    await page.getByRole('button', { name: 'Dismiss' }).click();

    await page.getByRole('button', { name: 'View screen' }).click();
    const viewer = page.getByRole('region', { name: "Desk PC's screen" });
    await expect(viewer).toBeVisible();
    await expectNoSidewaysOverflow(page, 'viewer');
    await viewer.getByRole('button', { name: 'End' }).click();
    await page.getByRole('button', { name: 'Dismiss' }).click();

    await page.getByRole('button', { name: 'Back' }).first().click();
    await page.getByRole('button', { name: 'Activity', exact: true }).click();
    await expectNoSidewaysOverflow(page, 'activity');

    await page.getByRole('button', { name: 'Settings', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'Screen sharing' })).toBeVisible();
    await expectNoSidewaysOverflow(page, 'settings');

    await page.getByRole('button', { name: /Add a computer/ }).click();
    await expectNoSidewaysOverflow(page, 'add a computer');
    expect(errors).toEqual([]);
  });
}
