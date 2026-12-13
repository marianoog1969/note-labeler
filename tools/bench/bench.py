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
CORP=os.environ.get('CORPUS','essen')  # essen | bach | all | dir:CARPETA
FONT=os.environ.get('FONT','Leipzig')  # Leipzig | Bravura | Gootville | Leland | Petaluma
if CORP.startswith('dir:'):  # carpeta con .krn/.mxl/.musicxml (ver bancos_libres.sh)
    import glob
    ps=sorted(f for e in ('krn','mxl','musicxml','xml') for f in glob.glob(CORP[4:]+'/**/*.'+e,recursive=True))
else:
    ps=[str(p) for p in corpus.corpora.CoreCorpus().getPaths() if (CORP=='all' or CORP in str(p).lower())]
N=int(sys.argv[1]) if len(sys.argv)>1 else 12
scale=int(sys.argv[2]) if len(sys.argv)>2 else 38
tot=dict(gt=0,det=0,pitch_ok=0,rhy_ok=0,matched=0)
def gt_tokens(part):
    out=[]
    for n in part.flatten().notes:
        if isinstance(n,chord.Chord): continue
        d=round(float(n.duration.quarterLength),4)
        out.append((n.pitch.diatonicNoteNum-31, d, n.tie is not None and n.tie.type in('start','continue')))
    return out
def det_dur(n):
    base=(8 if n['stem'] else 16) if n['hollow'] else [4,2,1,0.5][min(max(n["beams"],0),3)]
    f=1.5 if n['dots']==1 else 1.75 if n['dots']>=2 else 1
    t=2/3 if n['tuplet']==3 else 1
    return round(base*f*t/4,4)
for p in ps[::max(1,len(ps)//N)][:N]:
    try:
        sc=converter.parse(p)
        if isinstance(sc,stream.Opus): sc=sc.scores[0]
        part=sc.parts[0]
        m=part.measures(1,16)
        # sólo compases con clave de sol
        xmlp=S+'/bench/t%d.musicxml'%os.getpid(); m.write('musicxml',fp=xmlp)
        tk=verovio.toolkit()
        tk.setOptions({'pageWidth':2100,'pageHeight':2970,'scale':scale,'adjustPageHeight':False,'breaks':'auto','font':FONT})
        tk.loadFile(xmlp)
        svg=tk.renderToSVG(1)
        png=S+'/bench/%s_%d_%d_'%(FONT,scale,os.getpid())+os.path.basename(p)+'.png'
        cairosvg.svg2png(bytestring=svg.encode(),write_to=png,output_width=1653,output_height=2339,background_color='white')
        out=subprocess.run([S+'/coretest/target/release/coretest',png],capture_output=True,text=True).stdout
        a=json.loads(out)
        # sólo la primera página: tokens del ground truth hasta donde llegue verovio -> compara con prefijo
        gt=gt_tokens(m)
        from collections import Counter
        cg=Counter(x[0] for x in gt); cd=Counter(n['step'] for n in a['notes']); miss=cg-cd; extra=cd-cg
        MD=globals().setdefault('MD',Counter()); MD.update(Counter(x[1] for x in gt)-Counter(round(det_dur(n),4) for n in a['notes'])); MS=globals().setdefault('MS',Counter()); MS.update(cg-cd); TOT=globals().setdefault('TOT',[0,0,0,0]); DE=globals().setdefault('DE',Counter());  TOT[0]+=len(gt); TOT[1]+=len(a['notes']); TOT[2]+=sum((cg&cd).values()); cgd=Counter((x[0],x[1]) for x in gt); cdd=Counter((n['step'],det_dur(n)) for n in a['notes']); TOT[3]+=sum((cgd&cdd).values())
        if os.environ.get('V'): print('  pages',tk.getPageCount(),'gt',len(gt),'det',len(a['notes']),'missed',dict(miss),'extra',dict(extra))
        nd=sorted([n for n in a['notes']],key=lambda n:(n['staff'],n['x']))
        det=[(n['step'],det_dur(n),n['tied']) for n in nd]
        k=len(det)
        g=gt[:k]
        DE=globals().setdefault('DE',Counter()); DE.update((a_[1],b_[1]) for a_,b_ in zip(g,det) if a_[0]==b_[0] and a_[1]!=b_[1])
        sm=difflib.SequenceMatcher(None,[(x[0]) for x in det],[x[0] for x in g],autojunk=False)
        pm=sum(b.size for b in sm.get_matching_blocks())
        sm2=difflib.SequenceMatcher(None,[x[1] for x in det],[x[1] for x in g],autojunk=False)
        rm=sum(b.size for b in sm2.get_matching_blocks())
        if os.environ.get('SHOW') and os.path.basename(p).startswith(os.environ['SHOW']): print([x[0] for x in det][:30]); print([x[0] for x in g][:30]); print([x[1] for x in det][:30]); print([x[1] for x in g][:30])
        print(os.path.basename(p)[:22].ljust(22),'sp',round(a['staves'][0]['sp'],1) if a['staves'] else '-','gt',len(g),'det',k,'pitch %.0f%%'%(100*pm/max(1,len(g))),'rhythm %.0f%%'%(100*rm/max(1,len(g))))
        tot['gt']+=len(g);tot['det']+=k;tot['pitch_ok']+=pm;tot['rhy_ok']+=rm
    except Exception as e:
        print('ERR',os.path.basename(p),repr(e)[:100])
from collections import Counter as C2
print('MISSDUR',MD.most_common(8)); print('MISSSTEP',sorted(MS.items())); print('DURERR',DE.most_common(14))
print('GT',TOT[0],'DET',TOT[1],'recall pitch %.1f%% | pitch+dur %.1f%% | precision pitch %.1f%%'%(100*TOT[2]/TOT[0],100*TOT[3]/TOT[0],100*TOT[2]/max(1,TOT[1])))
print({k:v for k,v in tot.items()}, 'pitch %.1f%% rhythm %.1f%%'%(100*tot['pitch_ok']/max(1,tot['gt']),100*tot['rhy_ok']/max(1,tot['gt'])))
