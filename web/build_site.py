#!/usr/bin/env python3
"""Render the repository's language specification into the static Honk website.

Run from any directory: python3 web/build_site.py
The renderer requires markdown-it-py; the server has no Python dependency.
"""
from html import escape
from pathlib import Path
import re
from urllib.parse import unquote
from markdown_it import MarkdownIt
from build_intro import build as build_intro, development_notice

ROOT = Path(__file__).resolve().parents[1]
DESIGN = ROOT / 'docs/design'
SITE = ROOT / 'web/site'


def anchor(path):
    return 'spec-' + path.relative_to(DESIGN).as_posix().removesuffix('.md').replace('/', '-')


def slug(text):
    return re.sub(r'[^\w\s-]', '', text.lower()).replace(' ', '-')


def main():
    md = MarkdownIt('commonmark', {'html': False}).enable('table')
    files = sorted(DESIGN.rglob('*.md'))
    chunks = []
    contents = []
    known = set(files)
    for path in files:
        if path.name == 'README.md':
            continue
        tokens = md.parse(path.read_text())
        title = next((t.content for t in tokens if t.type == 'inline'), path.stem)
        contents.append(f'<li><a href="#{escape(anchor(path))}">{escape(title)}</a></li>')
        used = set()
        for i, token in enumerate(tokens):
            if token.type == 'heading_open' and i + 1 < len(tokens):
                target = slug(tokens[i + 1].content)
                unique = target
                n = 1
                while unique in used:
                    unique = f'{target}-{n}'
                    n += 1
                used.add(unique)
                token.attrSet('id', anchor(path) + '-' + unique)
                # A single page has one top-level heading.
                level = min(6, int(token.tag[1:]) + 1)
                token.tag = f'h{level}'
                tokens[i + 2].tag = f'h{level}'
            if token.children:
                link_stack = []
                for child in token.children:
                    if child.type == 'link_close':
                        if link_stack.pop():
                            child.type = 'html_inline'
                            child.content = '</span>'
                        continue
                    if child.type != 'link_open':
                        continue
                    link_stack.append(False)
                    href = child.attrGet('href') or ''
                    if '://' in href or href.startswith('mailto:'):
                        continue
                    name, sep, fragment = href.partition('#')
                    dest = (path.parent / unquote(name)).resolve() if name else path
                    if dest in known and dest.name != 'README.md':
                        child.attrSet('href', '#' + anchor(dest) + ('-' + unquote(fragment) if sep else ''))
                    elif dest in known:
                        child.attrSet('href', '#contents')
                    else:
                        # Preserve source references visibly without inventing public routes.
                        link_stack[-1] = True
                        child.type = 'html_inline'
                        child.content = '<span class="source-reference" title="' + escape('Repository reference: ' + href, quote=True) + '">'
        chunks.append(f'<section class="spec-section" id="{escape(anchor(path))}">' + md.renderer.render(tokens, md.options, {}) + '</section>')
    page = '''<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><title>Honk language specification</title><link rel="icon" href="/favicon.ico" sizes="16x16 32x32 48x48 64x64"><link rel="stylesheet" href="/style.css"></head><body class="spec"><a class="skip" href="#main">Skip to content</a><header><a class="wordmark" href="/">honk.</a><nav><a href="/tour">Tour</a><a href="#contents">Contents</a><a href="/status">Status</a></nav></header><main id="main"><h1>Language specification</h1><p>The repository's current design documents. Compiler support is evolving.</p><details id="contents" open><summary>Contents</summary><ul>'''
    page = page.replace('<h1>Language specification</h1>', '<h1>Language specification</h1>' + development_notice())
    rendered = ''.join(chunks)
    ids = set(re.findall(r'id="([^"]+)"', rendered))
    def local_link(match):
        fragment = match.group(1)
        if fragment in ids or fragment == 'contents':
            return match.group(0)
        parents = [anchor(p) for p in files if fragment.startswith(anchor(p) + '-')]
        return 'href="#' + (max(parents, key=len) if parents else 'contents') + '"'
    rendered = re.sub(r'href="#([^"]+)"', local_link, rendered)
    page += ''.join(contents) + '</ul></details>' + rendered
    page += '</main><footer><a href="/">Honk home</a><a href="/license">License</a></footer></body></html>'
    (SITE / 'spec.html').write_text(page)
    print(f'Rendered {len(chunks)} specification documents ({len(page.encode())} bytes)')
    build_intro()


if __name__ == '__main__':
    main()
