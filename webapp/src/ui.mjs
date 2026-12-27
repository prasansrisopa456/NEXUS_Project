// Shared pieces of every page: escaping, highlighting, code blocks, and the layout.
import { readFileSync, existsSync } from 'node:fs';
import { join } from 'node:path';

export const SITE = 'https://nexus-lang.co';
export const REPO = 'https://github.com/prasansrisopa456/NEXUS_Project';
export const LANGS = ['en', 'th'];

export const esc = (s) => String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;');
export const slug = (s) => s.toLowerCase().replace(/<[^>]*>/g, '').replace(/[`'"(),.:?!/\\]/g, '').trim().replace(/\s+/g, '-');

const KEYWORDS = new Set('as break const continue else enum extern false fn for if impl import in let loop match mut private pub return struct trait true unsafe while'.split(' '));
const PRIMITIVES = new Set('i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 bool str'.split(' '));
const TOKEN = /(\/\/[^\n]*)|("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])')|\b(\d[\d_]*(?:\.\d+)?)\b|([A-Za-z_]\w*)/g;

export function highlightNexus(code) {
  let out = '', at = 0, previous = '';
  for (const m of code.matchAll(TOKEN)) {
    out += esc(code.slice(at, m.index));
    at = m.index + m[0].length;
    const [text, comment, string, number, word] = m;
    let kind = '';
    if (comment) kind = 'c';
    else if (string) kind = 's';
    else if (number) kind = 'n';
    else if (KEYWORDS.has(word)) kind = 'k';
    else if (PRIMITIVES.has(word) || /^[A-Z]/.test(word)) kind = 't';
    else if (previous === 'fn') kind = 'f';
    previous = word ?? '';
    out += kind ? `<span class="tk-${kind}">${esc(text)}</span>` : esc(text);
  }
  return out + esc(code.slice(at));
}

/** A code block with its file name and a copy button. */
export function block(code, lang = '', title = '') {
  const body = lang === 'nexus' ? highlightNexus(code) : esc(code);
  const head = title ? `<figcaption>${esc(title)}</figcaption>` : '';
  return `<figure class="code${lang === 'text' ? ' plain' : ''}">${head}<pre><code>${body}</code></pre></figure>`;
}

/** A program from `examples/`, with the output that `check.mjs` holds it to. */
export function example(root, t, name, { title = `${name}.nx`, output = true } = {}) {
  const file = (ext) => join(root, 'examples', `${name}.${ext}`);
  let html = block(readFileSync(file('nx'), 'utf8').trimEnd(), 'nexus', title);
  if (output && existsSync(file('out'))) {
    html += `<div class="output"><span>${t('Output', 'ผลลัพธ์')}</span><pre>${esc(readFileSync(file('out'), 'utf8').trimEnd())}</pre></div>`;
  }
  if (output && existsSync(file('err'))) {
    html += `<div class="output error"><span>${t('The compiler refuses it', 'compiler ไม่ยอมให้ผ่าน')}</span><pre>${esc(readFileSync(file('err'), 'utf8').trimEnd())}</pre></div>`;
  }
  return html;
}

export const table = (head, rows) =>
  `<div class="table"><table><thead><tr>${head.map((h) => `<th>${h}</th>`).join('')}</tr></thead><tbody>${rows.map((r) => `<tr>${r.map((c) => `<td>${c}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;

export const note = (html) => `<aside class="note">${html}</aside>`;

export const mark = `<svg class="mark" viewBox="8 12 76 70" aria-hidden="true"><path d="M21.68 69.28 L46 25.2 L70.32 69.28" fill="none" stroke="#94a3b8" stroke-width="6.84" stroke-linecap="round" stroke-linejoin="round"/><circle class="mark-ink" cx="21.68" cy="69.28" r="9.88"/><circle cx="46" cy="25.2" r="9.88" fill="#f59e0b"/><circle class="mark-ink" cx="70.32" cy="69.28" r="9.88"/></svg>`;

export const href = (lang, path = '') => (lang === 'th' ? '/th/' : '/') + path;

const NAV = [
  ['why/', 'Why NEXUS', 'ทำไมต้อง NEXUS'],
  ['download/', 'Download', 'ดาวน์โหลด'],
  ['learn/', 'Learn', 'เรียนรู้'],
  ['how-it-works/', 'How it works', 'ระบบทำงานอย่างไร'],
  ['docs/', 'Docs', 'เอกสาร'],
  ['std/', 'Packages', 'แพ็กเกจ'],
  ['benchmarks/', 'Benchmarks', 'ผลวัด'],
];

export function layout({ lang, page, body }) {
  const t = (en, th) => (lang === 'th' ? th : en);
  const other = lang === 'th' ? 'en' : 'th';
  const title = page.title[lang];
  const description = page.description?.[lang] ?? t('NEXUS: memory safety without lifetime annotations and without a garbage collector.', 'NEXUS: ปลอดภัยด้านหน่วยความจำ โดยไม่ต้องเขียน lifetime และไม่ใช้ garbage collector');
  const nav = NAV.map(([path, en, th]) => `<a href="${href(lang, path)}"${page.section === path ? ' aria-current="page"' : ''}>${t(en, th)}</a>`).join('');
  const toc = page.toc && [...body.matchAll(/<h2 id="([^"]+)"[^>]*>(.*?)<\/h2>/g)];
  const side = page.sidebar?.(lang, t) ?? (toc?.length ? `<p>${t('On this page', 'ในหน้านี้')}</p><ul>${toc.map(([, id, text]) => `<li><a href="#${id}">${text.replace(/<a [^>]*>#<\/a>/, '').replace(/<[^>]+>/g, '')}</a></li>`).join('')}</ul>` : '');
  const main = page.wide
    ? `<main id="main">${body}</main>`
    : `<header class="page-head"><div class="wrap">${page.crumbs ? `<nav class="crumbs">${page.crumbs.map(([path, en, th]) => `<a href="${href(lang, path)}">${t(en, th)}</a>`).join('<span>/</span>')}</nav>` : ''}<h1>${page.heading?.[lang] ?? title}</h1>${page.lead ? `<p class="lead">${page.lead[lang]}</p>` : ''}</div></header>
<div class="wrap columns${side ? '' : ' single'}">${side ? `<nav class="side" aria-label="${t('Sections', 'หัวข้อ')}">${side}</nav>` : ''}<main id="main" class="prose">${body}</main></div>`;

  return `<!doctype html>
<html lang="${lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${esc(page.path === '' ? title : `${title} · NEXUS`)}</title>
<meta name="description" content="${esc(description)}">
<link rel="canonical" href="${SITE}${href(lang, page.path)}">
<link rel="alternate" hreflang="en" href="${SITE}${href('en', page.path)}">
<link rel="alternate" hreflang="th" href="${SITE}${href('th', page.path)}">
<link rel="alternate" hreflang="x-default" href="${SITE}${href('en', page.path)}">
<meta property="og:title" content="${esc(title)}">
<meta property="og:description" content="${esc(description)}">
<meta property="og:type" content="website">
<meta property="og:url" content="${SITE}${href(lang, page.path)}">
<meta name="theme-color" content="#0f172a">
<link rel="icon" href="/assets/favicon.svg" type="image/svg+xml">
<link rel="preload" href="/assets/fonts/ibm-plex-sans-thai-${lang === 'th' ? 'thai' : 'latin'}-400-normal.woff2" as="font" type="font/woff2" crossorigin>
<link rel="stylesheet" href="/assets/styles.css">
<script src="/assets/theme.js"></script>
<script src="/assets/app.js" defer></script>
</head>
<body>
<a class="skip" href="#main">${t('Skip to content', 'ข้ามไปยังเนื้อหา')}</a>
<header class="top">
<div class="wrap">
<a class="brand" href="${href(lang)}">${mark}<span>NEXUS</span></a>
<button class="menu" type="button" aria-expanded="false" aria-controls="nav">${t('Menu', 'เมนู')}</button>
<nav id="nav" class="nav">${nav}<a href="${REPO}">GitHub</a></nav>
<div class="tools">
<button class="search-open" type="button" aria-label="${t('Search', 'ค้นหา')}"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M15.5 15.5 21 21" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg><span>${t('Search', 'ค้นหา')}</span><kbd>/</kbd></button>
<a class="lang" href="${href(other, page.path)}" hreflang="${other}" data-lang="${other}" title="${other === 'th' ? 'ภาษาไทย' : 'English'}"><span${lang === 'en' ? ' class="on"' : ''}>EN</span><span${lang === 'th' ? ' class="on"' : ''}>TH</span></a>
<button class="theme" type="button" aria-label="${t('Switch light or dark', 'สลับโหมดสว่างหรือมืด')}"><svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="1.8"/><path d="M12 4a8 8 0 0 1 0 16z" fill="currentColor"/></svg></button>
</div>
</div>
</header>
${main}
<footer class="foot">
<div class="wrap">
<div><a class="brand" href="${href(lang)}">${mark}<span>NEXUS</span></a><p>${t('An experimental programming language and its bootstrap compiler.', 'ภาษาโปรแกรมเชิงทดลอง พร้อม compiler รุ่นตั้งต้น')}</p></div>
<div><h2>${t('Start', 'เริ่มต้น')}</h2><a href="${href(lang, 'download/')}">${t('Download', 'ดาวน์โหลด')}</a><a href="${href(lang, 'install/')}">${t('Install', 'ติดตั้ง')}</a><a href="${href(lang, 'learn/')}">${t('Tour of the language', 'ทัวร์ภาษา')}</a><a href="${href(lang, 'docs/cli/')}">${t('Command reference', 'คำสั่งทั้งหมด')}</a></div>
<div><h2>${t('Reference', 'อ้างอิง')}</h2><a href="${href(lang, 'std/')}">${t('Standard library', 'ไลบรารีมาตรฐาน')}</a><a href="${href(lang, 'packages/')}">${t('Packages', 'แพ็กเกจ')}</a><a href="${href(lang, 'docs/')}">${t('Documents', 'เอกสาร')}</a></div>
<div><h2>${t('Project', 'โครงการ')}</h2><a href="${href(lang, 'status/')}">${t('Status and roadmap', 'สถานะและแผนงาน')}</a><a href="${REPO}">${t('Source on GitHub', 'ซอร์สบน GitHub')}</a><a href="${REPO}/issues">${t('Report a problem', 'แจ้งปัญหา')}</a></div>
</div>
</footer>
<dialog class="search" aria-label="${t('Search', 'ค้นหา')}">
<form method="dialog"><input type="search" placeholder="${t('Search pages and functions, e.g. sha256.sum', 'ค้นหาหน้าและฟังก์ชัน เช่น sha256.sum')}" autocomplete="off" spellcheck="false"><button>${t('Close', 'ปิด')}</button></form>
<ul data-empty="${t('Nothing found', 'ไม่พบ')}"></ul>
</dialog>
</body>
</html>
`;
}
