// Builds the site into dist/. Needs the compiler: `cargo build --release`
// at the root of the repository, or NEXUS=/path/to/nexus.
import { cpSync, existsSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { layout, LANGS, SITE, href } from './src/ui.mjs';
import home from './src/pages/home.mjs';
import why from './src/pages/why.mjs';
import install from './src/pages/install.mjs';
import download from './src/pages/download.mjs';
import learn from './src/pages/learn.mjs';
import system from './src/pages/system.mjs';
import reference from './src/pages/reference.mjs';
import cli from './src/pages/cli.mjs';
import benchmarks from './src/pages/benchmarks.mjs';
import status from './src/pages/status.mjs';

const web = dirname(fileURLToPath(import.meta.url));
// The repository the pages are made from. `deploy.sh` points it at a clean
// copy of what is published, so that work in progress stays off the site.
const repo = process.env.NEXUS_REPO ?? resolve(web, '..');
const dist = join(web, 'dist');
const nexus = process.env.NEXUS ?? join(repo, 'target/release/nexus');
if (!existsSync(nexus)) throw new Error(`no compiler at ${nexus}: run \`cargo build --release\``);

const ctx = { web, repo, nexus };
const pages = [home, why, download, install, learn, system, reference, cli, benchmarks, status].flatMap((make) => make(ctx));

const write = (path, text) => {
  mkdirSync(dirname(join(dist, path)), { recursive: true });
  writeFileSync(join(dist, path), text);
};
rmSync(dist, { recursive: true, force: true });

const search = { en: [], th: [] };
for (const page of pages) {
  for (const lang of LANGS) {
    const t = (en, th) => (lang === 'th' ? th : en);
    const html = layout({ lang, page, body: page.body(t, lang) });
    write(join(href(lang, page.path).slice(1), 'index.html'), html);
    const headings = [...html.matchAll(/<h2 id="([^"]+)"[^>]*>(.*?)<\/h2>/g)].map(([, id, text]) => ({ id, text: text.replace(/<a [^>]*>#<\/a>/, '').replace(/<[^>]+>/g, '') }));
    search[lang].push({ t: page.title[lang], u: href(lang, page.path), k: 'page', s: page.lead?.[lang]?.replace(/<[^>]+>/g, '') ?? '' });
    for (const h of headings) search[lang].push({ t: h.text, u: `${href(lang, page.path)}#${h.id}`, k: 'section', s: page.title[lang] });
  }
}
for (const lang of LANGS) {
  const symbols = ctx.symbols.map((s) => ({ t: s.t, u: `${href(lang, s.p)}#${s.id}`, k: 'api', s: '' }));
  write(`assets/search-${lang}.json`, JSON.stringify([...search[lang], ...symbols]));
}

// One page for an address that is not there, in both languages.
const lost = {
  path: '404/', section: '', title: { en: 'Page not found', th: 'ไม่พบหน้านี้' },
  body: () => `<p>There is no page at this address. <a href="/">Go to the front page</a>.</p><p lang="th">ไม่มีหน้าตามที่อยู่นี้ <a href="/th/">กลับหน้าแรก</a></p>`,
};
write('404.html', layout({ lang: 'en', page: lost, body: lost.body() }).replace(/<link rel="(canonical|alternate)"[^>]*>\n/g, '').replace('href="/th/404/"', 'href="/th/"'));

cpSync(join(web, 'src/assets'), join(dist, 'assets'), { recursive: true, filter: (f) => !f.endsWith('_headers') });
cpSync(join(web, 'src/assets/_headers'), join(dist, '_headers'));
const fonts = [
  ...['400', '500', '600', '700'].flatMap((w) => ['latin', 'thai'].map((s) => ['ibm-plex-sans-thai', s, w])),
  ...['400', '600'].map((w) => ['ibm-plex-mono', 'latin', w]),
];
for (const [family, subset, weight] of fonts) {
  const file = `${family}-${subset}-${weight}-normal.woff2`;
  cpSync(join(web, 'node_modules/@fontsource', family, 'files', file), join(dist, 'assets/fonts', file), { recursive: true });
}
cpSync(join(web, 'node_modules/@fontsource/ibm-plex-sans-thai/LICENSE'), join(dist, 'assets/fonts/LICENSE-ibm-plex.txt'));

write('robots.txt', `User-agent: *\nAllow: /\nSitemap: ${SITE}/sitemap.xml\n`);
write('sitemap.xml', `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${pages.flatMap((p) => LANGS.map((l) => `<url><loc>${SITE}${href(l, p.path)}</loc></url>`)).join('\n')}\n</urlset>\n`);
console.log(`built ${pages.length * LANGS.length + 1} pages into ${dist}`);
