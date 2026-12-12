"""Run from any folder with Python 3.9+. No third-party dependencies."""
from pathlib import Path
from xml.etree import ElementTree as ET
import json, re, sys
base=Path(__file__).resolve().parents[1]
tokens=json.loads((base/'tokens/tokens.json').read_text())
def flatten(obj,key='--sd'):
 for k,v in obj.items():
  name=key+'-'+str(k)
  if isinstance(v,dict):yield from flatten(v,name)
  else:yield name,str(v)
def luminance(s):
 c=[int(s[i:i+2],16)/255 for i in (1,3,5)]
 return sum(w*(v/12.92 if v<=0.04045 else ((v+0.055)/1.055)**2.4) for v,w in zip(c,(.2126,.7152,.0722)))
def ratio(a,b):
 light,dark=sorted([luminance(a),luminance(b)],reverse=True)
 return (light+0.05)/(dark+0.05)
def pairs():
 c=tokens['color']
 for f in ('text','quiet','action','allow','block','pending','info'):
  for b in ('ground','panel'):yield f,b,ratio(c[f],c[b])
 yield 'ground','action',ratio(c['ground'],c['action'])
if __name__=='__main__':
 css=(base/'tokens/tokens.css').read_text().split('@media')[0]
 assert dict(flatten(tokens))==dict(re.findall(r'(--sd-[\w-]+):\s*([^;]+);',css)), 'CSS and JSON differ'
 for f,b,n in pairs():
  print(f'{f:10} on {b:8} {n:.2f}:1')
  assert n>=4.5
 intro=(base/'copy/README-intro.md').read_text()
 assert len(intro.split())==50
 assert len(json.loads((base/'copy/en.json').read_text()))==10
 assert len(list((base/'icons').glob('*.svg')))==20
 for p in [*base.glob('icons/*.svg'),*base.glob('logos/*.svg')]:
  e=ET.parse(p).getroot()
  assert 'viewBox' in e.attrib
  if p.parent.name=='icons':assert e.attrib['viewBox']=='0 0 24 24' and e.attrib['stroke']=='currentColor'
 for f in re.findall(r'url\("([^"]+)"\)',(base/'tokens/fonts.css').read_text()):
  assert (base/'tokens'/f).is_file()
 print('PASS | CSS parity, contrast, 50 words, 10 strings, 20 icons, SVG parsing and font paths')
