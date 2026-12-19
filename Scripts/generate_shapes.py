"""Compile the offline sidebar census into inert path data and report omissions."""
from base64 import b64decode
from collections import Counter
from hashlib import sha256
import html
import json
from pathlib import Path
import re
import sys
from urllib.parse import unquote

from diagram_source import Archive, WEB
from shape_vectors import svg

ROOT = Path(__file__).resolve().parents[1]
groups = {
    '通用':'General|Misc|Basic|Advanced',
    '流程图':'Flowchart|Data Flow Diagram|Value Stream Mapping',
    '箭头':'Arrows',
    '图表':'Infographic',
    '软件建模':'UML|SysML|Entity Relation|ArchiMate|Archimate|C4|Threat Modeling|EIP|BPMN|Sitemap',
    '电气与电子':'Electrical',
    '过程工程':'Process Engineering',
    '液压与气动':'Fluid Power',
    '建筑与平面':'Floorplans|Cabinets',
    '计算机与网络':'Network|Active Directory|Allied Telesis|Cumulus',
    '机架与设备':'Rack',
    '网络架构':'Cisco|Citrix',
    '云原生':'Kubernetes|OpenStack|VMware',
    '亚马逊云':'AWS',
    '微软云':'Azure|CAE',
    '谷歌云':'GCP',
    '其他云服务':'Alibaba|IBM|Veeam|Salesforce',
    '办公与企业':'Office|SAP|Dynamics365|Atlassian',
    '界面原型':'Mockup|Bootstrap|GMDL|iOS|Android',
    '公共标识':'Signs',
    '网站图标':'Web Logos|Web Icons'
}
zh = dict(pair.split('=',1) for pair in """
General=通用 Misc=其他 Advanced=高级 Basic=基础 Flowchart=流程图 Arrows=箭头 Electrical=电气 Signs=标识
Science=科学 Computers=电脑 Technology=技术 Icons=图标 Users=用户 Nature=自然 Devices=设备
Transportation=交通 Healthcare=医疗 Safety=安全 Travel=旅行 Security=安全 Storage=存储
Architecture=架构 Analytics=分析 Compute=计算 Database=数据库 Databases=数据库 Networking=网络
Switches=交换机 Routers=路由器 Buildings=建筑 People=人物 Servers=服务器 Services=服务 Wireless=无线
Animals=动物 Food=食物 Sports=体育 Instruments=仪表 Transistors=晶体管 Diodes=二极管 Capacitors=电容
Inductors=电感 Resistors=电阻 Transmission=传输 Waveforms=波形 Radio=无线电 Piping=管道 Pumps=泵
Fittings=管件 Vessels=容器 Valves=阀门 Compressors=压缩机 Agitators=搅拌器 Filters=过滤器 Mixers=混合器
Separators=分离器 Engines=发动机 Feeders=给料机 Miscellaneous=其他 Floorplans=平面图 Cabinets=机柜
""".split())
zh.update({'Process Engineering':'工艺流程','Data Flow Diagram':'数据流图','Logic Gates':'逻辑门',
           'Operational Amplifiers':'运算放大器','Heat Exchangers':'换热器','Flow Sensors':'流量传感器',
           'Entity Relation':'实体关系','Value Stream Mapping':'价值流图','Web Icons':'网站图标',
           'Web Logos':'网站标志','Infographic':'信息图','Alibaba Cloud':'阿里云',
           'Fluid Power (ISO 1219)':'液压气动 ISO 1219','Sitemap':'站点地图','Machine Learning':'机器学习'})
keywords = dict(pair.split('=',1) for pair in """
computer=计算机 pc=电脑 laptop=笔记本 desktop=台式机 monitor=显示器 phone=电话 mobile=手机
router=路由器 wifi=无线 wlan=无线 wireless=无线 antenna=天线 satellite=卫星 radio=无线电
database=数据库 db=数据库 sql=数据库 server=服务器 cloud=云 storage=存储 firewall=防火墙
switch=交换机 gateway=网关 platform=平台 network=网络 user=用户 users=用户 person=人物 people=人物
device=设备 container=容器 cluster=集群 dashboard=仪表盘 mail=邮件 email=邮件 table=表格
file=文件 folder=文件夹 lock=锁 key=钥匙 home=主页 search=搜索 arrow=箭头 building=建筑
pump=泵 compressor=压缩机 pipe=管道 valve=阀门 reactor=反应器 separator=分离器 motor=电机
battery=电池 transistor=晶体管 transformer=变压器 resistor=电阻 diode=二极管 capacitor=电容
ground=接地 inductor=电感 current=电流 voltage=电压 sensor=传感器 generator=发电机
amplifier=放大器 heater=加热器 mixer=混合器 filter=过滤器 temperature=温度 water=水
lab=实验室 microscope=显微镜 health=健康 hospital=医院 medical=医疗 car=汽车 train=列车
door=门 window=窗户 chair=椅子 desk=桌子 bed=床 stairs=楼梯 tree=树 internet=互联网
rectangle=矩形 circle=圆形 decision=判断 document=文档 start=开始 end=结束 process=流程
chart=图表 data=数据 group=分组 service=服务 analysis=分析 machine=机器 model=模型
""".split())


def tidy(value):
    return re.sub(r'\s+', ' ', html.unescape(re.sub('<[^>]+>', ' ', str(value or '')))).strip()


def words(row, markup):
    title = tidy(row.get('title'))
    if not title:
        title = tidy(' '.join(re.findall('<text [^>]*>([^<>]+)</text>', markup)))
    if not title:
        title = tidy(row.get('tags'))[:65]
    if not title:
        raise ValueError('missing name')
    title=title[:104]
    palette = tidy(row['paletteTitle'])
    head = palette.split(' / ')[0]
    group = next((g for g, regex in groups.items() if re.match(regex,head)), '专业图形')
    source = ' · '.join(zh.get(token,token) for token in palette.split(' / '))
    tags = list(dict.fromkeys(re.findall(r'[a-z0-9]+',(' '.join([title,palette,tidy(row.get('tags'))])).lower())))
    tags += list(dict.fromkeys(keywords[t] for t in tags if t in keywords))
    return title,group,source,tags


def convert(markup, assets):
    if '<image' in markup:
        refs = re.findall(r'<image [^>]*?href="(.*?)"',markup)
        if len(refs)!=1:
            raise ValueError('compound image')
        ref = html.unescape(refs[0])
        if ref.startswith('data:image/svg+xml;base64,'):
            markup=b64decode(ref.split(',',1)[1])
        elif '/img/lib/' in ref and ref.endswith('.svg'):
            markup=assets[unquote(ref.split('/img/lib/',1)[1]).lower()]
        else:
            raise ValueError('raster')
    w,h,parts=svg(markup)
    paths=''.join(row[0] for row in parts)
    if not re.fullmatch(r'[MLCQZ0-9 ]+',paths):
        raise ValueError('path syntax')
    # Reject pure text boxes which would be blank after removing their labels.
    if len(parts)==1 and (parts[0][2]=='none' or '<text' in str(markup)) and not re.search('[CQ]',paths):
        if len(re.findall('L',paths))<=4 and len(set(re.findall(r'\d+',paths)))<=4 and w>32 and h>32:
            raise ValueError('plain box or label')
    unit=24 if min(w,h)<.6*max(w,h) else 17
    if min(w,h)<.24*max(w,h):
        unit=38
    size=[round(max(1,n*unit/max(w,h)),2) for n in (w,h)]
    return size+[w,h,parts]


def compact(obj):
    return json.dumps(obj,ensure_ascii=False,separators=(',',':'),allow_nan=False)


def main(folder):
    app=Archive()
    assets = {name.lower():data for name,data in app.images()}
    rejected = set(json.loads((ROOT/'Scripts/palette-audit/exclude.json').read_text()))
    outlines = set()
    index = json.loads((folder/'entries.json').read_text())
    images = json.loads((folder/'rendered.json').read_text())
    rows = index['rows']
    assert len(rows)==len(images)==13989 and not index['errors']
    inventory={}
    report={'reference':'draw.io 32.7.4', 'total':len(rows),'panels':len(index['palettes']),'byPanel':[]}
    for p in index['palettes']:
        report['byPanel'].append({'title':p['title'],'first':p['offset'],'total':p['count'],'matched':0})
    panels={r['first']:r for r in report['byPanel']}
    skips=Counter()
    reasons={}
    mapping=[]
    for i,(entry,markup) in enumerate(zip(rows,images)):
        if i in panels:
            panel=panels[i]
        try:
            if not markup:
                raise ValueError('no rendering')
            label,group,source,tags=words(entry,markup)
            a,b,w,h,parts=convert(markup, assets)
        except Exception as error:
            reason=str(error)[:70]
            skips[reason]+=1
            reasons[i]=reason
            mapping.append(None)
            continue
        # Exact duplicates can be searched by aliases but occupy one slot.
        payload=compact(parts)
        sig=sha256((str((w,h))+payload).encode('utf-8')).hexdigest()
        key='d-'+sig[:16]
        if key in rejected:
            reason='low contrast'
            skips[reason]+=1
            reasons[i]=reason
            mapping.append(None)
            continue
        outlines.add(tuple(p[0] for p in parts))
        if sig in inventory:
            existing=inventory[sig]
            existing[4]=' '.join(dict.fromkeys(existing[4].split()+tags))
        else:
            ink=Counter(c for _,f,s,_ in parts for c in (f,s) if c not in ('none','#FFFFFF'))
            replace=ink.most_common(1)[0][0] if ink else 'accent'
            inventory[sig]=[key,label,group,source,' '.join(tags),a,b,w,h,payload,replace]
        panel['matched']+=1
        mapping.append(key)
    report.update({'mapped':len(rows)-sum(skips.values()),'distinct':len(inventory),'outlines':len(outlines),'omissions':dict(skips),
                   'skipped':reasons,'idsByIndex':mapping})
    print('reference',len(rows),'matched',report['mapped'],'distinct',len(inventory),'skipped',skips.most_common(12))
    print(Counter(v[2] for v in inventory.values()))
    assert len(set(r[0] for r in inventory.values()))==len(inventory)
    print('unique outlines',len(outlines))
    assert len(outlines) >= .8*len(rows)
    (ROOT/'docs/verification/shapes.json').write_text(compact(report)+'\n')
    (ROOT/'Web/shape-data.js').write_text(
        "// Generated from the offline draw.io 32.7.4 sidebar. See ShapeNotices.txt.\nconst DiagramShapes=[\n"+
        ',\n'.join(compact(row) for row in inventory.values())+'\n];\n')
    (ROOT/'resources/ShapeNotices.txt').write_text(
        'SciDraw offline shape library\n\nSelected vector outlines adapted from draw.io 32.7.4, '
        'draw.io Ltd (formerly JGraph) and draw.io AG.\nhttps://github.com/jgraph/drawio\n'
        'Third-party marks and icons remain the property of their respective owners. '
        'No affiliation or endorsement is implied. See original terms before redistributing assets.\n'
        'Modifications in SciDraw: normalized vector coordinates, flat colours, editable captions, '
        'connection ports, Chinese categories and search terms. No draw.io runtime is bundled.\n\n'
        'Original terms for stencils and image collections:\n'+app.read(WEB+'stencils/LICENSE').decode()+
        '\n\nSource code license of the upstream web application:\n'+app.read('drawio/LICENSE').decode())


if __name__ == '__main__':
    main(Path(sys.argv[1]))
