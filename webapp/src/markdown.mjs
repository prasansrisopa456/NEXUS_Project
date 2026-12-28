// Markdown of the repository (guides, design documents, `nexus doc`) to HTML.
import { Marked } from 'marked';
import { posix } from 'node:path';
import { block, slug, REPO, href } from './ui.mjs';

/**
 * `from` is the file's path in the repository, for resolving relative links.
 * `links` maps a repository path to the site path that shows it.
 * `anchors` maps a `#heading` of the file to a site path.
 * `ids` gives the headings their ids in order, in place of ids made from
 * their words: a Thai page takes those of the English, so that a link to
 * a heading works in both.
 */
export function markdown(text, { lang, from, links, anchors = {}, demote = 0, prefix = '', ids }) {
  let headings = 0;
  const seen = new Map();
  const unique = (id) => {
    const n = seen.get(id) ?? 0;
    seen.set(id, n + 1);
    return n ? `${id}-${n}` : id;
  };
  const rewrite = (url) => {
    if (/^(https?:|mailto:)/.test(url)) return url;
    if (url.startsWith('#')) return anchors[url] !== undefined ? href(lang, anchors[url]) : url;
    const [path, hash] = url.split('#');
    const target = posix.normalize(posix.join(posix.dirname(from), path)).replace(/\/$/, '');
    if (links[target] !== undefined) return href(lang, links[target]) + (hash ? `#${hash}` : '');
    return `${REPO}/blob/master/${target}${hash ? `#${hash}` : ''}`;
  };
  const marked = new Marked({
    gfm: true,
    renderer: {
      code({ text, lang: kind }) {
        return block(text, (kind || 'text').split(' ')[0]);
      },
      heading({ tokens, depth }) {
        const html = this.parser.parseInline(tokens);
        const level = Math.min(6, depth + demote);
        const id = ids?.[headings++] ?? unique(prefix + slug(html.replace(/&[a-z#0-9]+;/g, '')));
        return `<h${level} id="${id}">${html}<a class="anchor" href="#${id}" aria-label="link">#</a></h${level}>\n`;
      },
      link({ href: url, tokens }) {
        return `<a href="${rewrite(url)}">${this.parser.parseInline(tokens)}</a>`;
      },
      table(token) {
        const cell = (c, tag) => `<${tag}${c.align ? ` align="${c.align}"` : ''}>${this.parser.parseInline(c.tokens)}</${tag}>`;
        return `<div class="table"><table><thead><tr>${token.header.map((c) => cell(c, 'th')).join('')}</tr></thead><tbody>${token.rows.map((r) => `<tr>${r.map((c) => cell(c, 'td')).join('')}</tr>`).join('')}</tbody></table></div>`;
      },
    },
  });
  return marked.parse(text);
}
