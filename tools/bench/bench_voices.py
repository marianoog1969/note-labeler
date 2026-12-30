"""Banco sintético: dos voces en un mismo pentagrama (plicas arriba y abajo a la vez). Partituras aleatorias generadas con music21 y grabadas con verovio
(solución conocida). Uso: python3 bench_voices.py   (pip install verovio cairosvg music21)
"""
import verovio,cairosvg,subprocess,json,sys,random,difflib,collections
from music21 import stream,note,meter,clef
S=__import__('os').path.dirname(__import__('os').path.abspath(__file__)); BIN=sys.argv[1] if len(sys.argv)>1 else S+'/coretest/target/release/coretest'; W=S+'/bench_synth'; __import__('os').makedirs(W,exist_ok=True)
random.seed(5); T=collections.Counter()
BASE={'whole':16,'half':8,'quarter':4,'eighth':2,'sixteenth':1,'thirtysecond':.5}
def ndur(n):
    b=(8 if n['stem'] else 32 if n['beams'] else 16) if n['hollow'] else [4,2,1,0.5][min(max(n['beams'],0),3)]
    return b*(1.5 if n['dots']==1 else 1.75 if n['dots']>=2 else 1)
def fill(lo,hi,total):
    out=[];left=total
    while left>0:
        d=random.choice([q for q in [0.5,1,1,2,1.5] if q<=left])
        ds=[0.5,0.5] if d==0.5 and left>=1 else [d]
        for dd in ds: out.append((random.randint(lo,hi),dd))
        left-=sum(ds)
    return out
for i,scale in enumerate([30,38,48,38,38,30,38,48]):
    s=stream.Part(); s.append(clef.TrebleClef()); s.append(meter.TimeSignature('4/4')); gts=[[],[]]
    for mi in range(20):
        m=stream.Measure()
        if random.random()<0.35:
            for k,(lo,hi) in enumerate([(-1,6),(-1,6)]): pass
            seq=fill(-1,7,4.0)
            for st,d in seq:
                n=note.Note(quarterLength=d); n.pitch.diatonicNoteNum=31+st; m.append(n); gts[0].append(st)
        else:
            for k,(lo,hi) in enumerate([(4,10),(-3,4)]):
                v=stream.Voice(); v.id=str(k+1)
                for st,d in fill(lo,hi,4.0):
                    n=note.Note(quarterLength=d); n.pitch.diatonicNoteNum=31+st; n.stemDirection='up' if k==0 else 'down'; v.append(n); gts[k].append(st)
                m.insert(0,v)
        s.append(m)
    p=W+'/v%d.musicxml'%i; s.write('musicxml',fp=p)
    tk=verovio.toolkit(); tk.setOptions({'pageWidth':2100,'pageHeight':2970,'scale':scale,'adjustPageHeight':False,'breaks':'auto'})
    tk.loadFile(p); svg=tk.renderToSVG(1); png=p[:-9]+'.png'
    cairosvg.svg2png(bytestring=svg.encode(),write_to=png,output_width=1653,output_height=2339,background_color='white')
    a=json.loads(subprocess.run([BIN,png],capture_output=True,text=True).stdout)
    nd=sorted(a['notes'],key=lambda n:(n['staff'],n['x']))
    for lane in (0,1):
        det=[n['step'] for n in nd if n.get('lane',0)==lane]
        g=gts[lane][:len(det)+8] if lane==0 else gts[lane]
        sm=difflib.SequenceMatcher(None,det,g,autojunk=False); pm=sum(b.size for b in sm.get_matching_blocks())
        T['det%d'%lane]+=len(det); T['ok%d'%lane]+=pm
    sums=collections.defaultdict(float)
    for n in a['notes']:
        st=a['staves'][n['staff']]; k=(n['staff'],sum(1 for b in st['barlines'] if b<n['x']),n.get('lane',0)); sums[k]+=ndur(n)
    for r in a['rests']:
        st=a['staves'][r['staff']]; k=(r['staff'],sum(1 for b in st['barlines'] if b<r['x']),r.get('lane',0)); sums[k]+=BASE[r['kind']]
    T['meas']+=len(sums); T['meas16']+=sum(1 for v in sums.values() if abs(v-16)<1e-3)
    T['two']+=len({(k[0],k[1]) for k in sums if k[2]==1})
print(dict(T), 'lane0 %.1f%% lane1 %.1f%% sums %.1f%%'%(100*T['ok0']/max(1,T['det0']),100*T['ok1']/max(1,T['det1']),100*T['meas16']/max(1,T['meas'])))
