import { expect, test, type Page } from '@playwright/test';

const run = (page: Page) => page.getByRole('button', { name: 'Run program' }).click();
const output = (page: Page) => page.locator('.program-output');
const status = (page: Page) => page.locator('.execution-status');
const editor = (page: Page) => page.getByRole('textbox', { name: 'Quix source code' });

async function replaceSource(page: Page, source: string) {
  await editor(page).click();
  await page.keyboard.press('Control+a');
  await page.keyboard.insertText(source);
}

test('homepage and documentation link to the real browser interpreter', async ({ page }) => {
  await page.goto('/quix/');
  await page.getByRole('link', { name: 'Try Quix online' }).click();
  await page.getByRole('button', { name: 'Check syntax' }).click();
  await expect(status(page)).toHaveText('Check passed');
  await run(page);
  await expect(output(page)).toHaveText('Hello World!');
  await expect(status(page)).toHaveText('Exited with code 0');
  await page.goto('/quix/book/modules/');
  await page.getByRole('link', { name: 'Try in Playground' }).click();
  await expect(page.getByRole('button', { name: 'Math.qxh', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Math.qxm', exact: true })).toBeVisible();
  await run(page);
  await expect(output(page)).toHaveText('42');
});

test('input, partial output and deliberately terse diagnostics', async ({ page }) => {
  await page.goto('/quix/playground/?example=input.qx');
  await page.getByLabel('Supply input before running, one value per line.').fill('Zoë\n');
  await run(page);
  await expect(output(page)).toContainText('Hello, Zoë!');
  await page.locator('#program-input').fill('');
  await run(page);
  await expect(status(page)).toHaveText('Execution failed');
  await expect(output(page)).toContainText('What is your name?');
  await expect(page.locator('.diagnostic')).toHaveText('Error at 0x3C: ACCEPT INPUT reached end of input');
  await expect(page.getByRole('button', { name: 'Go to error' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Insert multiplication symbol' })).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Insert division symbol' })).toHaveCount(0);
});

test('manual editing preserves layout and stop allows another execution', async ({ page }) => {
  await page.goto('/quix/playground/');
  const infinite = [
    '000010 IDENTIFICATION DIVISION;',
    '000020 PROGRAM-ID. Forever;',
    '000030 PROCEDURE DIVISION;',
    '000040     LET $i : INTEGER = 0;',
    '000050     PERFORM VARYING $i FROM 0 BY 1 UNTIL NO;',
    '000060         SET $i TO 0;',
    '000070     END PERFORM;',
    '000080     EXIT PROGRAM WITH 0;',
    '000090 END PROGRAM Forever;', '',
  ].join('\n');
  await replaceSource(page, infinite);
  await run(page);
  await expect(status(page)).toHaveText('Running…');
  await page.getByRole('button', { name: 'Stop', exact: true }).click();
  await expect(status(page)).toHaveText('Stopped');
  page.once('dialog', (dialog) => dialog.accept());
  await page.getByRole('button', { name: 'Reset' }).click();
  await run(page);
  await expect(output(page)).toHaveText('Hello World!');
  await replaceSource(page, '0'.repeat(73));
  await expect(page.locator('.editor-status')).toContainText('1 overlong line');
  await expect(page.locator('.editor-status')).toContainText('Missing final newline');
  await page.getByRole('button', { name: 'Check syntax' }).click();
  await expect(status(page)).toHaveText('Check failed');
  await expect(page.locator('.diagnostic')).toHaveText('Error: physical lines may not exceed 72 characters');
});

test('mobile editor is contained and input example runs', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 });
  await page.goto('/quix/playground/?example=permit.qx');
  await run(page);
  await expect(output(page)).toContainText('Pages to file: 6');
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(390);
});
