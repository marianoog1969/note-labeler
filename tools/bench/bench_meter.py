"""Banco sintético: cambios de compás a mitad de línea, también «C» y «¢». Partituras aleatorias generadas con music21 y grabadas con verovio
(solución conocida). Uso: python3 bench_meter.py   (pip install verovio cairosvg music21)
"""
import verovio,cairosvg,subprocess,json,sys,random
from music21 import stream,note,meter,clef
S=__import__('os').path.dirname(__import__('os').path.abspath(__file__)); BIN=sys.argv[1] if len(sys.argv)>1 else S+'/coretest/target/release/coretest'; W=S+'/bench_synth'; __import__('os').makedirs(W,exist_ok=True)
random.seed(3); tot=[0,0,0]; import re,collections; KIND=collections.Counter()
for i,scale in enumerate([30,38,48,38,38,30]):
    s=stream.Part(); s.append(clef.TrebleClef()); seq=[]
    sigs=['3/4','4/4c','2/2c','6/8','4/4c','2/4','2/2c','3/4','4/4c']
    for mi in range(40):
        if mi%4==0:
            sg=sigs[(mi//4+i)%len(sigs)]
            ts=meter.TimeSignature(sg[:-1] if sg.endswith('c') else sg)
            if sg=='4/4c': ts.symbol='common'
            if sg=='2/2c': ts.symbol='cut'
            m=stream.Measure(); m.append(ts); seq.append(sg)
        else: m=stream.Measure()
        left=ts.barDuration.quarterLength
        while left>0:
            d=random.choice([q for q in [0.5,1,2] if q<=left]); 
            n=note.Note(); n.pitch.diatonicNoteNum=31+random.randint(-2,10); n.quarterLength=d; m.append(n); left-=d
        s.append(m)
    p=W+'/m%d.musicxml'%i; s.write('musicxml',fp=p)
    tk=verovio.toolkit(); tk.setOptions({'pageWidth':2100,'pageHeight':2970,'scale':scale,'adjustPageHeight':False,'breaks':'auto'})
    tk.loadFile(p); svg=tk.renderToSVG(1); png=p[:-9]+'.png'
    cairosvg.svg2png(bytestring=svg.encode(),write_to=png,output_width=1653,output_height=2339,background_color='white')
    a=json.loads(subprocess.run([BIN,png],capture_output=True,text=True).stdout)
    got=[(si,[round(x[0]) for x in st['meters']]) for si,st in enumerate(a['staves'])]
    exp=[]
    for g in re.finditer(r'class="meterSig">\s*<use xlink:href="#(E0[0-9A-F]{2})[^"]*" transform="translate\((\d+), (\d+)\)',svg):
        exp.append(((500+int(g.group(2)))*1653/21000,(500+int(g.group(3)))*1653/21000,'C' if g.group(1)=='E08A' else '¢' if g.group(1)=='E08B' else 'n'))
    det=[(x[0],st['top'],st['bottom']) for st in a['staves'] for x in st['meters']]
    for e in exp:
        hit=any(abs(d[0]-e[0])<25 and d[1]-60<e[1]<d[2]+60 for d in det)
        tot[0]+=1; tot[1]+=hit; KIND[(e[2],hit)]+=1
        if not hit: print('  miss',png[-6:],e[2],round(e[0]),round(e[1]))
    for d in det:
        if not any(abs(d[0]-e[0])<25 and d[1]-60<e[1]<d[2]+60 for e in exp): tot[2]+=1; print('  extra',round(d[0]),round(d[1]))
print('meters',tot[0],'hit',tot[1],'extra',tot[2],dict(KIND))
