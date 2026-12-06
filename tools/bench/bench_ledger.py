"""Banco sintético: notas con muchas líneas adicionales (por debajo y por encima del pentagrama). Partituras aleatorias generadas con music21 y grabadas con verovio
(solución conocida). Uso: python3 bench_ledger.py   (pip install verovio cairosvg music21)
"""
import verovio,cairosvg,subprocess,json,sys,random,difflib
from collections import Counter
from music21 import stream,note,meter,clef
S=__import__('os').path.dirname(__import__('os').path.abspath(__file__)); BIN=sys.argv[1] if len(sys.argv)>1 else S+'/coretest/target/release/coretest'; W=S+'/bench_synth'; __import__('os').makedirs(W,exist_ok=True)
NP=int(sys.argv[2]) if len(sys.argv)>2 else 12; scale=int(sys.argv[3]) if len(sys.argv)>3 else 38
import os; RANGE=eval(os.environ.get("RANGE","list(range(-9,-1))*2+list(range(-1,10))+list(range(10,16))")); random.seed(7); MISS=Counter(); EXTRA=Counter(); GT=Counter(); DUR=Counter(); tot=[0,0,0,0]
for i in range(NP):
    s=stream.Part(); s.append(clef.TrebleClef()); s.append(meter.TimeSignature('4/4'))
    gt=[]
    for m in range(24):
        left=4.0
        while left>0:
            d=random.choice([q for q in [0.5,1,1,1.5,2,4] if q<=left ])
            if d==0.5 and left>=1: ds=[0.5,0.5]
            else: ds=[d]
            for dd in ds:
                st=random.choice(RANGE)
                n=note.Note(); n.pitch.diatonicNoteNum=st+31; n.quarterLength=dd; s.append(n); gt.append((st,dd))
            left-=sum(ds)
    p=W+'/l%d.musicxml'%i; s.write('musicxml',fp=p)
    tk=verovio.toolkit(); tk.setOptions({'pageWidth':2100,'pageHeight':2970,'scale':scale,'adjustPageHeight':False,'breaks':'auto'})
    tk.loadFile(p); svg=tk.renderToSVG(1); png=p[:-9]+'_%d.png'%scale
    cairosvg.svg2png(bytestring=svg.encode(),write_to=png,output_width=1653,output_height=2339,background_color='white')
    a=json.loads(subprocess.run([BIN,png],capture_output=True,text=True).stdout)
    nd=sorted(a['notes'],key=lambda n:(n['staff'],n['x']))
    det=[n['step'] for n in nd]; g=[x[0] for x in gt][:len(det)+5]
    sm=difflib.SequenceMatcher(None,det,g,autojunk=False)
    pm=sum(b.size for b in sm.get_matching_blocks())
    for tag,i1,i2,j1,j2 in sm.get_opcodes():
        if tag in('delete','replace'):
            for x in det[i1:i2]: EXTRA[x]+=1
        if tag in('insert','replace'):
            for x in g[j1:j2]: MISS[x]+=1
    for x in g: GT[x]+=1
    tot[0]+=len(g);tot[1]+=len(det);tot[2]+=pm
print('gt',tot[0],'det',tot[1],'ok',tot[2],'recall %.1f%% prec %.1f%%'%(100*tot[2]/tot[0],100*tot[2]/max(1,tot[1])))
print('MISS',sorted(MISS.items())); print('EXTRA',sorted(EXTRA.items()))
print('rate',{k:'%d/%d'%(MISS[k],GT[k]) for k in sorted(GT) if MISS[k]})
