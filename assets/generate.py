#!/usr/bin/env python3
"""Writes the pictures that README.md shows: the wordmark, the overview,
and the architecture, as SVG files beside this script.

Run `python3 assets/generate.py` after a change. It needs nothing but
Python. The times and the size of an executable in the overview are copied
from README.md by hand, and the numbers of programs are counts of
`tests/run`, `tests/errors`, and `tests/modules`; change them here when
they change there.
"""

from pathlib import Path
from xml.sax.saxutils import escape

HERE = Path(__file__).resolve().parent
SANS = "-apple-system, BlinkMacSystemFont, 'Segoe UI', Helvetica, Arial, sans-serif"
MONO = "ui-monospace, SFMono-Regular, Menlo, Consolas, 'Liberation Mono', monospace"


def text(x, y, content, size, fill, weight=400, anchor="start", family=SANS, spacing=0, opacity=1):
    extra = f' letter-spacing="{spacing}"' if spacing else ""
    extra += f' opacity="{opacity}"' if opacity != 1 else ""
    return (
        f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}" font-weight="{weight}" '
        f'fill="{fill}" text-anchor="{anchor}"{extra}>{escape(content)}</text>'
    )


def rect(x, y, w, h, fill, radius=18, stroke=None, opacity=1):
    extra = f' stroke="{stroke}" stroke-width="1"' if stroke else ""
    extra += f' opacity="{opacity}"' if opacity != 1 else ""
    return f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{radius}" fill="{fill}"{extra}/>'


def svg(width, height, body, label):
    return (
        f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {width} {height}" width="{width}" '
        f'height="{height}" role="img" aria-label="{escape(label)}">\n' + "\n".join(body) + "\n</svg>\n"
    )


def mark(x, y, size, line, node, accent):
    """Three values and the links between them: the mark of the name."""
    s = size
    a, b, c = (x + s * 0.18, y + s * 0.78), (x + s * 0.5, y + s * 0.2), (x + s * 0.82, y + s * 0.78)
    width = s * 0.09
    out = [
        f'<path d="M{a[0]} {a[1]} L{b[0]} {b[1]} L{c[0]} {c[1]}" fill="none" stroke="{line}" '
        f'stroke-width="{width}" stroke-linecap="round" stroke-linejoin="round"/>'
    ]
    for (px, py), fill in ((a, node), (b, accent), (c, node)):
        out.append(f'<circle cx="{px}" cy="{py}" r="{s * 0.13}" fill="{fill}"/>')
    return out


def wordmark(dark):
    ink = "#f1f5f9" if dark else "#0f172a"
    line = "#64748b" if dark else "#94a3b8"
    body = mark(8, 10, 76, line, ink, "#f59e0b")
    body.append(text(100, 74, "NEXUS", 68, ink, 800, spacing=5))
    return svg(356, 96, body, "NEXUS")


def overview():
    bg, tile, edge = "#0b0f1a", "#141a29", "#232b3f"
    white, soft, dim = "#f1f5f9", "#a8b3c7", "#6b7790"
    amber, green, rose, blue = "#f59e0b", "#4ade80", "#fb7185", "#60a5fa"
    body = [
        "<defs>",
        '<linearGradient id="cool" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#38bdf8"/>'
        '<stop offset="1" stop-color="#6366f1"/></linearGradient>',
        '<linearGradient id="warm" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#f43f5e"/>'
        '<stop offset="1" stop-color="#f59e0b"/></linearGradient>',
        '<linearGradient id="blue" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#3b82f6"/>'
        '<stop offset="1" stop-color="#4f46e5"/></linearGradient>',
        '<linearGradient id="rose" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#e11d48"/>'
        '<stop offset="1" stop-color="#be185d"/></linearGradient>',
        "</defs>",
        rect(0, 0, 1200, 632, bg, 28),
    ]

    def card(x, y, w, h, fill=tile):
        body.append(rect(x, y, w, h, fill, 18, None if fill != tile else edge))

    # Left column.
    card(16, 16, 250, 170)
    body.append(text(36, 78, "No lifetimes", 34, amber, 800))
    body.append(text(36, 110, "Borrows are checked without", 15, soft))
    body.append(text(36, 131, "annotations in the source", 15, soft))
    body.append(text(36, 162, "fn name(u: &User) -> &String", 12, dim, family=MONO))

    card(16, 200, 250, 200, "url(#cool)")
    body.append(
        '<path d="M40 232 h34 M46 232 v34 a6 6 0 0 0 6 6 h10 a6 6 0 0 0 6 -6 v-34 M52 224 h10" '
        'fill="none" stroke="#ffffff" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="round"/>'
    )
    body.append('<path d="M34 280 L80 218" stroke="#ffffff" stroke-width="3.5" stroke-linecap="round"/>')
    body.append(text(36, 330, "No garbage", 27, "#ffffff", 800))
    body.append(text(36, 360, "collector", 27, "#ffffff", 800))
    body.append(text(36, 384, "A value is freed where its owner ends", 12.5, "#e0f2fe"))

    card(16, 414, 250, 202)
    body.append(text(36, 458, "Tested by", 15, soft))
    body.append(text(36, 514, "890", 58, white, 800))
    body.append(text(152, 514, "programs", 19, soft, 600))
    body.append(text(36, 548, "266 must run and print the right thing", 12.5, dim))
    body.append(text(36, 568, "553 must be rejected by the compiler", 12.5, dim))
    body.append(text(36, 588, "71 are split into modules", 12.5, dim))

    # Centre column.
    card(280, 16, 560, 330)
    body.extend(mark(458, 38, 46, "#64748b", white, amber))
    body.append(text(516, 78, "NEXUS", 42, white, 800, spacing=3))
    body.append(text(560, 116, "Memory safety without lifetime annotations", 20, white, 600, "middle"))
    body.append(text(560, 142, "and without a garbage collector", 20, white, 600, "middle"))
    body.append(rect(312, 164, 496, 158, "#0b0f1a", 12, edge))
    for index, color in enumerate(("#f87171", "#fbbf24", "#34d399")):
        body.append(f'<circle cx="{332 + index * 16}" cy="182" r="4.5" fill="{color}"/>')
    code = [
        [("fn ", rose), ("greet", blue), ("(name: ", white), ("&String", amber), (") -> ", white), ("String", amber), (" {", white)],
        [("    let mut ", rose), ("out = ", white), ("string_from", blue), ("(", white), ('"Hello, "', green), (")", white)],
        [("    string_append", blue), ("(", white), ("&mut", rose), (" out, ", white), ("&", rose), ("name)", white)],
        [("    out", white), ("        // moved to the caller", dim)],
        [("}", white)],
    ]
    for row, parts in enumerate(code):
        spans = "".join(f'<tspan fill="{color}">{escape(part)}</tspan>' for part, color in parts)
        body.append(
            f'<text x="332" y="{214 + row * 22}" font-family="{MONO}" font-size="14" xml:space="preserve">{spans}</text>'
        )

    card(280, 360, 560, 110)
    body.append(text(300, 388, "Time against Rust", 14, white, 600))
    body.append(text(820, 388, "lower is better  ·  Apple M4 Max", 12, dim, anchor="end"))
    ratios = [("hashmap", 0.75), ("alloc", 0.89), ("graph", 0.89), ("sort", 1.08), ("parse", 1.28), ("churn", 1.31)]
    for index, (name, ratio) in enumerate(ratios):
        x = 300 + index * 88
        body.append(text(x, 424, f"{ratio:.2f}x", 20, green if ratio < 1 else amber, 800))
        body.append(rect(x, 434, 72, 6, "#232b3f", 3))
        body.append(rect(x, 434, round(72 * ratio / 1.4), 6, green if ratio < 1 else amber, 3))
        body.append(f'<rect x="{x + round(72 / 1.4)}" y="431" width="1.5" height="12" fill="{soft}"/>')
        body.append(text(x, 458, name, 12.5, soft, family=MONO))

    card(280, 484, 273, 132)
    body.append(text(300, 528, "Checked handles", 25, green, 800))
    body.append(text(300, 556, "Arena<T> owns, Handle<T> names.", 13.5, soft))
    body.append(text(300, 576, "A handle of a value that is gone", 13.5, soft))
    body.append(text(300, 596, "stops the program.", 13.5, soft))

    card(567, 484, 273, 132, "url(#warm)")
    body.append(text(587, 532, "Experimental", 27, "#ffffff", 800))
    body.append(text(587, 562, "A design proposal and a", 14, "#fff1f2"))
    body.append(text(587, 582, "bootstrap compiler, past v0.3", 14, "#fff1f2"))

    # Right column.
    card(854, 16, 330, 170)
    body.append(rect(874, 40, 138, 70, "url(#blue)", 10))
    body.append(text(943, 72, "macOS", 18, "#ffffff", 800, "middle"))
    body.append(text(943, 94, "Apple Silicon", 12.5, "#dbeafe", anchor="middle"))
    body.append(rect(1026, 40, 138, 70, "url(#rose)", 10))
    body.append(text(1095, 72, "Linux", 18, "#ffffff", 800, "middle"))
    body.append(text(1095, 94, "x86-64", 12.5, "#ffe4e6", anchor="middle"))
    body.append(text(1019, 142, "Built and tested on both", 14, soft, anchor="middle"))
    body.append(text(1019, 164, "native code through LLVM IR and clang", 12, dim, anchor="middle"))

    card(854, 200, 330, 416)
    body.append(text(876, 242, "In the compiler", 22, white, 800))
    body.append(text(876, 266, "today", 22, white, 800))
    rows = [
        ("Ownership", "moves, borrows"),
        ("Generics", "functions, types"),
        ("Traits", "static dispatch"),
        ("Errors", "Option, Result, ?"),
        ("Regions", "Arena, Handle"),
        ("Sharing", "Shared<T>"),
        ("Modules", "import, pub"),
        ("C FFI", "checked with headers"),
        ("Functions", "values, with state"),
        ("Executable", "55 to 75 KB"),
    ]
    for index, (key, value) in enumerate(rows):
        y = 306 + index * 31
        body.append(text(876, y, key, 13.5, dim))
        body.append(text(1162, y, value, 13.5, white, 600, "end"))
        if index:
            body.append(f'<rect x="876" y="{y - 20}" width="286" height="1" fill="{edge}"/>')
    return svg(1200, 632, body, "NEXUS at a glance: no lifetime annotations, no garbage collector, checked handles")


def architecture(dark):
    page = "#0d1117" if dark else "#ffffff"
    edge = "#30363d" if dark else "#e2e5ea"
    ink = "#f1f5f9" if dark else "#0f172a"
    soft = "#9aa4b5" if dark else "#5b6573"
    tile = "#161b22" if dark else "#ffffff"
    arrow = "#8b949e" if dark else "#6b7280"
    body = [rect(1, 1, 818, 838, page, 22, edge)]
    body.append(text(410, 46, "NEXUS Architecture", 19, ink, 700, "middle"))

    def layer(x, y, w, title, sub, fill, tag):
        body.append(rect(x, y, w, 70, fill, 10))
        body.append(text(x + w / 2, y + 31, title, 16.5, "#ffffff", 700, "middle"))
        body.append(text(x + w / 2, y + 53, sub, 13.5, "#e2e8f0", anchor="middle"))
        width = 14 + len(tag) * 6.4
        body.append(rect(x + w - width - 10, y + 10, width, 20, "#ffffff", 10, opacity=0.16))
        body.append(text(x + w - 10 - width / 2, y + 24, tag, 11, "#ffffff", 600, "middle"))

    def down(y):
        body.append(
            f'<path d="M410 {y} v16 M404 {y + 11} l6 6 l6 -6" fill="none" stroke="{arrow}" '
            f'stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>'
        )

    layer(32, 66, 756, "NEXUS Language", "Syntax · Types · Modules · Traits", "#22335c", "built")
    down(144)
    layer(32, 170, 756, "Semantic Checks", "Names · Types · Traits · Generics", "#31506e", "built")
    down(248)
    layer(32, 274, 756, "NEXUS IR", "Typed IR · Ownership and borrows · Verifier · Where values are freed", "#3b6658", "built")
    down(352)
    layer(32, 378, 372, "LLVM Backend", "LLVM IR · clang · arm64 · x86-64", "#40437a", "built")
    layer(416, 378, 372, "Direct Backend", "Machine code without LLVM", "#40437a", "later option")
    down(456)
    layer(32, 482, 756, "NEXUS Runtime", "Memory · Arenas · Strings · Threads and I/O in std · Scheduler proposed", "#523d60", "built in part")

    body.append(f'<rect x="32" y="574" width="756" height="1" fill="{edge}"/>')
    body.append(text(410, 606, "Directions", 16.5, ink, 700, "middle"))
    icons = {
        "chip": "M-7 -7 h14 v14 h-14 z M-3 -3 h6 v6 h-6 z M-4 -7 v-4 M4 -7 v-4 M-4 7 v4 M4 7 v4 M-7 -4 h-4 M-7 4 h-4 M7 -4 h4 M7 4 h4",
        "server": "M-10 -9 h20 v7 h-20 z M-10 2 h20 v7 h-20 z M-6 -5.5 h2 M-6 5.5 h2",
        "nodes": "M-8 6 L0 -7 L8 6 M-8 6 h16 M-8 6 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0 M0 -7 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0 M8 6 m-2.5 0 a2.5 2.5 0 1 0 5 0 a2.5 2.5 0 1 0 -5 0",
        "pad": "M-11 -6 h22 a3 3 0 0 1 3 3 v6 a3 3 0 0 1 -3 3 h-22 a3 3 0 0 1 -3 -3 v-6 a3 3 0 0 1 3 -3 z M-8 0 h6 M-5 -3 v6 M6 -1 h.1 M9 2 h.1",
        "net": "M0 -9 v6 M-9 8 L0 -3 L9 8 M-11 8 h4 M7 8 h4 M-2 -11 h4",
    }
    tiles = [
        (32, 624, 372, "chip", "Systems Programming", "1.0 scope"),
        (416, 624, 372, "server", "Backend Services", "1.0 scope"),
        (32, 698, 372, "nodes", "AI Infrastructure", "long term"),
        (416, 698, 372, "pad", "Game Runtime", "after 1.0"),
        (32, 772, 756, "net", "Distributed Systems", "after 1.0"),
    ]
    for x, y, w, icon, title, when in tiles:
        body.append(rect(x, y, w, 62, tile, 10, edge))
        body.append(
            f'<path transform="translate({x + 34} {y + 31})" d="{icons[icon]}" fill="none" stroke="{ink}" '
            f'stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>'
        )
        body.append(text(x + 62, y + 36, title, 15.5, ink, 700))
        body.append(text(x + w - 18, y + 36, when, 12.5, soft, anchor="end"))
    return svg(820, 840, body, "NEXUS architecture: language, semantic checks, IR, backends, runtime, and directions")


def main():
    files = {
        "nexus-wordmark-light.svg": wordmark(False),
        "nexus-wordmark-dark.svg": wordmark(True),
        "nexus-overview.svg": overview(),
        "nexus-architecture-light.svg": architecture(False),
        "nexus-architecture-dark.svg": architecture(True),
    }
    for name, content in files.items():
        (HERE / name).write_text(content, encoding="utf-8")
        print("wrote", name)


if __name__ == "__main__":
    main()
