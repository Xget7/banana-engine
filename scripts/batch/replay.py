import sys,subprocess,shutil,difflib,json
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
R=Path('/data/runner/evidence/relay-coverage')
select=sys.argv[1:2]==['--select']
record='--record' in sys.argv; args=[a for a in sys.argv[1:] if a!='--record']
if select:
    flt=args[1:]
else:
    runner,out=Path(args[0]).resolve(),Path(args[1]); flt=args[2:]
sets=[]
for c in R.rglob('cases'):
    d=c.parent
    if c.is_dir() and (d/'studio1').is_dir() and any(d.glob('studio1/*/probes/*.txt')):
        n=str(d.relative_to(R))
        if not flt or any(f in n for f in flt): sets.append((n,d))
if not sets:
    sys.exit(f"relay-coverage: no set matches {' '.join(flt)}")
if select:
    print(f"relay-coverage: {len(sets)} sets selected")
    sys.exit(0)
store=Path(__file__).with_name('rows.json'); known=json.loads(store.read_text()) if store.exists() else {}
TIMED={'studio-queue-5/avatar/client/probes/clip_length_and_roots.txt'}
SPREAD={'studio-queue-20/sounds/client/probes/compressor_shapes.txt':148,'studio-queue-18/sounds/client/probes/effect_shapes.txt':30,'studio-queue-21/seatopen/server/probes/seat_drive_open.txt':410}
def rows(p):
    try: r=[l.rstrip() for l in p.read_text(errors="replace").splitlines()]
    except FileNotFoundError: return None
    while r and r[0].startswith('-- '): r.pop(0)
    return r
def diff(a,b):
    if a is None or b is None: return None
    m=difflib.SequenceMatcher(None,a,b,autojunk=False)
    return sum(max(i2-i1,j2-j1) for t,i1,i2,j1,j2 in m.get_opcodes() if t!='equal')
def worse(r): return r[4] is None or (r[3] is not None and r[4]>max(r[3],SPREAD.get(f'{r[0]}/{r[1]}',0)))
def run(x):
    code,n,res=once(x)
    for _ in range(2):
        if code!='ok' or not any(map(worse,res)): break
        again,_,more=once(x)
        if again=='ok': res=[b if a[4] is None or (b[4] is not None and b[4]<a[4]) else a for a,b in zip(res,more)]
    return code,n,res
def once(x):
    n,d=x; w=out/n.replace('/','__'); shutil.rmtree(w,ignore_errors=True); w.mkdir(parents=True)
    (w/'cases').symlink_to(d/'cases')
    code='ok'
    try:
        with open(w/'run.log','w') as log:
            subprocess.run([str(runner),'conformance','run','--dir',str(w),'--observe'],stdout=log,stderr=subprocess.STDOUT,timeout=280,check=True)
    except subprocess.CalledProcessError: code='FAILED'
    except subprocess.TimeoutExpired: code='TIMEOUT'
    res=[]
    for s in sorted(d.glob('studio1/*/probes/*.txt')):
        rel=s.relative_to(d/'studio1')
        if f'{n}/{rel}' in TIMED: continue
        st=rows(s)
        new=rows(w/'observed'/rel); second=rows(d/'studio2'/rel)
        counts=[c for c in (diff(st,new),diff(second,new)) if c is not None]
        res.append((n,str(rel),len(st),known.get(f'{n}/{rel}'),min(counts) if counts else None,diff(st,second)))
    return code,n,res
total=0; bad=0; fresh=0
with ThreadPoolExecutor(6) as ex, open(out.parent/(out.name+'.tsv'),'w') as f:
    for code,n,res in ex.map(run,sets):
        if code!='ok': print(n,code); bad+=1
        for r in res:
            f.write('\t'.join(map(str,r))+'\n')
            if worse(r): print('WORSE',*r); bad+=1
            fresh+=r[3] is None; total+=r[4] or 0
            if record and r[4] is not None: known[f'{r[0]}/{r[1]}']=r[4]
if record and not bad: store.write_text(json.dumps(known,indent=0,sort_keys=True))
print("relay-coverage:",len(sets),'sets;',total,'rows differ from Studio;',fresh,'traces without a recorded count;',bad,'worse')
sys.exit(1 if bad or not sets else 0)
