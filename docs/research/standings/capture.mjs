import { chromium } from 'playwright';
import { writeFile } from 'node:fs/promises';
import assert from 'node:assert/strict';

const measure = async (panel) => {
  await document.fonts.ready;
  const find = (name) => panel.querySelector('[class*="_' + name + '_"]');
  const fontOf = (element) => {
    const { fontFamily, fontSize, fontWeight, lineHeight } =
      getComputedStyle(element);
    return { fontFamily, fontSize, fontWeight, lineHeight };
  };
  const origin = panel.getBoundingClientRect();
  const round = (value) => Math.round(value * 100) / 100;
  const bounds = (element) => {
    if (!element) {
      return null;
    }
    const rect = element.getBoundingClientRect();
    return [
      round(rect.x - origin.x),
      round(rect.y - origin.y),
      round(rect.width),
      round(rect.height),
    ];
  };
  const section = (element) =>
    element && { box: bounds(element), text: element.innerText };
  const rows = [...panel.querySelectorAll('[data-driver-row]')].map(
    (element) => {
      let fiber =
        element[
          Object.keys(element).find((key) => key.startsWith('__reactFiber'))
        ];
      const carIdx = fiber.return.return.memoizedProps.carIdx;
      while (!fiber.memoizedProps.group?.drivers) {
        fiber = fiber.return;
      }
      const driver = fiber.memoizedProps.group.drivers.find(
        (entry) => entry.carIdx === carIdx
      );
      const name = element.querySelector('[class*="_driverName_"]');
      const before = bounds(element);
      name.textContent = 'Driver ' + driver.carNumber;
      if (String(before) !== String(bounds(element))) {
        throw Error('Row resized');
      }
      return {
        box: before,
        radio: !!element.querySelector('[aria-label="On the radio"]'),
        player: driver.isPlayer,
        className: driver.carClassShortName,
        classId: driver.carClassId,
        classColor: driver.carClassColor,
        position: driver.position,
        classPosition: driver.classPosition,
        flag: element.querySelector('.fi')?.classList[1],
        cells: [...element.children].map((cell) => cell.innerText),
      };
    }
  );
  return {
    viewport: [innerWidth, innerHeight],
    scale: devicePixelRatio,
    panel: bounds(panel),
    font: getComputedStyle(panel).fontFamily,
    nameFont: fontOf(find('driverName')),
    numberFont: fontOf(find('carNumber')),
    grid: getComputedStyle(find('driverRow')).gridTemplateColumns,
    header: section(find('sessionHeader')),
    columns: section(find('headerRow')),
    rows,
    footer: section(find('sessionFooter')),
  };
};

const capture = async (page, scenario) => {
  const panel = page.locator('[class*="_standings_"]');
  await panel.locator('[data-driver-row]').first().waitFor({ timeout: 120000 });
  await page.waitForTimeout(1200);
  const data = await panel.evaluate(measure);
  assert.equal(data.scale, 1);
  assert.equal(data.rows.filter((row) => row.player).length, 1);
  const png = await panel.screenshot({ animations: 'disabled' });
  data.pixels = [png.readUInt32BE(16), png.readUInt32BE(20)];
  console.log(scenario, data.pixels, data.rows.length);
  await writeFile(scenario + '.png', png);
  const fixture = new URL(
    '../../../apps/desktop/assets/standings/' + scenario + '.json',
    import.meta.url
  );
  await writeFile(fixture, JSON.stringify(data, null, 2) + '\n');
};

const app = await chromium.connectOverCDP('http://127.0.0.1:9337');
const main = app
  .contexts()
  .flatMap((context) => context.pages())
  .find((page) => page.url().endsWith('/main.html'));
await capture(main, 'tauri');
await app.close();
const browser = await chromium.launch({ channel: 'msedge' });
const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
for (const scenario of ['default', 'minimal-columns', 'with-all-columns']) {
  await page.goto(
    'http://127.0.0.1:6012/iframe.html?id=widgets-standingswidget--' +
      scenario +
      '&viewMode=story',
    { timeout: 120000 }
  );
  await capture(page, scenario);
}
await browser.close();
