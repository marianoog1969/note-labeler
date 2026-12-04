#!/usr/bin/env python3
"""Genera public/manual.html (español) y public/manual.en.html (inglés) a partir de tools/manual/*.
Uso: python3 tools/build_manual.py   (las imágenes se incrustan en base64)."""
import base64, os, re, sys
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
M = os.path.join(ROOT, "tools", "manual")
def rd(n): return open(os.path.join(M, n), encoding="utf-8").read()
def img(name):
    p = os.path.join(M, "img", name)
    mime = "image/jpeg" if name.endswith(".jpg") else "image/png"
    return f"data:{mime};base64," + base64.b64encode(open(p, "rb").read()).decode()
css = rd("style.css"); js = rd("script.js")
for lang, out in (("es", "manual.html"), ("en", "manual.en.html")):
    body = rd(f"{lang}.html")
    body = re.sub(r"\{\{img:([^}]+)\}\}", lambda m: img(m.group(1)), body)
    t = rd(f"{lang}.strings.txt").strip().split("\n")
    title, search_ph, of_txt, res_txt, none_txt, prev_txt, next_txt = [x.split("=", 1)[1] for x in t]
    j = js.replace("%OF%", of_txt).replace("%RES%", res_txt).replace("%NONE%", none_txt)
    html = f'''<!doctype html>
<html lang="{lang}">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<style>
{css}
</style>
</head>
<body>
{body}
<script>
{j}
</script>
</body>
</html>
'''
    html = html.replace("%PLACEHOLDER%", search_ph).replace("%PREV%", prev_txt).replace("%NEXT%", next_txt)
    open(os.path.join(ROOT, "public", out), "w", encoding="utf-8").write(html)
    print(out, len(html) // 1024, "KB")
