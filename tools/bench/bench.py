"""Banco de pruebas del detector: genera partituras con verovio a partir del corpus de music21 (solución conocida),
las pasa por el detector y mide acierto de altura y duración.

Uso:
  pip install verovio cairosvg music21
  cd tools/bench/coretest && cargo build --release && cd ..
  python3 bench.py 30 38      # 30 piezas, escala 38
"""
import verovio, cairosvg, subprocess, json, sys, os, difflib
from music21 import corpus, converter, stream, note, chord
S=os.path.dirname(os.path.abspath(__file__)); os.makedirs(S+'/bench',exist_ok=True)  # S/bench = imágenes generadas
ps=[str(p) for p in corpus.corpora.CoreCorpus().getPaths() if 'essen' in str(p).lower()]
N=int(sys.argv[1]) if len(sys.argv)>1 else 12
scale=int(sys.argv[2]) if len(sys.argv)>2 else 38
tot=dict(gt=0,det=0,pitch_ok=0,rhy_ok=0,matched=0)
def gt_tokens(part):
    out=[]
    for n in part.flatten().notes:
        if isinstance(n,chord.Chord): continue
        d=n.duration.quarterLength
        out.append((n.pitch.diatonicNoteNum-31, d, n.tie is not None and n.tie.type in('start','continue')))
    return out
def det_dur(n):
    base=(8 if n['stem'] else 16) if n['hollow'] else [4,2,1,1][min(max(n['beams'],0),3)]
    f=1.5 if n['dots']==1 else 1.75 if n['dots']>=2 else 1
    t=2/3 if n['tuplet']==3 else 1
    return base*f*t/4
for p in ps[::max(1,len(ps)//N)][:N]:
    try:
        sc=converter.parse(p)
        if isinstance(sc,stream.Opus): sc=sc.scores[0]
        part=sc.parts[0]
        m=part.measures(1,16)
        # sólo compases con clave de sol
        xmlp=S+'/bench/t.musicxml'; m.write('musicxml',fp=xmlp)
        tk=verovio.toolkit()
        tk.setOptions({'pageWidth':2100,'pageHeight':2970,'scale':scale,'adjustPageHeight':False,'breaks':'auto'})
        tk.loadFile(xmlp)
        svg=tk.renderToSVG(1)
        png=S+'/bench/'+os.path.basename(p)+'.png'
        cairosvg.svg2png(bytestring=svg.encode(),write_to=png,output_width=1653,output_height=2339,background_color='white')
        out=subprocess.run([S+'/coretest/target/release/coretest',png],capture_output=True,text=True).stdout
        a=json.loads(out)
        # sólo la primera página: tokens del ground truth hasta donde llegue verovio -> compara con prefijo
        gt=gt_tokens(m)
        from collections import Counter
        cg=Counter(x[0] for x in gt); cd=Counter(n['step'] for n in a['notes']); miss=cg-cd; extra=cd-cg
        TOT=globals().setdefault('TOT',[0,0,0,0]); TOT[0]+=len(gt); TOT[1]+=len(a['notes']); TOT[2]+=sum((cg&cd).values()); cgd=Counter((x[0],x[1]) for x in gt); cdd=Counter((n['step'],det_dur(n)) for n in a['notes']); TOT[3]+=sum((cgd&cdd).values())
        if os.environ.get('V'): print('  pages',tk.getPageCount(),'gt',len(gt),'det',len(a['notes']),'missed',dict(miss),'extra',dict(extra))
        nd=sorted([n for n in a['notes']],key=lambda n:(n['staff'],n['x']))
        det=[(n['step'],det_dur(n),n['tied']) for n in nd]
        k=len(det)
        g=gt[:k]
        sm=difflib.SequenceMatcher(None,[(x[0]) for x in det],[x[0] for x in g],autojunk=False)
        pm=sum(b.size for b in sm.get_matching_blocks())
        sm2=difflib.SequenceMatcher(None,[x[1] for x in det],[x[1] for x in g],autojunk=False)
        rm=sum(b.size for b in sm2.get_matching_blocks())
        if os.environ.get('SHOW') and os.path.basename(p).startswith(os.environ['SHOW']): print([x[0] for x in det][:30]); print([x[0] for x in g][:30]); print([x[1] for x in det][:30]); print([x[1] for x in g][:30])
        print(os.path.basename(p)[:22].ljust(22),'sp',round(a['staves'][0]['sp'],1) if a['staves'] else '-','gt',len(g),'det',k,'pitch %.0f%%'%(100*pm/max(1,len(g))),'rhythm %.0f%%'%(100*rm/max(1,len(g))))
        tot['gt']+=len(g);tot['det']+=k;tot['pitch_ok']+=pm;tot['rhy_ok']+=rm
    except Exception as e:
        print('ERR',os.path.basename(p),repr(e)[:100])
print('GT',TOT[0],'DET',TOT[1],'recall pitch %.1f%% | pitch+dur %.1f%% | precision pitch %.1f%%'%(100*TOT[2]/TOT[0],100*TOT[3]/TOT[0],100*TOT[2]/max(1,TOT[1])))
print({k:v for k,v in tot.items()}, 'pitch %.1f%% rhythm %.1f%%'%(100*tot['pitch_ok']/max(1,tot['gt']),100*tot['rhy_ok']/max(1,tot['gt'])))
