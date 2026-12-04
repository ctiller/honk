"""Render the introductory pages with excerpts from the running server's source."""
from html import escape
from pathlib import Path
import re
from textwrap import dedent

ROOT = Path(__file__).resolve().parents[1]
SITE = ROOT / 'web/site'


def excerpt(path, start, end=None):
    source = (ROOT / path).read_text()
    a = source.index(start)
    b = source.index(end, a) if end else len(source)
    return dedent(source[a:b]).strip()


def development_notice():
    return (ROOT / 'web/pages/disclaimer.html').read_text().strip()


def build():
    demand = excerpt('web/server/http_demand.honk', 'proof request_roundtrip_holds')
    snippets = {
        'request_demand': demand,
        'homepage_demand': demand.replace('(route: i64, head: bool)', '(\n    route: i64, head: bool)'),
        'request_predicate': excerpt('web/server/http_roundtrip.honk', 'pub fn request_roundtrip(', '\nproof '),
        'request_evidence': excerpt('web/server/http_roundtrip.honk', 'proof request_roundtrip_holds'),
        'writer_signature': excerpt('stdlib/net.honk', 'pub fn write_all(', ' {\n'),
        'tls_effects': excerpt('web/tls/roundtrip.honk', '    with wire_model::Stream(wire)', '\n} by'),
    }
    for name in ['index', 'tour', 'status']:
        template = (ROOT / 'web/pages' / (name + '.html')).read_text()
        def substitute(match):
            if match.group(1) == "development_notice":
                return development_notice()
            return escape(snippets[match.group(1)])
        page = re.sub(r'\{\{(\w+)\}\}', substitute, template)
        (SITE / (name + '.html')).write_text(page)
    print('Rendered homepage, language tour and status with source excerpts')


if __name__ == '__main__':
    build()
