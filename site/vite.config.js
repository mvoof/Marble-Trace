import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { defineConfig } from 'vite';
import {
  TRANSLATED_LOCALES,
  loadDictionary,
  translatePage,
} from './i18n/translate.mjs';

// Preserve old bookmarks without publishing a second gallery.
const legacyGallery = `<!doctype html><meta charset="utf-8"><meta name="robots" content="noindex">
<script>
  const key = location.hash.slice(1);
  location.replace('./#widgets' + (/^[a-z0-9-]+$/.test(key) ? '/' + key : ''));
</script>
<a href="./#widgets">Marble Trace</a>`;

const ROOT = dirname(fileURLToPath(import.meta.url));
const localeCodes = TRANSLATED_LOCALES.map((locale) => locale.code).join('|');
const LOCALE_PATH = new RegExp('^/(' + localeCodes + ')(/(?:index[.]html)?)?$');
const NESTED_LOCALE = new RegExp(
  '^(?:/(?:' + localeCodes + '))+/(' + localeCodes + ')(?:/(?:index[.]html)?)?$'
);

/**
 * Every language besides English is a copy of index.html translated from
 * i18n/<code>.json. The build writes it to dist/<code>/index.html from the
 * finished English page, hashed asset names and all; the dev server builds
 * the same page on request, so /ru/ can be checked before a build.
 */
const localizedPages = () => {
  let outDir = 'dist';

  const report = (locale, missing) => {
    if (missing.length) {
      console.warn(
        `[i18n] ${locale.code}: ${missing.length} untranslated, left in English ` +
          `(run npm run i18n:check)`
      );
    }
  };

  return {
    name: 'marble-trace-localized-pages',

    configResolved(config) {
      outDir = join(config.root, config.build.outDir);
    },

    configureServer(server) {
      server.middlewares.use(async (request, response, next) => {
        const path = (request.url || '').split('?')[0];
        const nested = NESTED_LOCALE.exec(path);
        if (nested) {
          const query = request.url.slice(path.length);
          response.writeHead(302, { Location: '/' + nested[1] + '/' + query });
          response.end();

          return;
        }

        if (path.endsWith('/widgets.html')) {
          response.setHeader('Content-Type', 'text/html; charset=utf-8');
          response.end(legacyGallery);

          return;
        }

        const match = LOCALE_PATH.exec(path);
        const locale =
          match && TRANSLATED_LOCALES.find((entry) => entry.code === match[1]);

        if (!locale) {
          next();

          return;
        }

        if (!match[2]) {
          response.statusCode = 302;
          response.setHeader('Location', `/${locale.code}/`);
          response.end();

          return;
        }

        try {
          const source = readFileSync(join(ROOT, 'index.html'), 'utf8');
          const english = await server.transformIndexHtml('/', source);
          const { html, missing } = translatePage(
            english,
            locale,
            loadDictionary(locale.code)
          );

          report(locale, missing);
          response.setHeader('Content-Type', 'text/html; charset=utf-8');
          response.end(html);
        } catch (error) {
          next(error);
        }
      });
    },

    closeBundle() {
      const english = readFileSync(join(outDir, 'index.html'), 'utf8');

      writeFileSync(join(outDir, 'widgets.html'), legacyGallery);

      for (const locale of TRANSLATED_LOCALES) {
        const { html, missing } = translatePage(
          english,
          locale,
          loadDictionary(locale.code)
        );
        const directory = join(outDir, locale.code);

        mkdirSync(directory, { recursive: true });
        writeFileSync(join(directory, 'index.html'), html);
        writeFileSync(join(directory, 'widgets.html'), legacyGallery);
        report(locale, missing);
      }
    },
  };
};

const IMAGE_MANIFEST = join(ROOT, 'assets', 'img', 'manifest.json');
const IMG_TAG = /<img\b[^>]*>/g;
const DEFAULT_SIZES = '100vw';

/**
 * Every <img> whose source has WebP copies (npm run images) is served as
 * those copies: the widest as src, all of them as srcset, and the source's
 * own size as width/height so the box is held before the picture arrives.
 * A `sizes` written on the tag is kept; without one the picture is assumed
 * to span the screen. Runs before Vite resolves the URLs, so the copies are
 * hashed and bundled like any other asset.
 */
const responsiveImages = () => {
  const manifest = existsSync(IMAGE_MANIFEST)
    ? JSON.parse(readFileSync(IMAGE_MANIFEST, 'utf8'))
    : {};

  const attribute = (tag, name) => {
    const match = new RegExp(`\\s${name}="([^"]*)"`).exec(tag);

    return match ? match[1] : null;
  };

  const rewrite = (tag) => {
    const src = attribute(tag, 'src');
    const entry = src && manifest[src];

    if (!entry) {
      if (src && /^assets\/(widgets|control|why|screens|layouts)\//.test(src)) {
        console.warn(`[images] no WebP copies for ${src} (run npm run images)`);
      }

      return tag;
    }

    // Keep fine HUD lettering intact by serving the original WebP at full size.
    const original =
      src.startsWith('assets/layouts/') ||
      src === 'assets/why/hero-cockpit.webp';
    const widest = entry.variants[entry.variants.length - 1];
    const candidates = original
      ? [
          ...entry.variants.filter((variant) => variant.width < entry.width),
          { path: src, width: entry.width },
        ]
      : entry.variants;
    const srcset = candidates
      .map((variant) => `${variant.path} ${variant.width}w`)
      .join(', ');
    const extra = [
      `srcset="${srcset}"`,
      attribute(tag, 'sizes') ? '' : `sizes="${DEFAULT_SIZES}"`,
      attribute(tag, 'width') ? '' : `width="${entry.width}"`,
      attribute(tag, 'height') ? '' : `height="${entry.height}"`,
    ]
      .filter(Boolean)
      .join(' ');

    return tag
      .replace(`src="${src}"`, `src="${original ? src : widest.path}"`)
      .replace(/^<img\b/, `<img ${extra}`);
  };

  return {
    name: 'marble-trace-responsive-images',
    transformIndexHtml: {
      order: 'pre',
      handler: (html) => html.replace(IMG_TAG, rewrite),
    },
  };
};

const APP_PACKAGE = join(ROOT, '..', 'package.json');
const APP_VERSION_PLACEHOLDER = '__APP_VERSION__';

/**
 * The app's version in the page's structured data comes from the app's own
 * package.json, so a release never leaves the search snippet behind; the
 * deploy workflow rebuilds the site when that file changes.
 */
const appVersion = () => {
  const versionSource = existsSync(APP_PACKAGE)
    ? APP_PACKAGE
    : join(ROOT, 'package.json');
  const { version } = JSON.parse(readFileSync(versionSource, 'utf8'));

  return {
    name: 'marble-trace-app-version',
    transformIndexHtml: {
      order: 'pre',
      handler: (html) => html.replaceAll(APP_VERSION_PLACEHOLDER, version),
    },
  };
};

const SITEMAP_LASTMOD = /<lastmod>[^<]*<\/lastmod>/g;

/**
 * public/sitemap.xml is copied as written; the build stamps every <lastmod>
 * with the day it ran, which is the day the published pages last changed.
 */
const sitemapLastmod = () => {
  let outDir = 'dist';

  return {
    name: 'marble-trace-sitemap-lastmod',
    apply: 'build',

    configResolved(config) {
      outDir = join(config.root, config.build.outDir);
    },

    closeBundle() {
      const sitemap = join(outDir, 'sitemap.xml');
      const today = new Date().toISOString().slice(0, 10);

      writeFileSync(
        sitemap,
        readFileSync(sitemap, 'utf8').replace(
          SITEMAP_LASTMOD,
          `<lastmod>${today}</lastmod>`
        )
      );
    },
  };
};

// Relative base so the built site works from any location: domain root,
// a sub-path (e.g. GitHub Pages /Marble-Trace/), or opened straight from disk.
// Nothing is inlined: a data: URI in a srcset is one more thing the translated
// pages' URL rebasing has to step around, and every picture is a file anyway.
export default defineConfig({
  base: './',
  server: {
    fs: { allow: [ROOT] },
  },
  build: {
    assetsInlineLimit: 0,
  },
  plugins: [
    appVersion(),
    responsiveImages(),
    localizedPages(),
    sitemapLastmod(),
  ],
});
