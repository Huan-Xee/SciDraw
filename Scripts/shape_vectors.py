"""Convert trusted versioned vector assets into static geometry only (no images,
CSS, event attributes, network references or executable expressions)."""
import math
import re
from collections import Counter
from xml.etree import ElementTree as ET

from fontTools.misc.transform import Identity
from fontTools.pens.recordingPen import RecordingPen
from fontTools.pens.transformPen import TransformPen
from fontTools.svgLib.path import parse_path
from fontTools.svgLib.path.shapes import PathBuilder

NUM = r'[-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][+-]?\d+)?'
HEX = re.compile('#[0-9a-fA-F]{6}')
OPS = {'moveTo': 'M', 'lineTo': 'L', 'curveTo': 'C', 'qCurveTo': 'Q', 'closePath': 'Z'}


def color(value, default='accent'):
    val = str(value).lower().strip()
    if HEX.fullmatch(val):
        return val.upper()
    if re.fullmatch('#[0-9a-f]{3}', val):
        return '#' + ''.join(c.upper()*2 for c in val[1:])
    if val.startswith('rgb('):
        ns = re.findall(NUM, val)
        if len(ns) == 3:
            return '#' + ''.join('%02X' % min(255, max(0, round(float(n)))) for n in ns)
    return {'none':'none', 'transparent':'none', 'white':'#FFFFFF', 'black':'#000000',
            'accent':'accent', 'ink':'ink', 'fill':'fill'}.get(val, default)


def svg_path(el, tr=Identity):
    pb = PathBuilder()
    attrs = {k: v for k,v in el.attrib.items() if k != 'transform'}
    pb.add_path_from_element(ET.Element(el.tag, attrs))
    pen = RecordingPen()
    for d in pb.paths:
        parse_path(re.sub(r'([Zz])(?:\s*[Zz])+', 'Z', d), TransformPen(pen, tr))
    return pen.value


def transform(spec):
    t = Identity
    for name, args in re.findall(r'(\w+)\(([^)]*)\)',spec):
        ns = [float(v) for v in re.findall(NUM,args)]
        if name == 'translate':
            t = t.translate(*ns)
        elif name == 'scale':
            t = t.scale(*ns)
        elif name == 'matrix':
            t = t.transform(tuple(ns))
        elif name == 'rotate':
            x,y = ns[1:] or [0,0]
            t = t.translate(x,y).rotate(math.radians(ns[0])).translate(-x,-y)
        else:
            raise ValueError('Unsupported transform')
    return t


def svg(data):
    root = ET.fromstring(data)
    ids = {}
    gradients = {}
    # mxGraph writes fallback solid attributes next to light-dark() styles.
    colors = dict(re.findall(r'(--mx-r[0-9]+):\s*(rgb\([^)]+\))', str(data)))
    css = dict(re.findall(r'\.([\w-]+)\s*\{\s*fill:\s*var\((--mx-r[0-9]+)\)',str(data)))
    for el in root.iter():
        el.tag = el.tag.rsplit('}',1)[-1]
        props = el.attrib
        css_key = css.get(el.get('class'))
        if css_key in colors:
            props['fill'] = colors[css_key]
        for item in el.get('style','').split(';'):
            if ':' in item:
                k,v=item.split(':',1)
                if 'light-dark(' not in v:
                    props[k.strip()] = v.strip()
        key = el.get('id')
        if key:
            ids['#'+key] = el
    for key, node in ids.items():
        if 'Gradient' in node.tag:
            stops = [color(e.get('stop-color')) for e in node if e.tag=='stop']
            if stops:
                gradients['url('+key+')']=stops[len(stops)//2]
    paths = []

    def walk(el,t,fill,stroke,sw,level=0):
        if level>25 or el.get('display')=='none' or str(el.get('opacity'))=='0':
            return
        t = t.transform(transform(el.get('transform','')))
        fill,stroke=el.get('fill',fill),el.get('stroke',stroke)
        if 'stroke-width' in el.attrib:
            sw=float(el.get('stroke-width').replace('px',''))
        if el.tag in ('svg','g','symbol','switch','a'):
            for child in el:
                walk(child,t,fill,stroke,sw,level+1)
        elif el.tag=='use':
            key=el.get('{http://www.w3.org/1999/xlink}href',el.get('href',''))
            if key in ids:
                t=t.translate(float(el.get('x',0)),float(el.get('y',0)))
                symbol = ids[key]
                if symbol.get('viewBox') and el.get('width') and el.get('height'):
                    x,y,w,h = map(float,symbol.get('viewBox').split())
                    t = t.scale(float(el.get('width')) / w, float(el.get('height')) / h).translate(-x,-y)
                walk(symbol,t,fill,stroke,sw,level+1)
        elif el.tag in ('path','rect','line','circle','ellipse','polyline','polygon'):
            ops = svg_path(el,t)
            paths.append((ops, color(gradients.get(fill,fill)),color(gradients.get(stroke,stroke)),
                          sw*math.hypot(t.xx,t.xy)))
    walk(root,Identity,'#000000','none',1)
    return normalize(paths)


def normalize(paths):
    # Every path is saved in a short, integer local coordinate system. Bound
    # controls too so that any permitted board placement remains finite.
    clean = []
    for ops,f,s,sw in paths:
        if not ops or (f=='none' and s=='none') or not any(k in ('curveTo','lineTo','qCurveTo') for k,a in ops):
            continue
        if ops[0][0]!='moveTo':
            continue
        clean.append((ops,f,s,sw))
    pts = [p for ops,*_ in clean for op,args in ops for p in args]
    if not pts:
        raise ValueError('no drawable path')
    xs,ys = zip(*pts)
    l,t = min(xs), min(ys)
    extent = max(max(xs)-l, max(ys)-t)
    if extent<=0:
        raise ValueError('degenerate geometry')
    scale=2048/extent
    w,h = [round(max(v*scale,16)) for v in (max(xs)-l, max(ys)-t)]
    parts = []
    for ops,f,s,sw in clean:
        data=[]
        for op,args in ops:
            if op not in OPS:
                continue
            points=' '.join(f'{round((x-l)*scale)} {round((y-t)*scale)}' for x,y in args)
            data.append(OPS[op]+points)
        if len(data)>24000:
            raise ValueError('complexity')
        parts.append([''.join(data), f, s, min(128,max(3,round(sw*scale))) if s!='none' else 0])
    if len(parts)>1400:
        raise ValueError('layers')
    inks=Counter(c for _,f,s,_ in parts for c in (f,s) if c not in ('none','#FFFFFF'))
    if not inks:
        for part in parts:
            for i in [1,2]:
                if part[i]=='#FFFFFF':
                    part[i]='accent'
    return w,h,parts
