import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { parse } from 'node-html-parser';
import { createServer } from 'vite';
import { LOCALES, TRANSLATED_LOCALES } from '../i18n/translate.mjs';

const output = new URL('../dist/', import.meta.url);
const read = (path) => readFileSync(new URL(path, output), 'utf8');
const sitemap = read('sitemap.xml');
const locales = ['', ...TRANSLATED_LOCALES.map((locale) => locale.code + '/')];

for (const locale of locales) {
  const home = parse(read(locale + 'index.html'));
  assert.equal(home.querySelectorAll('a[href*="widgets.html"]').length, 0);
  assert.ok(read(locale + 'widgets.html').includes('location.replace'));
  assert.ok(home.querySelector('.hero-visual .hero-heading'));
  assert.ok(home.querySelector('.hero-visual + .hero-license'));
  assert.equal(
    home.querySelector('#hero .hero-subtitle, #hero .hero-gallery'),
    null
  );
  assert.match(
    home.querySelector('#performance .perf-shot img').getAttribute('src'),
    /telemetry-/
  );
  assert.ok(home.querySelector('#hero .race-overlay:not([hidden])'));
  const widgets = home.querySelectorAll(
    '#hero .race-overlay .hero-overlay-widget'
  );
  const sources = new Set(widgets.map((widget) => widget.getAttribute('src')));
  assert.equal(sources.size, 10);
  for (const source of sources) {
    assert.ok(existsSync(new URL(source, new URL(locale, output))), source);
  }
  assert.equal(home.querySelectorAll('#hero [data-pick]').length, 0);
  assert.equal(
    home.querySelectorAll('.hero-message .hero-buttons a').length,
    3
  );
  assert.ok(home.querySelector('.hero-message [data-download]'));
  assert.equal(home.querySelector('.lens'), null);
  assert.equal(home.querySelectorAll('.device-choice').length, 4);
  for (const shot of home.querySelectorAll('.layout-shot')) {
    assert.ok(shot.getAttribute('sizes').includes('2560px'));
    assert.ok(
      shot.getAttribute('srcset').includes(shot.getAttribute('src') + ' 2560w')
    );
  }

  assert.equal(home.querySelectorAll('.wg-item').length, 33);
  assert.ok(home.querySelector('#winter-settings'));
  assert.equal(home.querySelectorAll('h1').length, 1);
  const download = home.querySelector('#download [data-download]');
  assert.equal(download.getAttribute('target'), '_blank');
  assert.equal(download.getAttribute('rel'), 'noopener noreferrer');
  assert.ok(
    home.querySelector('a[href="https://github.com/mvoof/Marble-Trace"]')
  );
  assert.ok(
    sitemap.includes(
      home.querySelector('link[rel=canonical]').getAttribute('href')
    )
  );
  JSON.parse(
    home.querySelector('script[type="application/ld+json"]').textContent
  );

  for (const element of home.querySelectorAll(
    'img[src],script[src],link[rel=stylesheet],a[data-lang]'
  )) {
    const source = element.getAttribute('src') ?? element.getAttribute('href');
    if (source && !source.startsWith('http')) {
      assert.ok(existsSync(new URL(locale + source, output)), locale + source);
    }
  }
  for (const section of [
    'hero',
    'widgets',
    'controls',
    'screens',
    'layouts',
    'analysis',
    'crew',
    'performance',
    'faq',
    'download',
    'open-source',
  ]) {
    assert.ok(home.querySelector('#' + section), section);
  }

  assert.equal(home.querySelectorAll('.wg-item').length, 33);
  assert.equal(home.querySelectorAll('.wg-setup').length, 101);

  for (const item of home.querySelectorAll('.wg-item')) {
    const key = item.getAttribute('data-widget');
    assert.ok(home.querySelector('[data-setups-for="' + key + '"] img'), key);
    assert.ok(
      home
        .querySelector('#' + item.getAttribute('data-desc-id'))
        .textContent.trim(),
      key
    );
    assert.ok(
      home.querySelector('.catalog-item a[href="#widgets/' + key + '"]'),
      key
    );
  }
}

console.log(
  'Verified the home page and gallery in ' + locales.length + ' languages.'
);

const checkLanguages = (page, locale, address) => {
  assert.equal(
    page.querySelector('html').getAttribute('lang'),
    locale.htmlLang
  );
  for (const target of LOCALES) {
    const links = page.querySelectorAll('[data-lang="' + target.code + '"]');
    assert.ok(links.length);
    for (const link of links) {
      const expected = target.code === 'en' ? '/' : '/' + target.code + '/';
      assert.equal(
        new URL(link.getAttribute('href'), address).pathname,
        expected
      );
    }
  }
};

const server = await createServer({
  server: { host: '127.0.0.1', port: 0 },
  logLevel: 'error',
});
try {
  await server.listen();
  const base = server.resolvedUrls.local[0];
  for (const locale of LOCALES) {
    const prefix = locale.code === 'en' ? '' : locale.code + '/';
    const address = new URL(prefix, base);
    const response = await fetch(address);
    checkLanguages(parse(await response.text()), locale, address);
    checkLanguages(parse(read(prefix + 'index.html')), locale, address);
  }
  const recovered = await fetch(new URL('ru/es/?test=1', base));
  assert.equal(recovered.url, new URL('es/?test=1', base).href);
} finally {
  await server.close();
}
