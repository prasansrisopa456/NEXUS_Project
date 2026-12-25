"""Regenerates the NEXUS diagrams as PNG and SVG. Requires matplotlib.

Usage: python3 diagrams/generate.py
"""
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
import matplotlib.pyplot as plt
from matplotlib.patches import FancyBboxPatch

OUT = Path(__file__).resolve().parent
EDGE = "#34495e"
ARROW = "#566573"
BLUE, PURPLE, GREEN = "#d6eaf8", "#e8daef", "#d5f5e3"
ORANGE, YELLOW, RED = "#fdebd0", "#f9e79f", "#fadbd8"


def canvas(width, height):
    fig, ax = plt.subplots(figsize=(width / 10, height / 10))
    ax.set_xlim(0, width)
    ax.set_ylim(0, height)
    ax.axis("off")
    fig.subplots_adjust(left=0, right=1, top=1, bottom=0)
    return fig, ax


def box(ax, x, y, w, h, title, sub, color):
    ax.add_patch(FancyBboxPatch(
        (x, y), w, h, boxstyle="round,pad=0,rounding_size=1.3",
        facecolor=color, edgecolor=EDGE, linewidth=1.4))
    ax.text(x + w / 2, y + h * 0.62, title, ha="center", va="center",
            fontsize=12, fontweight="bold")
    ax.text(x + w / 2, y + h * 0.30, sub, ha="center", va="center", fontsize=9)


def arrow(ax, start, end):
    ax.annotate("", xy=end, xytext=start,
                arrowprops=dict(arrowstyle="-|>", color=ARROW, lw=1.3,
                                mutation_scale=16))


def save(fig, name):
    for ext in ("png", "svg"):
        fig.savefig(OUT / f"{name}.{ext}", dpi=200)
    plt.close(fig)


def layered(name, top, trio, bottom, footnote):
    """Three stacked boxes, a row of three, then two stacked boxes."""
    fig, ax = canvas(116, 72)
    cx, w, h = 58, 53, 8.6
    ys = [60.5, 50, 39.5]
    for (title, sub, color), y in zip(top, ys):
        box(ax, cx - w / 2, y, w, h, title, sub, color)
    arrow(ax, (cx, ys[0]), (cx, ys[1] + h))
    arrow(ax, (cx, ys[1]), (cx, ys[2] + h))

    ty, th, tw = 26.5, 10, 35.5
    centers = [20, 58, 96]
    for (title, sub, color), c in zip(trio, centers):
        box(ax, c - tw / 2, ty, tw, th, title, sub, color)
    arrow(ax, (cx - 15, ys[2]), (centers[0], ty + th))
    arrow(ax, (cx, ys[2]), (cx, ty + th))
    arrow(ax, (cx + 15, ys[2]), (centers[2], ty + th))

    bys = [14.5, 3.5]
    for (title, sub, color), y in zip(bottom, bys):
        box(ax, cx - w / 2, y, w, h, title, sub, color)
    arrow(ax, (centers[0], ty), (cx - 15, bys[0] + h))
    arrow(ax, (cx, ty), (cx, bys[0] + h))
    arrow(ax, (centers[2], ty), (cx + 15, bys[0] + h))
    arrow(ax, (cx, bys[0]), (cx, bys[1] + h))

    ax.text(114, 1.2, footnote, ha="right", va="bottom", fontsize=7.5,
            color="#555555")
    save(fig, name)


def compiler():
    layered(
        "nexus-compiler-architecture",
        top=[
            ("NEXUS SOURCE", "Modules • Types • Ownership • Tasks", BLUE),
            ("FRONTEND", "Lexer • Parser • AST • Name and type checking", PURPLE),
            ("NEXUS CORE IR", "Typed operations • Ownership transfers • Verifier", GREEN),
        ],
        trio=[
            ("MEMORY ANALYSIS", "Ownership • Second-class borrows • Regions", ORANGE),
            ("OPTIMIZER", "LLVM passes first • NEXUS passes later", YELLOW),
            ("CONCURRENCY LOWERING", "Tasks • Actors • Async I/O (after v0.3)", RED),
        ],
        bottom=[
            ("BACKEND", "LLVM • Native targets • Debug info", BLUE),
            ("NEXUS RUNTIME + EXECUTABLE", "Minimal • Concurrent • Full modes", GREEN),
        ],
        footnote="Proposed pipeline. Memory analysis runs on the typed IR.",
    )


def game_runtime():
    layered(
        "nexus-game-runtime-architecture",
        top=[
            ("NEXUS LANGUAGE CORE", "Types • Safety • Compiler • FFI", BLUE),
            ("GAME RUNTIME (library modules)", "Lifecycle • Frame clock • Job system • ECS", GREEN),
            ("FRAME", "Fixed-step update • Interpolated render", PURPLE),
        ],
        trio=[
            ("SIMULATION", "Physics • Animation • AI • Gameplay", ORANGE),
            ("PRESENTATION", "Render graph • Materials • UI • Audio", YELLOW),
            ("SERVICES", "Input • Assets • Networking • Save data", RED),
        ],
        bottom=[
            ("PLATFORM ABSTRACTION", "Window • Files • Threads • GPU surfaces", PURPLE),
            ("TARGET PLATFORMS", "Windows • Linux • macOS first • Mobile and Web later", BLUE),
        ],
        footnote="Post-1.0 direction. Adds no language syntax.",
    )


def roadmap():
    fig, ax = canvas(116, 46)
    ax.text(58, 42.5, "NEXUS staged engineering roadmap (sequence, not a fixed schedule)",
            ha="center", va="center", fontsize=13, fontweight="bold")
    phases = [
        "Research &\nSpecification", "Frontend &\nType Checker",
        "Custom IR &\nNative Compiler", "Safe Memory\nSubset",
        "Runtime &\nConcurrency", "Standard Library\n& Toolchain",
        "Server\nProfile", "Hardening\n& 1.0",
    ]
    size, y = 5.6, 26
    xs = [8 + i * 14.3 for i in range(len(phases))]
    for i, (x, label) in enumerate(zip(xs, phases)):
        ax.add_patch(FancyBboxPatch(
            (x - size / 2, y), size, size, boxstyle="square,pad=0",
            facecolor=BLUE, edgecolor=EDGE, linewidth=1.3))
        ax.text(x, y + size / 2, f"P{i}", ha="center", va="center",
                fontsize=11, fontweight="bold")
        ax.text(x, y - 3.2, label, ha="center", va="top", fontsize=8.5)
        if i:
            arrow(ax, (xs[i - 1] + size / 2 + 1, y + size / 2),
                  (x - size / 2 - 1, y + size / 2))

    # v0.1-v0.3 bracket over P0-P3
    left, right, by = xs[0] - 4, xs[3] + 4, y + size + 3
    ax.plot([left, left, right, right], [by - 1.2, by, by, by - 1.2],
            color=EDGE, lw=1.2)
    ax.text((left + right) / 2, by + 1.6, "v0.1 – v0.3 milestones: test the thesis",
            ha="center", va="center", fontsize=9)

    # go / no-go gate between P3 and P4
    gate = (xs[3] + xs[4]) / 2
    ax.plot([gate, gate], [y - 8.5, y + size + 1.5], color="#b03a2e", lw=1.4,
            linestyle="--")
    ax.text(gate, y - 9.3, "go / no-go", ha="center", va="top", fontsize=8,
            color="#b03a2e", fontweight="bold")

    # post-1.0 box
    pw, ph = 62, 5.4
    px, py = xs[7] + size / 2 - pw, 4.5
    ax.add_patch(FancyBboxPatch(
        (px, py), pw, ph, boxstyle="round,pad=0,rounding_size=1.0",
        facecolor="#f4f6f7", edgecolor=EDGE, linewidth=1.1, linestyle="--"))
    ax.text(px + pw / 2, py + ph / 2,
            "Post-1.0, not scheduled:  GPU & SIMD  •  Game runtime  •  Distributed  •  Embedded",
            ha="center", va="center", fontsize=8.5)
    save(fig, "nexus-development-roadmap")


if __name__ == "__main__":
    compiler()
    game_runtime()
    roadmap()
    print("wrote diagrams to", OUT)
