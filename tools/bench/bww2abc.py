"""Convierte una partitura de gaita en formato Bagpipe Music Writer (.bww) a ABC para gaita (K:HP), para grabarla con
abcm2ps. Cubre lo habitual: notas con duración y puntillo, adornos sencillos, dobles, golpes, agarres, birls, throws y
taorluaths, compases, repeticiones y casillas. Lo que no conoce lo salta.

Uso: python3 bww2abc.py tema.bww > tema.abc
Devuelve también (desde Python) el número de notas de la melodía: bww2abc(texto) -> (abc, notas).
"""
import re, sys

NOTE = {'LG': 'G', 'LA': 'A', 'B': 'B', 'C': 'c', 'D': 'd', 'E': 'e', 'F': 'f', 'HG': 'g', 'HA': 'a'}
DUR = {'1': 8, '2': 4, '4': 2, '8': 1, '16': 0.5, '32': 0.25}  # en corcheas (L:1/8)
SINGLE = {'gg': 'g', 'tg': 'a', 'eg': 'e', 'dg': 'd', 'cg': 'c', 'bg': 'B', 'fg': 'f', 'ag': 'A', 'hg': 'g'}
DOUBLING = {'lg': 'gGd', 'la': 'gAd', 'b': 'gBd', 'c': 'gcd', 'd': 'gde', 'e': 'gef', 'f': 'gfg', 'hg': 'gf', 'ha': 'ag'}
MULTI = {'grp': 'GdG', 'hgrp': 'dG', 'tar': 'GdGe', 'thrd': 'Gdc', 'hvthrd': 'GdGc', 'brl': 'AGAG', 'abr': 'AGAG',
         'gbr': 'gAGAG', 'tbr': 'aAGAG', 'crunl': 'GdGeAfA'}
METER = re.compile(r'^(\d+)_(\d+)$')
NOTE_TOK = re.compile(r'^(LG|LA|B|C|D|E|F|HG|HA)([rl]?)_(1|2|4|8|16|32)$')


def eighths(d):
    if d == 1: return ''
    if d == int(d): return str(int(d))
    for den in (2, 4, 8):
        if abs(d * den - round(d * den)) < 1e-9: return '%d/%d' % (round(d * den), den)
    return ''


def bww2abc(text, title='bww'):
    meter, lines, cur, pend, last, notes, beam = None, [], [], '', None, 0, False

    def flush_note():
        nonlocal last, beam
        if last:
            txt = last[0] + NOTE[last[1]] + eighths(last[2])
            if beam and cur: cur[-1] += txt  # sin espacio: misma barra que la nota anterior
            else: cur.append(txt)
            beam = last[3] == 'r' or (beam and last[3] == '' and last[2] < 2)
            last = None

    for raw in text.splitlines():
        line = raw.split('"')[0] if raw.lstrip().startswith('"') else raw
        toks = line.split()
        if not toks or toks[0] != '&' and not cur:
            continue
        for t in toks:
            m = NOTE_TOK.match(t)
            if t == '&':
                flush_note(); beam = False
                if cur: lines.append(' '.join(cur)); cur = []
                cur.append('')
            elif METER.match(t):
                a, b = METER.match(t).groups(); meter = meter or f'{a}/{b}'
                flush_note(); cur.append(f'[M:{a}/{b}]')
            elif m:
                flush_note()
                last = ['{%s}' % pend if pend else '', m.group(1), DUR[m.group(3)], m.group(2)]; pend = ''; notes += 1
            elif t.startswith("'") and t[1:].lower() in ('lg', 'la', 'b', 'c', 'd', 'e', 'f', 'hg', 'ha') and last:
                last[2] *= 1.5 if not t.startswith("''") else 1.75
            elif t in SINGLE: pend += SINGLE[t]
            elif t in MULTI: pend += MULTI[t]
            elif t.startswith(('db', 'hdb', 'tdb')):
                k = t[t.index('db') + 2:]
                pend += DOUBLING.get(k, '')
            elif t.startswith('str'): pend += 'G'
            elif t == 'gstd': pend += 'gde'
            elif t in ('!', '!t', '!I', 'I!', "I!''", "''!I", "'1", "'2", "_'"):
                flush_note(); beam = False
                cur.append({'!': '|', '!t': '|', '!I': '|]', 'I!': '|', "I!''": '|:', "''!I": ':|',
                            "'1": '[1', "'2": '[2', "_'": ''}[t])
        flush_note()
    if cur: lines.append(' '.join(cur))
    body = '\n'.join(l.strip() for l in lines if l.strip())
    return 'X:1\nT:%s\nM:%s\nL:1/8\nK:HP\n%s\n' % (title, meter or 'C', body), notes


if __name__ == '__main__':
    abc, n = bww2abc(open(sys.argv[1], encoding='utf-8', errors='replace').read(), sys.argv[1].split('/')[-1][:-4])
    sys.stdout.write(abc)
