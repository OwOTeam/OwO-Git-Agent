#!/usr/bin/env python3
"""检查样式是否守住设计语言：变量、对比度（太浅和太重都算）、实底颜色、玻璃、深色、滚动条、动效。只读，不改文件。

用法：
    python3 check_ui.py <样式文件或目录>... [--map 对应表.json] [--glass-ok 选择器]... [--solid-ok 选择器]...

变量名和本 skill 不同的项目，用 --map 说明对应关系，例如 {"ink": "text-primary", "bg": "surface"}。
没有对应的角色会列为“没有检查”，不算通过。有问题时退出码为 1，用法错误为 2。
"""
from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

AREAS = ["bg", "group", "card", "fill", "field"]
READ, QUIET, COLOR, SHAPE = 7.0, 5.5, 4.5, 3.0
SOFT = ["act-soft", "alarm-soft", "danger-soft", "src-soft", "calc-soft", "inf-soft"]
# (前景, 背景, 最低对比度)
PAIRS = (
    [("ink", b, READ) for b in [*AREAS, *SOFT]]
    + [("muted", b, QUIET) for b in ("bg", "group", "card", "field")]
    + [("muted", b, COLOR) for b in ("fill", *SOFT)]
    + [("ink", "knob", COLOR)]
    + [(k + "-ink", b, COLOR) for k in ("alarm", "danger") for b in (k + "-soft", "bg", "card", "fill")]
    + [(k, k + "-soft", COLOR) for k in ("src", "calc", "inf")]
    + [("act-ink", b, COLOR) for b in [*AREAS, "act-soft"]]
    + [("on-act", "act", COLOR), ("on-act", "act-hover", COLOR), ("on-alarm", "alarm", COLOR), ("on-danger", "danger", COLOR)]
    + [(a, b, SHAPE) for a in ("strong", "alarm", "danger", "focus", "good", "caution") for b in ("bg", "group", "card", "field")]
    + [("done", "card", SHAPE), ("doing", "card", SHAPE)]
)
SPACE_OK = {0, 1, 2, 3, 4, 8, 12, 16, 20, 24, 32, 40, 44, 48, 80, 96}
GLASS_OK = {".glass::before", ":is(.left,.right)::before", ":is(.dock,.foot)::before", ".menu", ".pop[popover]", ".dialog", ".toast"}
# 可以用彩色实底的地方：主按钮、正在看的一处、角标和小圆点、开关和进度条、图表。其他地方用浅底或中性色
SOLID_OK = re.compile(r"primary|send|skip|badge|\.no\b|\.cell|\.dot|\.cite\[aria-current\]|thumb|progress|type=checkbox|type=radio|\.switch|\.has-dot|\.time>|\.share>|\.lane-s|\.key\.|\.chart")
# 用不到时可以整组删掉的角色：AI 来源、图表状态、出错和删除、焦点、分段。整组都没有时不提示
OPTIONAL = ({"src", "src-soft", "calc", "calc-soft", "inf", "inf-soft"}, {"done", "doing"}, {"danger", "on-danger", "danger-soft", "danger-ink"}, {"focus"}, {"knob"})
# 浅底最多带多少颜色（OKLCH 彩度）。超过后一块块色斑会抢走注意力
TINT_MORE = {"inf-soft": 0.012}  # 浅黄在很亮的时候要多一点彩度才看得出，观感并不更鲜艳
TINT = {"浅色": 0.022, "深色": 0.055, "深色浮层": 0.07}
STRONG = "（提高对比度）"
DARK = re.compile(r"""\[data-theme=["']?dark["']?\]|(?<![\w-])\.dark(?![\w-])""")


def parse(css: str) -> list[tuple[str, str, dict[str, str]]]:
    """拆成 (外层 @ 规则, 选择器, 声明)。"""
    css = re.sub(r"/\*.*?\*/", "", css, flags=re.S)
    out: list[tuple[str, str, dict[str, str]]] = []
    stack: list[str] = []
    buf = ""
    for ch in css:
        if ch == "{":
            stack.append(" ".join(buf.split(";")[-1].split()))
            buf = ""
        elif ch == "}":
            decls = dict(
                (k.strip(), v.strip()) for k, _, v in (d.partition(":") for d in split(buf, ";")) if v.strip() and re.match(r"^[\w-]+$", k.strip())
            )
            sel = stack.pop() if stack else ""
            if decls and not sel.startswith("@") or decls and sel.startswith(("@property", "@font-face")):
                out.append((" ".join(s for s in stack if s.startswith("@")), sel, decls))
            buf = ""
        else:
            buf += ch
    return out


def split(text: str, sep: str) -> list[str]:
    """按分隔符拆开，忽略括号里的。"""
    parts, depth, cur = [], 0, ""
    for ch in text:
        depth += (ch == "(") - (ch == ")")
        if ch == sep and depth == 0:
            parts.append(cur)
            cur = ""
        else:
            cur += ch
    return [*parts, cur]


Color = tuple[float, float, float, float]


def color(value: str | None, table: dict[str, str], depth: int = 0) -> Color | None:
    """十六进制、rgb() 和引用其他变量的写法；其他写法返回 None。"""
    if not value or depth > 8:
        return None
    v = value.strip()
    m = re.fullmatch(r"var\(--([\w-]+)(?:,(.+))?\)", v)
    if m:
        return color(table.get(m[1], m[2]), table, depth + 1)
    if v in ("white", "black"):
        v = "#fff" if v == "white" else "#000"
    m = re.fullmatch(r"#([0-9a-fA-F]{3,8})", v)
    if m:
        h = m[1]
        if len(h) in (3, 4):
            h = "".join(c * 2 for c in h)
        if len(h) not in (6, 8):
            return None
        r, g, b = (int(h[i : i + 2], 16) for i in (0, 2, 4))
        return r, g, b, int(h[6:8], 16) / 255 if len(h) == 8 else 1.0
    m = re.fullmatch(r"rgba?\(\s*([\d.]+)[\s,]+([\d.]+)[\s,]+([\d.]+)\s*(?:[/,]\s*([\d.]+)(%?)\s*)?\)", v)
    if m:
        a = float(m[4]) / (100 if m[5] else 1) if m[4] else 1.0
        return float(m[1]), float(m[2]), float(m[3]), a
    return None


def over(top: Color, base: Color) -> Color:
    a = top[3]
    return (*(top[i] * a + base[i] * (1 - a) for i in range(3)), 1.0)  # type: ignore[return-value]


def lum(c: Color) -> float:
    r, g, b = ((x / 255 / 12.92) if x / 255 <= 0.04045 else ((x / 255 + 0.055) / 1.055) ** 2.4 for x in c[:3])
    return 0.2126 * r + 0.7152 * g + 0.0722 * b


def ratio(a: Color, b: Color) -> float:
    hi, lo = sorted((lum(a), lum(b)), reverse=True)
    return (hi + 0.05) / (lo + 0.05)


def chroma(c: Color) -> float:
    """OKLCH 的彩度：0 是灰，越大越鲜艳。"""
    r, g, b = ((x / 255 / 12.92) if x / 255 <= 0.04045 else ((x / 255 + 0.055) / 1.055) ** 2.4 for x in c[:3])
    l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
    m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
    s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
    x, y = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s, 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s
    return (x * x + y * y) ** 0.5


def themes(rules: list[tuple[str, str, dict[str, str]]]) -> dict[str, dict[str, str]]:
    """浅色、深色和深色浮层三套变量；写了 prefers-contrast: more 的，再加三套高对比度的。"""
    base = layers([r for r in rules if "prefers-contrast" not in r[0]])
    more = layers([r for r in rules if re.search(r"prefers-contrast:\s*more", r[0])])
    if any(more):
        return {**merge(base), **{k + STRONG: v for k, v in merge(tuple({**a, **b} for a, b in zip(base, more))).items()}}
    return merge(base)


def layers(rules: list[tuple[str, str, dict[str, str]]]) -> tuple[dict[str, str], ...]:
    light: dict[str, str] = {}
    dark: dict[str, str] = {}
    raised: dict[str, str] = {}
    for at, sel, decls in rules:
        found = {k[2:]: v for k, v in decls.items() if k.startswith("--")}
        if not found or "print" in at or "pointer" in at or "forced-colors" in at or "data-glass" in sel:
            continue
        for one in split(sel, ","):
            one = one.strip()
            base = re.sub(r"^(:root|html|body)?", "", DARK.sub("", one)).strip()
            is_dark = (bool(DARK.search(one)) and ":not(" not in one) or "prefers-color-scheme: dark" in at or "prefers-color-scheme:dark" in at
            if one in (":root", "html") and not is_dark:
                light.update(found)
            elif is_dark and base in ("", ":not([data-theme=light])"):
                dark.update(found)
            elif is_dark and base.startswith(".raised"):
                raised.update(found)
    return light, dark, raised


def merge(sets: tuple[dict[str, str], ...]) -> dict[str, dict[str, str]]:
    light, dark, raised = sets
    out = {"浅色": light}
    if dark:
        out["深色"] = {**light, **dark}
    if raised:
        top = {**light, **dark}
        solid = top.get("solid-thick")
        out["深色浮层"] = {**top, **({"bg": solid, "group": solid} if solid else {}), **raised}
    return out


class Report:
    def __init__(self) -> None:
        self.bad: list[str] = []
        self.skipped: list[str] = []
        self.done = 0

    def check(self, ok: bool, text: str) -> None:
        self.done += 1
        if not ok and text not in self.bad:
            self.bad.append(text)


def check_contrast(sets: dict[str, dict[str, str]], name: dict[str, str], rep: Report) -> None:
    def get(t: dict[str, str], role: str) -> Color | None:
        return color(t.get(name.get(role, role)), t)

    for title, t in sets.items():
        absent = {r for a, b, _ in PAIRS for r in (a, b) if get(t, r) is None}
        missing = sorted(absent - {r for group in OPTIONAL if not any(name.get(r, r) in t for r in group) for r in group})
        if missing:
            rep.skipped.append(f"{title}：这些角色没有找到能计算的颜色：{'、'.join(missing)}")
        strong = title.endswith(STRONG)
        for a, b, low in PAIRS:
            low = READ if strong and a == "muted" and low == QUIET else low
            fg, bg = get(t, a), get(t, b)
            if fg and bg:
                v = ratio(over(fg, bg), bg)
                rep.check(v >= low, f"{title}：{a} 在 {b} 上的对比度 {v:.2f}，要求 {low:g}")
        done, doing = get(t, "done"), get(t, "doing")
        if done and doing:
            rep.check(ratio(done, doing) >= 2.5, f"{title}：done 和 doing 相邻时分不清，明暗差 {ratio(done, doing):.2f}，要求 2.5")
        ink, muted, bg = get(t, "ink"), get(t, "muted"), get(t, "bg")
        if ink and muted and bg and not strong:
            gap = ratio(ink, bg) / ratio(muted, bg)
            rep.check(gap >= 1.6, f"{title}：次要文字和正文几乎一样重，分不出主次，相差 {gap:.2f} 倍，要求 1.6")
        for k in SOFT if not strong else ():
            c = get(t, k)
            if c:
                most = TINT[title] + TINT_MORE.get(k, 0)
                rep.check(chroma(c) <= most, f"{title}：{k} 太鲜艳，彩度 {chroma(c):.3f}，最多 {most:g}")
        if not title.startswith("浅色"):
            for k in ("bg", "group", "field", "fill"):
                c = get(t, k)
                if c:
                    rep.check(lum(c) > 0.008, f"{title}：{k} 接近纯黑，改为带一点蓝的深灰")
        check_glass(title, t, get, rep)
    if not any(s.endswith(STRONG) for s in sets):
        rep.skipped.append("没有 prefers-contrast: more 的变量，系统里打开“提高对比度”时界面不会变化")
    if "深色" not in sets:
        rep.check(False, "没有深色主题：需要 :root[data-theme=dark] 或 prefers-color-scheme: dark")


def selectors(sel: str) -> list[str]:
    """按最外层的逗号拆开。:is(…) 里的逗号不算。"""
    return re.findall(r"(?:[^,(]|\([^)]*\))+", sel)


def check_glass(title: str, t: dict[str, str], get, rep: Report) -> None:
    """玻璃和透光区域：背后可能是任何颜色，按最不利的几种计算。"""
    glow = [c for c in (color(x, t) for x in re.findall(r"#[0-9a-fA-F]{3,8}", t.get("ambient", ""))) if c]
    ink, muted, bg = get(t, "ink"), get(t, "muted"), get(t, "bg")
    if not (ink and muted and bg):
        return
    m = re.search(r"brightness\(([\d.]+)\)", t.get("glass-fx", ""))
    dim = float(m[1]) if m else 1.0
    # 模糊后最多约三成是字，不会出现整块的正文色
    behind = [c for c in (get(t, k) for k in ("act", "alarm", "bg", "group", "done")) if c] + [over((*ink[:3], 0.3), bg)] + glow
    for role, text, low in (("glass", ink, READ), ("glass", muted, COLOR), ("glass-thick", ink, READ), ("glass-thick", muted, COLOR)):
        g = get(t, role)
        if g:
            worst = min(ratio(text, over(g, (b[0] * dim, b[1] * dim, b[2] * dim, 1.0))) for b in behind)
            rep.check(worst >= low, f"{title}：{role} 背后颜色最不利时，{'正文' if text is ink else '次要文字'}对比度 {worst:.2f}，要求 {low:g}")
    m = re.fullmatch(r"([\d.]+)%", t.get("sheer", ""))
    if m and glow:
        for area in ("bg", "group"):
            c = get(t, area)
            if c:
                worst = min(ratio(muted, over((*c[:3], float(m[1]) / 100), g)) for g in glow)
                rep.check(worst >= COLOR, f"{title}：{area} 透出环境光后，次要文字对比度 {worst:.2f}，要求 {COLOR:g}")


def check_rules(rules: list[tuple[str, str, dict[str, str]]], glass_ok: set[str], solid_ok: set[str], name: dict[str, str], rep: Report) -> None:
    solid = {name.get(k, k) for k in ("act", "alarm", "danger", "src", "calc", "inf")}
    defined = {k[2:] for _, sel, d in rules for k in d if k.startswith("--")} | {s.split("--")[1].strip() for _, s, _ in rules if s.startswith("@property")}
    used: set[str] = set()
    standard_bar = webkit_bar = False
    for at, sel, decls in rules:
        if "print" in at:
            continue
        for k, v in decls.items():
            used |= set(re.findall(r"var\(--([\w-]+)\s*\)", v))
            if k.startswith("--"):
                continue
            where = f"{sel[:60]} {{ {k}: {v[:60]} }}"
            bare = re.sub(r"var\([^()]*\)", "", v)
            rep.check(not re.search(r"#[0-9a-fA-F]{3,8}\b|\b(?:rgb|hsl)a?\(", bare) or k.startswith("mask") or "mask" in k, f"写死的颜色：{where}")
            m = re.fullmatch(r"var\(--([\w-]+)\)", v)
            if k in ("background", "background-color") and m and m[1] in solid:
                loud = [s.strip() for s in split(sel, ",") if not SOLID_OK.search(s) and s.strip() not in solid_ok]
                rep.check(not loud, f"彩色实底太多：{'、'.join(loud)[:80]} 用了 --{m[1]}，改用浅底或中性色。确实需要时加 --solid-ok")
            if k == "font-size":
                rep.check(bool(re.fullmatch(r"var\(--[\w-]+\)|inherit|100%|200%|calc\(var\(.+|0?\.\d+em", v)), f"字号没有用变量：{where}")
            if re.match(r"(padding|margin|gap|row-gap|column-gap)", k):
                odd = [x for x in re.findall(r"(?<![\w.-])(\d+)px", bare) if int(x) not in SPACE_OK]
                rep.check(not odd, f"间距不在 4 的倍数上：{where}")
            if k.endswith("radius"):
                rep.check(not re.search(r"[3-9]px|\d{2,}px", bare), f"圆角没有用变量：{where}")
            if k.startswith("transition"):
                rep.check(not re.search(r"(?<![\w-])[\d.]+m?s\b", bare), f"过渡时长没有用变量：{where}")
            if k in ("backdrop-filter", "-webkit-backdrop-filter") and not v.startswith("none"):
                rep.check(all(s.strip() in glass_ok for s in selectors(sel)), f"玻璃只给控件和导航，不给卡片和内容：{sel[:80]}。确实是浮层时加 --glass-ok")
            if k in ("scrollbar-color", "scrollbar-width") and "@supports not" not in at and "coarse" not in at and v != "none":
                standard_bar = True
        webkit_bar |= "::-webkit-scrollbar" in sel
    lost = sorted(used - defined)
    if lost:
        rep.skipped.append("用到但没有在样式里定义的变量，确认是否由脚本写入：" + "、".join(lost))
    rep.check(not (standard_bar and webkit_bar), "滚动条：标准属性会让 ::-webkit-scrollbar 失效，两种写法不能同时生效")
    rep.check(standard_bar or webkit_bar, "滚动条仍是浏览器默认样子，没有跟随主题")
    text = "\n".join(f"{at}|{sel}|{';'.join(f'{k}:{v}' for k, v in d.items())}" for at, sel, d in rules)
    rep.check(":focus-visible" in text, "没有键盘焦点样式 :focus-visible")
    still = [s for a, s, d in rules if "data-motion=off" in s or "prefers-reduced-motion" in a]
    rep.check(bool(still), "没有关闭动效的规则")
    rep.check(not still or any("*::before" in s for s in still), "关闭动效时伪元素要单独列出 *::before、*::after")
    if "backdrop-filter:" in text:
        opaque = [(s, d) for _, s, d in rules if "data-glass=off" in s and any(k.startswith("--glass") for k in d)] + [(s, d) for a, s, d in rules if "prefers-reduced-transparency" in a]
        rep.check(bool(opaque), "没有“减少透明度”时改为不透明的规则")
        rep.check(not opaque or any(s.startswith((":root[", "html[")) or "!important" in str(d) for s, d in opaque), "不透明规则的优先级低于深色主题，要写成 :root[data-glass=off]")
    rep.check("forced-colors" in text, "没有适配系统的高对比度主题（forced-colors）")


def main() -> int:
    ap = argparse.ArgumentParser(description="检查样式是否守住设计语言", formatter_class=argparse.RawDescriptionHelpFormatter, epilog=__doc__)
    ap.add_argument("paths", nargs="+", type=Path)
    ap.add_argument("--map", type=Path, help="角色和项目变量名的对应表，JSON")
    ap.add_argument("--glass-ok", action="append", default=[], help="允许使用玻璃的其他选择器")
    ap.add_argument("--solid-ok", action="append", default=[], help="允许使用彩色实底的其他选择器")
    args = ap.parse_args()
    files: list[Path] = []
    for p in args.paths:
        if not p.exists():
            print(f"找不到 {p}", file=sys.stderr)
            return 2
        files += sorted(f for f in p.rglob("*.css") if not {"node_modules", "dist"} & set(f.parts)) if p.is_dir() else [p]
    css = ""
    for f in files:
        src = f.read_text(encoding="utf-8")
        css += "\n".join(re.findall(r"<style[^>]*>(.*?)</style>", src, flags=re.S)) if f.suffix in (".html", ".vue", ".svelte") else src
        css += "\n"
    if not css.strip():
        print("没有找到样式", file=sys.stderr)
        return 2
    name = {k: str(v).removeprefix("--") for k, v in json.loads(args.map.read_text(encoding="utf-8")).items()} if args.map else {}
    rules, rep = parse(css), Report()
    check_contrast(themes(rules), name, rep)
    check_rules(rules, GLASS_OK | set(args.glass_ok), set(args.solid_ok), name, rep)
    for line in rep.bad:
        print("✗", line)
    for line in rep.skipped:
        print("- 没有检查：" + line)
    print(f"{len(files)} 个文件，{rep.done} 项检查，{len(rep.bad)} 处问题")
    return 1 if rep.bad else 0


if __name__ == "__main__":
    sys.exit(main())
