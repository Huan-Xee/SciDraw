'use strict';

// Original, offline SciDraw symbols. Coordinates use five drawing units per mm.
// Fill/outline tokens are resolved by the same palette as other built-in nodes.
const CommonShapes = (() => {
  const rows = [];
  let group, category;
  function family(g, c) {
    group = g;
    category = c;
  }
  function add(slug, label, tags, w, h, ...parts) {
    rows.push([
      slug,
      label,
      group,
      category,
      `${tags} ${slug.replace(/-/g, ' ')}`,
      w / 5,
      h / 5,
      w,
      h,
      parts,
    ]);
  }
  const accent = 'accent',
    pale = 'fill',
    white = '#FFFFFF',
    tint = '#C7DAF4';
  const shape = (d, fill = pale, stroke = accent, sw = 1.8) => [d, fill, stroke, sw];
  const line = (d, sw = 1.8, stroke = accent) => shape(d, 'none', stroke, sw);
  const solid = (d, color = accent) => shape(d, color, 'none', 0);
  const list = (n, f) => Array.from({ length: n }, (_, i) => f(i));
  const fmt = (n) => Math.round(n * 100) / 100;
  const poly = (points) => points.map(([x, y], i) => `${i ? 'L' : 'M'} ${fmt(x)} ${fmt(y)}`).join(' ');
  const closed = (points) => poly(points) + ' Z';
  function box(x, y, w, h, r = 0, fill = pale) {
    const a = x + w,
      b = y + h;
    return shape(
      r
        ? `M ${x + r} ${y} L ${a - r} ${y} Q ${a} ${y} ${a} ${y + r} L ${a} ${b - r} Q ${a} ${b} ${a - r} ${b} L ${x + r} ${b} Q ${x} ${b} ${x} ${b - r} L ${x} ${y + r} Q ${x} ${y} ${x + r} ${y} Z`
        : closed([
            [x, y],
            [a, y],
            [a, b],
            [x, b],
          ]),
      fill,
    );
  }
  function oval(cx, cy, rx, ry = rx, fill = pale) {
    const x = rx * 0.552285,
      y = ry * 0.552285;
    return shape(
      `M ${cx + rx} ${cy} C ${cx + rx} ${fmt(cy + y)} ${fmt(cx + x)} ${cy + ry} ${cx} ${cy + ry} ` +
        `C ${fmt(cx - x)} ${cy + ry} ${cx - rx} ${fmt(cy + y)} ${cx - rx} ${cy} ` +
        `C ${cx - rx} ${fmt(cy - y)} ${fmt(cx - x)} ${cy - ry} ${cx} ${cy - ry} ` +
        `C ${fmt(cx + x)} ${cy - ry} ${cx + rx} ${fmt(cy - y)} ${cx + rx} ${cy} Z`,
      fill,
    );
  }
  const dot = (x, y, r = 3) => solid(oval(x, y, r)[0]);
  function polar(n, outer, inner = outer, angle = -Math.PI / 2) {
    const points = list(n, (i) => {
      const a = (i * 2 * Math.PI) / n + angle,
        r = i % 2 ? inner : outer;
      return [r * Math.cos(a), r * Math.sin(a)];
    });
    const xs = points.map((p) => p[0]),
      ys = points.map((p) => p[1]);
    const x0 = Math.min(...xs),
      y0 = Math.min(...ys);
    const sx = 96 / (Math.max(...xs) - x0),
      sy = 96 / (Math.max(...ys) - y0);
    return shape(closed(points.map(([x, y]) => [2 + (x - x0) * sx, 2 + (y - y0) * sy])));
  }

  family('通用', '基础图形');
  add(
    'diamond',
    '菱形',
    '判断 决策 判定 条件 分支 流程图 decision rhombus',
    120,
    80,
    shape('M 1 40 L 60 1 L 119 40 L 60 79 Z'),
  );
  add(
    'round-rect',
    '圆角矩形',
    '圆角 方框 处理 步骤 rounded rectangle process',
    120,
    70,
    box(1, 1, 118, 68, 12),
  );
  add(
    'pill',
    '开始或结束',
    '胶囊 终止 起止 跑道 端点 流程图 start end terminator',
    120,
    50,
    box(1, 1, 118, 48, 24),
  );
  add('circle', '圆形', '正圆 圆圈 连接点 connector', 80, 80, oval(40, 40, 39));
  add('triangle', '三角形', '等腰三角形 triangle', 100, 86, shape('M 50 2 L 98 85 L 2 85 Z'));
  add(
    'parallelogram',
    '平行四边形',
    '流程图 输入 输出 数据 input output data',
    120,
    70,
    shape('M 24 1 L 119 1 L 96 69 L 1 69 Z'),
  );
  add(
    'hexagon',
    '六边形',
    '流程图 准备 正六边形 蜂巢 preparation',
    116,
    100,
    shape('M 1 50 L 29 1 L 87 1 L 115 50 L 87 99 L 29 99 Z'),
  );
  add(
    'cylinder',
    '数据库',
    '圆柱 圆柱体 数据存储 数据库 database storage sql',
    90,
    100,
    shape('M 1 15 C 1 -3 89 -3 89 15 L 89 85 C 89 103 1 103 1 85 Z'),
    line('M 1 15 C 1 33 89 33 89 15'),
  );
  add(
    'document',
    '文档',
    '纸张 报告 记录 流程图 文件 paper file report',
    120,
    80,
    shape('M 1 1 L 119 1 L 119 70 C 83 40 41 99 1 70 Z'),
  );
  const cloud =
    'M 27 78 C -4 78 -7 39 20 36 C 17 14 40 6 54 16 C 72 -12 113 3 112 34 C 145 27 150 78 118 78 Z';
  add('cloud', '云朵', '云计算 网络 云端 internet network storage', 142, 80, shape(cloud));
  add(
    'cube',
    '立方体',
    '正方体 三维 长方体 盒子 张量 cuboid box tensor 3d',
    102,
    94,
    shape('M 1 21 L 29 1 L 101 1 L 101 73 L 73 93 L 1 93 Z'),
    shape('M 73 21 L 101 1 L 101 73 L 73 93 Z', tint),
    line('M 1 21 L 73 21'),
  );
  add(
    'folded-page',
    '折角纸张',
    '文件 文本 便笺 书页 file note dog ear',
    90,
    102,
    shape('M 1 1 L 65 1 L 89 25 L 89 101 L 1 101 Z'),
    shape('M 65 1 L 65 25 L 89 25 Z', tint),
  );
  add(
    'star',
    '五角星',
    '星形 重点 收藏 five point',
    100,
    96,
    shape(
      closed([
        [50, 2],
        [65, 32],
        [98, 37],
        [74, 60],
        [80, 94],
        [50, 78],
        [20, 94],
        [26, 60],
        [2, 37],
        [35, 32],
      ]),
    ),
  );
  add('square', '正方形', '方块 方形 box', 80, 80, box(1, 1, 78, 78));
  add('rounded-square', '圆角正方形', '圆角方块 squircle', 80, 80, box(1, 1, 78, 78, 16));
  add('trapezoid', '梯形', '手动操作 等腰梯形 ladder', 112, 72, shape('M 24 1 L 88 1 L 111 71 L 1 71 Z'));
  add('right-triangle', '直角三角形', '几何 坡度 right triangle', 100, 86, shape('M 1 2 L 98 85 L 1 85 Z'));
  add('inverted-triangle', '倒三角形', '倒置 向下三角形 down', 100, 86, shape('M 2 1 L 98 1 L 50 84 Z'));
  add('pentagon', '五边形', '正五边形 polygon', 100, 96, shape('M 50 1 L 99 37 L 80 95 L 20 95 L 1 37 Z'));
  add('octagon', '八边形', '正八边形 停止 停牌 stop', 100, 100, polar(8, 1, 1, Math.PI / 8));
  add(
    'cross',
    '十字形',
    '十字架 加号 plus hospital',
    96,
    96,
    shape('M 32 1 L 64 1 L 64 32 L 95 32 L 95 64 L 64 64 L 64 95 L 32 95 L 32 64 L 1 64 L 1 32 L 32 32 Z'),
  );
  add('semi-circle', '半圆', '半圆形 semicircle dome', 104, 54, shape('M 1 53 C 1 -15 103 -15 103 53 Z'));
  add(
    'quarter-circle',
    '四分之一圆',
    '四分圆 象限 quadrant',
    80,
    80,
    shape('M 1 1 C 44 1 79 36 79 79 L 1 79 Z'),
  );
  add('sector', '扇形', '圆扇形 角度 pie wedge', 104, 80, shape('M 52 79 L 1 22 Q 52 -19 103 22 Z'));
  add(
    'ring',
    '圆环',
    '环形 空心 环状 孔洞 donut annulus',
    100,
    100,
    shape(
      oval(50, 50, 49)[0] +
        ' M 78 50 C 78 35 65 22 50 22 C 35 22 22 35 22 50 C 22 65 35 78 50 78 C 65 78 78 65 78 50 Z',
    ),
  );
  add(
    'double-circle',
    '双圈',
    '双圆 同心圆 事件 event concentric',
    90,
    90,
    oval(45, 45, 44),
    oval(45, 45, 37),
  );
  add(
    'moon',
    '月牙',
    '新月 弯月 crescent night',
    86,
    100,
    shape('M 85 80 C 35 141 -43 28 36 1 C 8 38 46 95 85 80 Z'),
  );
  add(
    'heart',
    '爱心',
    '心形 heart',
    100,
    90,
    shape('M 50 89 C 42 78 1 54 1 27 C 1 -4 38 -7 50 17 C 62 -7 99 -4 99 27 C 99 54 58 78 50 89 Z'),
  );
  add(
    'teardrop',
    '水滴',
    '泪滴 液滴 drop water',
    78,
    100,
    shape('M 39 2 C 30 22 1 43 1 61 C 1 111 77 111 77 61 C 77 43 48 22 39 2 Z'),
  );
  add(
    'four-point-star',
    '四角星',
    '闪光 星光 sparkle',
    100,
    100,
    shape('M 50 1 Q 56 45 99 50 Q 55 55 50 99 Q 45 55 1 50 Q 44 45 50 1 Z'),
  );
  add('six-point-star', '六角星', '星形 六芒星 hexagram', 100, 100, polar(12, 1, 0.58));
  add('burst', '爆炸形', '星爆 锯齿 徽章 explosion', 100, 100, polar(24, 1, 0.69));
  add(
    'frame',
    '矩形框',
    '边框 空心 窗口 border',
    122,
    82,
    shape('M 1 1 L 121 1 L 121 81 L 1 81 Z M 12 12 L 12 70 L 110 70 L 110 12 Z'),
  );
  add(
    'bevel',
    '斜面矩形',
    '浮雕 按钮 立体 边框 button',
    122,
    72,
    box(1, 1, 120, 70),
    shape('M 111 11 L 121 1 L 121 71 L 1 71 L 11 61 L 111 61 Z', tint),
    line('M 1 1 L 11 11 L 111 11 M 11 11 L 11 61 M 111 61 L 121 71'),
  );
  add(
    'snip',
    '切角矩形',
    '缺角矩形 倒角 clipped corner',
    120,
    70,
    shape('M 1 1 L 99 1 L 119 21 L 119 69 L 1 69 Z'),
  );
  add(
    'ticket',
    '票券',
    '凭证 门票 优惠券 coupon',
    122,
    72,
    shape('M 1 1 L 121 1 L 121 25 C 107 25 107 47 121 47 L 121 71 L 1 71 L 1 47 C 15 47 15 25 1 25 Z'),
    line('M 88 1 L 88 10 M 88 16 L 88 25 M 88 31 L 88 40 M 88 46 L 88 55 M 88 61 L 88 71'),
  );
  family('通用', '立体图形');
  add(
    'sphere',
    '球体',
    '三维 地球 立体 globe 3d',
    100,
    100,
    oval(50, 50, 49),
    oval(50, 50, 49, 15, 'none'),
    oval(50, 50, 20, 49, 'none'),
  );
  add(
    'cone',
    '圆锥体',
    '圆锥 锥形 三维 3d',
    96,
    106,
    shape('M 48 2 L 95 90 C 95 110 1 110 1 90 Z'),
    line('M 1 90 C 1 70 95 70 95 90'),
  );
  add(
    'pyramid',
    '四棱锥',
    '三维 金字塔 立体 3d',
    112,
    106,
    shape('M 55 2 L 111 80 L 55 105 L 1 80 Z'),
    shape('M 55 2 L 111 80 L 55 105 Z', tint),
  );
  add(
    'isometric',
    '等轴立方体',
    '等距立体 三维 方块 3d isometric cube',
    102,
    114,
    shape('M 1 29 L 51 1 L 101 29 L 101 85 L 51 113 L 1 85 Z'),
    shape('M 51 57 L 101 29 L 101 85 L 51 113 Z', tint),
    line('M 1 29 L 51 57'),
  );
  add(
    'slab',
    '平面板',
    '透视 平板 立体 薄片 3d plate',
    130,
    70,
    shape('M 1 49 L 43 1 L 129 1 L 129 21 L 87 69 L 1 69 Z'),
    shape('M 87 49 L 129 1 L 129 21 L 87 69 Z', tint),
    line('M 1 49 L 87 49'),
  );
  add(
    'tube',
    '横向圆柱',
    '管道 滚筒 磁鼓 圆筒 3d drum pipe',
    124,
    76,
    shape('M 16 1 L 108 1 C 128 1 128 75 108 75 L 16 75 C -4 75 -4 1 16 1 Z'),
    oval(16, 38, 15, 37, tint),
  );

  family('流程图', '流程符号');
  add(
    'subprocess',
    '子流程',
    '预定义过程 子程序 处理 predefined process',
    120,
    70,
    box(1, 1, 118, 68),
    line('M 13 1 L 13 69 M 107 1 L 107 69'),
  );
  add(
    'internal-storage',
    '内部存储',
    '内存 存储器 memory',
    118,
    78,
    box(1, 1, 116, 76),
    line('M 1 14 L 117 14 M 15 1 L 15 77'),
  );
  add(
    'manual-input',
    '手动输入',
    '人工输入 参数 manual input',
    118,
    74,
    shape('M 1 21 L 117 1 L 117 73 L 1 73 Z'),
  );
  add(
    'manual-operation',
    '人工操作',
    '倒梯形 手动操作 manual operation',
    118,
    74,
    shape('M 1 1 L 117 1 L 96 73 L 22 73 Z'),
  );
  add('delay', '延迟', '延时 等待 D形 wait', 118, 74, shape('M 1 1 L 81 1 C 129 1 129 73 81 73 L 1 73 Z'));
  add(
    'display',
    '显示',
    '显示器 输出 屏幕 monitor screen',
    124,
    72,
    shape('M 1 36 L 26 1 L 103 1 C 129 1 129 71 103 71 L 26 71 Z'),
  );
  add(
    'stored-data',
    '存储数据',
    '存储器 访问 memory',
    124,
    72,
    shape('M 21 1 L 122 1 C 94 1 94 71 122 71 L 21 71 C -5 71 -5 1 21 1 Z'),
  );
  add(
    'magnetic-tape',
    '磁带',
    '顺序访问存储 序列 存储器 sequential data',
    86,
    86,
    shape('M 43 1 C 95 1 95 72 59 79 L 85 79 L 85 85 L 43 85 C -13 85 -13 1 43 1 Z'),
  );
  add(
    'paper-tape',
    '纸带',
    '打孔带 穿孔带 punched tape',
    120,
    70,
    shape('M 1 11 C 43 45 77 -23 119 11 L 119 59 C 77 25 43 93 1 59 Z'),
  );
  add(
    'punched-card',
    '穿孔卡片',
    '输入卡 穿孔卡 数据 punch card',
    120,
    70,
    shape('M 1 19 L 20 1 L 119 1 L 119 69 L 1 69 Z'),
  );
  add(
    'stack-doc',
    '多文档',
    '多页文件 多份文档 multiple documents',
    126,
    90,
    ...[2, 1, 0].map((i) =>
      shape(
        `M ${1 + 8 * i} ${17 - 8 * i} L ${109 + 8 * i} ${17 - 8 * i} L ${109 + 8 * i} ${78 - 8 * i} C ${76 + 8 * i} ${49 - 8 * i} ${40 + 8 * i} ${110 - 8 * i} ${1 + 8 * i} ${78 - 8 * i} Z`,
      ),
    ),
  );
  add(
    'off-page',
    '跨页连接',
    '离页引用 跨页引用 off page connector',
    90,
    90,
    shape('M 1 1 L 89 1 L 89 60 L 45 89 L 1 60 Z'),
  );
  add('sort', '排序', '分拣 sort', 90, 90, shape('M 1 45 L 45 1 L 89 45 L 45 89 Z'), line('M 1 45 L 89 45'));
  add('collate', '整理', '校对 汇集 沙漏 hourglass', 90, 90, shape('M 1 1 L 89 1 L 1 89 L 89 89 Z'));
  add(
    'merge',
    '合并',
    '合流 归并 merge combine',
    104,
    60,
    shape('M 2 1 L 102 1 L 52 59 Z'),
    line('M 29 33 L 75 33'),
  );
  add(
    'extract',
    '提取',
    '抽取 分离 extract',
    104,
    60,
    shape('M 2 59 L 102 59 L 52 1 Z'),
    line('M 29 27 L 75 27'),
  );
  add(
    'junction',
    '汇总连接',
    '连接汇合 求和 junction sum xor',
    62,
    62,
    oval(31, 31, 30),
    line('M 10 10 L 52 52 M 10 52 L 52 10'),
  );
  add(
    'or-junction',
    '或连接',
    '或门 逻辑 并发 or junction',
    62,
    62,
    oval(31, 31, 30),
    line('M 1 31 L 61 31 M 31 1 L 31 61'),
  );
  add(
    'loop-limit',
    '循环开始',
    '循环限制 loop start',
    116,
    64,
    shape('M 1 18 L 18 1 L 98 1 L 115 18 L 115 63 L 1 63 Z'),
  );
  add(
    'loop-end',
    '循环结束',
    '循环终止 loop end',
    116,
    64,
    shape('M 1 1 L 115 1 L 115 46 L 98 63 L 18 63 L 1 46 Z'),
  );
  add(
    'process-step',
    '流程步骤',
    '阶段 步骤 进程 进度 chevron process',
    124,
    62,
    shape('M 1 1 L 99 1 L 123 31 L 99 61 L 1 61 L 25 31 Z'),
  );
  add(
    'step-end',
    '末尾步骤',
    '最后阶段 结束 流程条 last step',
    120,
    62,
    shape('M 1 1 L 119 1 L 119 61 L 1 61 L 25 31 Z'),
  );
  add(
    'event-start',
    '起始事件',
    '开始 BPMN message event',
    70,
    70,
    oval(35, 35, 34),
    line('M 16 22 L 54 22 L 54 48 L 16 48 Z M 16 22 L 35 38 L 54 22'),
  );
  add(
    'event-timer',
    '定时事件',
    '计时器 时钟 时间 BPMN time clock',
    70,
    70,
    oval(35, 35, 34),
    oval(35, 35, 27),
    line('M 35 14 L 35 35 L 49 41', 3),
    dot(35, 35),
  );
  add(
    'gateway-parallel',
    '并行网关',
    '并发 流程分支 BPMN parallel gateway',
    80,
    80,
    shape('M 1 40 L 40 1 L 79 40 L 40 79 Z'),
    line('M 22 40 L 58 40 M 40 22 L 40 58', 5),
  );
  add(
    'gateway-exclusive',
    '排他网关',
    '互斥 流程分支 BPMN exclusive gateway xor',
    80,
    80,
    shape('M 1 40 L 40 1 L 79 40 L 40 79 Z'),
    line('M 26 26 L 54 54 M 26 54 L 54 26', 5),
  );
  add(
    'gateway-inclusive',
    '包容网关',
    '包含 流程分支 BPMN inclusive gateway',
    80,
    80,
    shape('M 1 40 L 40 1 L 79 40 L 40 79 Z'),
    line(oval(40, 40, 16)[0], 4),
  );
  add(
    'lane',
    '泳道',
    '跨职能流程图 分区 责任 swimlane pool',
    210,
    116,
    box(1, 1, 208, 114, 0, white),
    box(1, 1, 28, 114, 0, tint),
    line('M 1 58 L 209 58'),
  );
  add(
    'lane-v',
    '纵向泳道',
    '纵向跨职能流程图 分区 表格 vertical swimlane pool',
    180,
    140,
    box(1, 1, 178, 138, 0, white),
    box(1, 1, 178, 24, 0, tint),
    line('M 60 1 L 60 139 M 120 1 L 120 139'),
  );

  family('箭头', '块箭头');
  const arrow = [
    [1, 18],
    [74, 18],
    [74, 1],
    [119, 35],
    [74, 69],
    [74, 52],
    [1, 52],
  ];
  const mutual = [
    [1, 35],
    [38, 1],
    [38, 18],
    [102, 18],
    [102, 1],
    [139, 35],
    [102, 69],
    [102, 52],
    [38, 52],
    [38, 69],
  ];
  add('arrow-right', '右箭头', '向右 指向 方向 块箭头', 120, 70, shape(closed(arrow)));
  add('arrow-left', '左箭头', '向左 左向', 120, 70, shape(closed(arrow.map(([x, y]) => [120 - x, y]))));
  add('arrow-up', '上箭头', '向上 上升', 70, 120, shape(closed(arrow.map(([x, y]) => [y, 120 - x]))));
  add('arrow-down', '下箭头', '向下 下降', 70, 120, shape(closed(arrow.map(([x, y]) => [y, x]))));
  add('arrow-double', '双向箭头', '左右 双头 双向 horizontal double arrow', 140, 70, shape(closed(mutual)));
  add(
    'arrow-vertical',
    '上下箭头',
    '纵向 双向 双头 vertical double arrow',
    70,
    140,
    shape(closed(mutual.map(([x, y]) => [y, x]))),
  );
  add(
    'arrow-four',
    '四向箭头',
    '上下左右 移动 move quad arrow',
    124,
    124,
    shape(
      'M 62 1 L 87 27 L 74 27 L 74 50 L 97 50 L 97 37 L 123 62 L 97 87 L 97 74 L 74 74 L 74 97 L 87 97 L 62 123 L 37 97 L 50 97 L 50 74 L 27 74 L 27 87 L 1 62 L 27 37 L 27 50 L 50 50 L 50 27 L 37 27 Z',
    ),
  );
  add(
    'arrow-three',
    '三向箭头',
    '左上右 three way',
    124,
    88,
    shape(
      'M 62 1 L 87 27 L 74 27 L 74 50 L 97 50 L 97 37 L 123 62 L 97 87 L 97 74 L 27 74 L 27 87 L 1 62 L 27 37 L 27 50 L 50 50 L 50 27 L 37 27 Z',
    ),
  );
  add(
    'arrow-bent',
    '直角箭头',
    '折线箭头 转弯 bent',
    102,
    90,
    shape('M 1 89 L 1 18 L 65 18 L 65 1 L 101 32 L 65 63 L 65 46 L 29 46 L 29 89 Z'),
  );
  add(
    'arrow-turn',
    '回转箭头',
    '回头箭头 掉头 U形 u turn',
    106,
    98,
    shape(
      'M 1 97 L 1 38 C 1 -11 82 -11 82 38 L 82 55 L 105 55 L 70 96 L 35 55 L 57 55 L 57 38 C 57 20 26 20 26 38 L 26 97 Z',
    ),
  );
  add(
    'arrow-curved',
    '弧形箭头',
    '弯曲箭头 曲线 右弯 curved',
    120,
    86,
    shape('M 1 85 Q 8 20 76 16 L 76 1 L 119 35 L 76 68 L 76 52 Q 35 44 1 85 Z'),
  );
  add(
    'arrow-circular',
    '循环箭头',
    '环形箭头 顺时针 回环 刷新 refresh cycle',
    104,
    110,
    shape(
      'M 80 43 C 66 7 20 20 20 55 C 20 84 54 103 80 76 L 95 88 C 61 127 1 107 1 55 C 1 -1 72 -20 98 35 L 103 16 L 101 65 L 58 43 Z',
    ),
  );
  add(
    'arrow-callout',
    '箭头标注',
    '指示 指向 流程块 callout',
    130,
    76,
    shape('M 1 7 L 82 7 L 82 24 L 99 24 L 99 1 L 129 38 L 99 75 L 99 52 L 82 52 L 82 69 L 1 69 Z'),
  );
  add('arrow-dart', '飞镖箭头', '方向 指针 dart', 100, 76, shape('M 1 1 L 99 38 L 1 75 L 24 38 Z'));
  add(
    'arrow-fork',
    '分叉箭头',
    '分流 分支 双分支 split fork',
    116,
    100,
    shape(
      'M 45 99 L 45 62 L 17 34 L 1 50 L 1 1 L 49 1 L 33 17 L 58 42 L 83 17 L 67 1 L 115 1 L 115 50 L 99 34 L 71 62 L 71 99 Z',
    ),
  );
  add(
    'arrow-striped',
    '条纹箭头',
    '加速 前进 striped',
    120,
    70,
    box(1, 18, 5, 34),
    box(11, 18, 10, 34),
    shape('M 27 18 L 74 18 L 74 1 L 119 35 L 74 69 L 74 52 L 27 52 Z'),
  );
  add(
    'arrow-pentagon',
    '五边箭头',
    '指向 标记 标牌 pentagon block',
    116,
    60,
    shape('M 1 1 L 87 1 L 115 30 L 87 59 L 1 59 Z'),
  );
  family('箭头', '线形箭头');
  add(
    'pointer-right',
    '单向线箭头',
    '单箭头 向右 直线 线条 thin arrow',
    130,
    24,
    line('M 1 12 L 124 12', 2),
    solid('M 107 1 L 130 12 L 107 23 Z'),
  );
  add(
    'pointer-both',
    '双向线箭头',
    '双头 尺寸线 直线 thin arrow',
    130,
    24,
    line('M 6 12 L 124 12', 2),
    solid('M 107 1 L 130 12 L 107 23 Z M 23 1 L 0 12 L 23 23 Z'),
  );
  add(
    'pointer-dash',
    '虚线箭头',
    '虚线 连接线 dashed arrow',
    130,
    24,
    line(list(7, (i) => `M ${1 + 16 * i} 12 L ${11 + 16 * i} 12`).join(' '), 2),
    solid('M 107 1 L 130 12 L 107 23 Z'),
  );
  add(
    'pointer-curve',
    '曲线箭头',
    '弧线 弯曲 curved arrow',
    126,
    56,
    line('M 1 55 Q 53 -39 118 46', 2),
    solid('M 120 29 L 125 55 L 99 45 Z'),
  );
  add(
    'pointer-two',
    '往返箭头',
    '双向 反应 平衡 可逆 exchange reversible',
    132,
    50,
    line('M 2 13 L 129 13 L 114 2 M 130 37 L 3 37 L 18 48', 2),
  );

  family('标注', '注释与气泡');
  add(
    'speech',
    '对话气泡',
    '标注 圆角 对话框 会话 对话 chat balloon callout',
    120,
    90,
    shape(
      'M 13 1 L 107 1 Q 119 1 119 13 L 119 57 Q 119 69 107 69 L 54 69 L 29 89 L 31 69 L 13 69 Q 1 69 1 57 L 1 13 Q 1 1 13 1 Z',
    ),
  );
  add(
    'speech-box',
    '矩形气泡',
    '注释 对话框 批注 callout rectangle',
    120,
    88,
    shape('M 1 1 L 119 1 L 119 67 L 92 67 L 99 87 L 69 67 L 1 67 Z'),
  );
  add(
    'speech-oval',
    '椭圆气泡',
    '气泡 对话 批注 椭圆标注 callout ellipse',
    122,
    94,
    shape('M 33 73 C -22 54 -2 1 61 1 C 141 1 141 79 61 79 L 53 79 L 20 93 Z'),
  );
  add(
    'speech-thought',
    '思考气泡',
    '想法 思维 云形 思考 thought bubble',
    142,
    112,
    shape(cloud),
    oval(35, 90, 8),
    oval(20, 106, 5),
  );
  add(
    'speech-side',
    '侧向气泡',
    '左侧标注 对话 指示 bubble callout',
    132,
    70,
    shape('M 22 1 L 131 1 L 131 69 L 22 69 L 22 49 L 1 35 L 22 21 Z'),
  );
  add(
    'leader',
    '引线标注',
    '标注 折线 提示 callout',
    146,
    94,
    line('M 4 90 L 52 26 L 77 26'),
    dot(4, 90, 4),
    box(51, 1, 94, 52, 5),
  );
  add(
    'map-pin',
    '定位图钉',
    '地图 定位 标记 位置 地点 location marker',
    74,
    100,
    shape('M 37 99 C 25 78 1 58 1 37 C 1 -11 73 -11 73 37 C 73 58 49 78 37 99 Z'),
    oval(37, 37, 15, 15, white),
  );
  add(
    'tag',
    '标签',
    '挂牌 价签 标记 price label',
    124,
    66,
    shape('M 1 33 L 33 1 L 123 1 L 123 65 L 33 65 Z'),
    oval(23, 33, 6, 6, white),
  );
  add('bookmark', '书签', '丝带 标签 ribbon', 62, 96, shape('M 1 1 L 61 1 L 61 95 L 31 71 L 1 95 Z'));
  add(
    'flag',
    '旗帜',
    '标记 里程碑 milestone',
    104,
    96,
    line('M 2 2 L 2 94', 3),
    shape('M 2 8 C 36 -13 68 31 103 7 L 103 60 C 68 81 36 37 2 61 Z'),
  );
  add(
    'ribbon',
    '横幅',
    '缎带 标语 旗帜 banner',
    160,
    64,
    shape('M 1 17 L 37 17 L 37 63 L 1 63 L 15 40 Z M 159 17 L 123 17 L 123 63 L 159 63 L 145 40 Z', tint),
    shape('M 24 48 L 37 63 L 37 48 Z M 136 48 L 123 63 L 123 48 Z', accent),
    box(24, 1, 112, 47),
  );
  add(
    'sticky-note',
    '便签',
    '纸条 折角笔记 sticky note memo',
    90,
    90,
    shape('M 1 1 L 89 1 L 89 66 L 66 89 L 1 89 Z', '#FFF3CE'),
    shape('M 89 66 Q 75 70 66 66 Q 70 75 66 89 Z', '#F7D790'),
  );
  family('标注', '括号与尺寸');
  add(
    'overbrace',
    '上大括号',
    '花括号 区间 组合 brace top',
    144,
    26,
    line('M 1 25 Q 1 14 14 14 L 57 14 Q 72 14 72 1 Q 72 14 87 14 L 130 14 Q 143 14 143 25', 2),
  );
  add(
    'underbrace',
    '下大括号',
    '花括号 区间 组合 brace bottom',
    144,
    26,
    line('M 1 1 Q 1 12 14 12 L 57 12 Q 72 12 72 25 Q 72 12 87 12 L 130 12 Q 143 12 143 1', 2),
  );
  add(
    'left-brace',
    '左大括号',
    '花括号 分支 集合 brace',
    28,
    128,
    line('M 27 1 Q 14 1 14 15 L 14 50 Q 14 64 1 64 Q 14 64 14 78 L 14 113 Q 14 127 27 127', 2),
  );
  add(
    'right-brace',
    '右大括号',
    '花括号 分组 集合 brace',
    28,
    128,
    line('M 1 1 Q 14 1 14 15 L 14 50 Q 14 64 27 64 Q 14 64 14 78 L 14 113 Q 14 127 1 127', 2),
  );
  add(
    'brackets',
    '方括号',
    '区间 矩阵 中括号 bracket',
    120,
    92,
    line('M 18 1 L 1 1 L 1 91 L 18 91 M 102 1 L 119 1 L 119 91 L 102 91', 2),
  );
  add(
    'dimension',
    '尺寸线',
    '长度 尺寸标注 距离 标尺 measure distance',
    144,
    38,
    line('M 1 1 L 1 37 M 143 1 L 143 37 M 1 19 L 48 19 M 143 19 L 96 19'),
    solid('M 1 19 L 17 13 L 17 25 Z M 143 19 L 127 13 L 127 25 Z'),
  );
  add(
    'scale-bar',
    '比例尺',
    '长度 物理 比例 标尺 ruler',
    140,
    24,
    box(1, 5, 138, 14, 0, white),
    ...list(3, (i) => box(1 + i * 46, 5, 23, 14, 0, accent)),
  );

  family('图表', '统计示意图');
  const axes = line('M 2 1 L 2 78 L 119 78', 1.8, 'ink');
  const bars = [36, 58, 43, 70, 55];
  add(
    'column-chart',
    '柱状图示意',
    '条形图 直方图 示例 histogram bar chart',
    120,
    80,
    ...bars.map((h, i) => box(10 + i * 22, 78 - h, 15, h, 0, i === 3 ? accent : tint)),
    axes,
  );
  add(
    'bar-chart',
    '条形图示意',
    '水平柱状图 示例 horizontal bar chart',
    120,
    80,
    ...bars.map((v, i) => box(2, 5 + i * 15, Math.round(v * 1.6), 9, 0, i === 3 ? accent : tint)),
    axes,
  );
  add(
    'stacked-chart',
    '堆积图示意',
    '堆叠柱形图 堆积柱状图 stacked bar',
    120,
    80,
    ...bars.flatMap((v, i) => [
      box(10 + i * 22, 78 - v, 15, v, 0, tint),
      box(10 + i * 22, 78 - 4 * (i + 2), 15, 4 * (i + 2), 0, accent),
    ]),
    axes,
  );
  const trend = [
    [8, 65],
    [29, 42],
    [50, 52],
    [70, 17],
    [90, 33],
    [113, 7],
  ];
  add(
    'line-chart',
    '折线图示意',
    '趋势曲线 graph line chart',
    120,
    80,
    axes,
    line(poly(trend), 2.5),
    ...trend.map(([x, y]) => oval(x, y, 4, 4, white)),
  );
  add(
    'area-chart',
    '面积图示意',
    '趋势 累积 area chart',
    120,
    80,
    shape(poly([[2, 64], ...trend, [119, 18], [119, 78], [2, 78]]) + ' Z', tint),
    shape('M 2 72 L 28 60 L 50 68 L 80 48 L 99 51 L 119 37 L 119 78 L 2 78 Z', accent),
    axes,
  );
  add(
    'scatter-plot',
    '散点图示意',
    '分布 相关性 scatter plot',
    120,
    80,
    axes,
    ...[
      [13, 55],
      [21, 62],
      [38, 42],
      [40, 55],
      [34, 66],
      [51, 47],
      [52, 32],
      [69, 19],
      [73, 39],
      [83, 28],
      [99, 36],
      [97, 9],
      [108, 18],
    ].map(([x, y]) => dot(x, y, 3.6)),
  );
  add(
    'box-plot',
    '箱线图示意',
    '箱须图 四分位 box whisker',
    120,
    80,
    axes,
    ...[
      [27, 18, 31, 61, 70],
      [61, 8, 19, 44, 65],
      [95, 4, 29, 45, 56],
    ].flatMap(([x, a, b, c, d]) => [
      line(`M ${x} ${a} L ${x} ${d} M ${x - 7} ${a} L ${x + 7} ${a} M ${x - 7} ${d} L ${x + 7} ${d}`),
      box(x - 10, b, 20, c - b),
      line(`M ${x - 10} ${b + 11} L ${x + 10} ${b + 11}`, 3),
    ]),
  );
  add(
    'pie-chart',
    '饼图示意',
    '扇形 占比 比例 pie chart',
    100,
    100,
    oval(50, 50, 49),
    shape('M 50 50 L 50 1 C 77 1 99 23 99 50 L 50 50 Z', accent),
    shape('M 50 50 L 99 50 Q 99 78 76 91 Z', tint),
  );
  add(
    'donut-chart',
    '环图示意',
    '圆环 百分比 progress donut chart',
    100,
    100,
    oval(50, 50, 49),
    shape('M 50 50 L 50 1 C 77 1 99 23 99 50 C 99 77 77 99 50 99 L 50 50 Z', accent),
    oval(50, 50, 30, 30, white),
  );
  add(
    'radar',
    '雷达图示意',
    '蜘蛛图 radar chart',
    100,
    100,
    polar(6, 1),
    line('M 50 2 L 50 98 M 2 26 L 98 74 M 98 26 L 2 74'),
    shape('M 50 15 L 88 31 L 69 60 L 50 90 L 21 64 L 17 34 Z', tint),
  );
  add(
    'heatmap',
    '热力图示意',
    '热图 矩阵 heat map matrix',
    100,
    80,
    ...[0, 1, 2, 3, 1, 2, 3, 1, 0, 1, 3, 2, 1, 1, 2, 1, 0, 2, 3, 0].map((c, i) =>
      solid(box((i % 5) * 20 + 1, Math.floor(i / 5) * 20 + 1, 18, 18)[0], [pale, tint, '#85ADDE', accent][c]),
    ),
  );
  add(
    'normal',
    '正态分布示意',
    '高斯分布 钟形曲线 概率密度 bell curve gaussian',
    120,
    80,
    shape('M 2 78 C 40 78 34 3 60 3 C 86 3 80 78 118 78 Z'),
    line('M 60 3 L 60 78', 1.2),
    axes,
  );
  add(
    'funnel',
    '漏斗图示意',
    '转化 步骤 funnel chart',
    122,
    94,
    ...list(4, (i) =>
      shape(
        closed([
          [1 + 12 * i, 1 + 24 * i],
          [121 - 12 * i, 1 + 24 * i],
          [111 - 12 * i, 21 + 24 * i],
          [11 + 12 * i, 21 + 24 * i],
        ]),
        [pale, tint, '#85ADDE', accent][i],
      ),
    ),
  );
  family('图表', '结构与关系');
  add(
    'venn',
    '维恩图',
    '集合 交集 韦恩图 venn set',
    126,
    78,
    oval(39, 39, 38),
    oval(87, 39, 38, 38, 'none'),
    shape('M 63 9.54 C 81.7 24.5 81.7 53.5 63 68.46 C 44.3 53.5 44.3 24.5 63 9.54 Z', tint),
  );
  add(
    'venn-three',
    '三集合维恩图',
    '集合 交集 venn diagram',
    108,
    102,
    oval(54, 32, 31),
    oval(32, 70, 31, 31, 'none'),
    oval(76, 70, 31, 31, 'none'),
  );
  add(
    'tree',
    '组织结构',
    '树形图 层级 组织架构 hierarchy org chart',
    144,
    90,
    line('M 72 22 L 72 70 M 22 70 L 22 45 L 122 45 L 122 70'),
    box(48, 1, 48, 23, 4, tint),
    ...list(3, (i) => box(1 + i * 50, 66, 42, 23, 4)),
  );
  add(
    'timeline',
    '时间线',
    '时序 年表 里程碑 milestone timeline',
    180,
    70,
    line('M 1 35 L 179 35 M 23 35 L 23 16 M 67 35 L 67 54 M 111 35 L 111 16 M 155 35 L 155 54'),
    ...list(4, (i) => oval(23 + i * 44, 35, 5, 5, tint)),
    ...list(4, (i) => box(2 + i * 44, i % 2 ? 52 : 1, 42, 17, 3)),
  );
  add(
    'gantt',
    '甘特图示意',
    '项目 时间表 进度 计划 gantt chart',
    144,
    90,
    box(1, 1, 142, 88, 0, white),
    line(list(5, (i) => `M ${25 + 24 * i} 1 L ${25 + 24 * i} 89`).join(' '), 1, tint),
    ...list(4, (i) => box(6 + 24 * i, 8 + i * 20, 40 + i * 7, 12, 3, i % 2 ? accent : tint)),
  );
  add(
    'table',
    '表格',
    '表头 数据表 4列 grid table',
    144,
    96,
    box(1, 1, 142, 94, 0, white),
    box(1, 1, 142, 23, 0, tint),
    line('M 1 48 L 143 48 M 1 72 L 143 72 M 36 1 L 36 95 M 72 1 L 72 95 M 108 1 L 108 95'),
  );

  family('软件建模', 'UML');
  add(
    'actor',
    '参与者',
    '用户 人物 火柴人 角色 actor user uml',
    62,
    100,
    oval(31, 14, 13),
    line('M 31 27 L 31 62 M 2 39 L 60 39 M 5 98 L 31 62 L 57 98', 3),
  );
  add('use-case', '用例', '椭圆 用例图 use case uml', 132, 66, oval(66, 33, 65, 32));
  add(
    'class',
    '类',
    '类图 属性 方法 class uml',
    130,
    110,
    box(1, 1, 128, 108, 0, white),
    box(1, 1, 128, 26, 0, pale),
    line('M 1 68 L 129 68'),
  );
  add(
    'interface',
    '接口',
    '棒棒糖 提供接口 interface uml',
    100,
    48,
    line('M 1 24 L 55 24'),
    oval(76, 24, 23),
  );
  add(
    'socket',
    '需求接口',
    '所需接口 插座 socket interface uml',
    94,
    60,
    line('M 1 30 L 51 30 M 83 1 C 41 1 41 59 83 59'),
  );
  add(
    'component',
    '组件',
    '构件 模块 component uml',
    114,
    78,
    box(13, 1, 100, 76),
    box(1, 16, 24, 14, 0, tint),
    box(1, 48, 24, 14, 0, tint),
  );
  add(
    'package',
    '包',
    '命名空间 文件夹 folder package uml',
    122,
    84,
    box(1, 1, 50, 20, 0, tint),
    box(1, 21, 120, 62),
  );
  add(
    'node',
    '部署节点',
    '系统 节点 设备 deployment node uml',
    126,
    84,
    shape('M 1 17 L 25 1 L 125 1 L 125 67 L 101 83 L 1 83 Z'),
    line('M 1 17 L 101 17 L 125 1 M 101 17 L 101 83'),
    box(71, 28, 19, 12, 0, white),
  );
  add(
    'state',
    '状态',
    '状态机 活动图 state machine uml',
    120,
    80,
    box(1, 1, 118, 78, 14),
    line('M 1 25 L 119 25'),
  );
  add('initial', '初始节点', '实心圆 起点 开始 initial state uml', 38, 38, dot(19, 19, 19));
  add(
    'final',
    '终止节点',
    '终点 结束 活动终止 final state uml',
    44,
    44,
    oval(22, 22, 21, 21, white),
    dot(22, 22, 14),
  );
  add(
    'flow-final',
    '流终止',
    '终止节点 结束 flow final state uml',
    44,
    44,
    oval(22, 22, 21, 21, white),
    line('M 7 7 L 37 37 M 7 37 L 37 7', 2.6),
  );
  add('fork', '同步条', '并发 分叉 汇合 加粗线 fork join uml', 120, 12, solid(box(0, 0, 120, 12)[0]));
  add(
    'lifeline',
    '生命线',
    '时序图 顺序图 对象 sequence diagram lifeline uml',
    84,
    170,
    box(1, 1, 82, 34),
    line(list(10, (i) => `M 42 ${35 + 14 * i} L 42 ${43 + 14 * i}`).join(' ')),
  );
  add('activation', '激活条', '时序图 执行期 activation sequence uml', 24, 122, box(1, 1, 22, 120, 0, white));
  add(
    'fragment',
    '交互片段',
    '时序图 组合片段 边框 frame fragment uml',
    160,
    118,
    box(1, 1, 158, 116, 0, white),
    shape('M 1 1 L 64 1 L 64 14 L 55 23 L 1 23 Z'),
  );
  add(
    'control',
    '控制类',
    '控制器 图标 robustness control uml',
    80,
    92,
    oval(40, 51, 39),
    line('M 53 2 L 35 12 L 53 23', 2.6),
  );
  add(
    'boundary',
    '边界类',
    '界面边界 robustness boundary uml',
    106,
    80,
    oval(66, 40, 39),
    line('M 1 1 L 1 79 M 1 40 L 27 40'),
  );
  add(
    'entity-icon',
    '实体类',
    '分析实体 robustness entity uml',
    80,
    80,
    oval(40, 40, 39),
    line('M 1 79 L 79 79'),
  );
  add(
    'generalization',
    '泛化',
    '继承 空心箭头 inheritance generalization uml',
    126,
    36,
    line('M 1 18 L 96 18'),
    shape('M 96 1 L 125 18 L 96 35 Z', white),
  );
  add(
    'aggregation',
    '聚合',
    '空心菱形 aggregation uml',
    126,
    34,
    line('M 1 17 L 79 17'),
    shape('M 79 17 L 102 1 L 125 17 L 102 33 Z', white),
  );
  add(
    'composition',
    '组合',
    '实心菱形 composition uml',
    126,
    34,
    line('M 1 17 L 79 17'),
    shape('M 79 17 L 102 1 L 125 17 L 102 33 Z', accent),
  );
  family('软件建模', '实体关系图');
  add('entity', '实体', 'ER ERD 数据库 数据表 陈氏 entity', 120, 64, box(1, 1, 118, 62, 0, white));
  add(
    'weak-entity',
    '弱实体',
    'ER ERD 数据库 陈氏 weak entity',
    120,
    64,
    box(1, 1, 118, 62, 0, white),
    box(7, 7, 106, 50, 0, white),
  );
  add(
    'relation',
    '关系',
    'ER ERD 菱形 联系 陈氏 relationship',
    124,
    68,
    shape('M 1 34 L 62 1 L 123 34 L 62 67 Z', white),
  );
  add(
    'identifying',
    '标识关系',
    'ER ERD 双菱形 弱关系 identifying relationship',
    124,
    68,
    shape('M 1 34 L 62 1 L 123 34 L 62 67 Z M 13 34 L 62 7 L 111 34 L 62 61 Z', white),
  );
  add('attribute', '属性', 'ER ERD 属性 attribute', 108, 58, oval(54, 29, 53, 28, white));
  add(
    'key-attribute',
    '键属性',
    'ER ERD 主键 key attribute',
    108,
    58,
    oval(54, 29, 53, 28, white),
    line('M 23 39 L 85 39'),
  );
  add(
    'multivalued',
    '多值属性',
    'ER ERD 双椭圆 multivalued attribute',
    108,
    58,
    oval(54, 29, 53, 28, white),
    oval(54, 29, 47, 22, white),
  );
  add(
    'db-table',
    '数据库表',
    '数据模型 ERD 主键 字段 表格 sql database table',
    126,
    110,
    box(1, 1, 124, 108, 0, white),
    box(1, 1, 124, 24, 0, tint),
    line('M 24 25 L 24 109 M 1 46 L 125 46 M 1 67 L 125 67 M 1 88 L 125 88'),
    oval(10, 35, 4),
    line('M 14 35 L 20 35 L 20 38', 2),
  );
  add(
    'one-many',
    '一对多',
    'ER ERD 鸟爪 关系 one to many crow foot',
    126,
    40,
    line('M 1 20 L 125 20 M 14 1 L 14 39 M 125 1 L 99 20 L 125 39'),
  );
  add(
    'many-many',
    '多对多',
    'ER ERD 鸟爪 关系 many to many crow foot',
    126,
    40,
    line('M 1 20 L 125 20 M 1 1 L 27 20 L 1 39 M 125 1 L 99 20 L 125 39'),
  );
  family('计算机与网络', '硬件与网络');
  add(
    'desktop',
    '台式电脑',
    '屏幕 显示器 个人电脑 计算机 pc monitor computer',
    118,
    94,
    box(1, 1, 116, 74, 5),
    box(8, 8, 102, 56, 0, white),
    shape('M 48 75 L 70 75 L 73 88 L 88 88 L 88 93 L 30 93 L 30 88 L 45 88 Z', tint),
    dot(59, 70, 2),
  );
  add(
    'laptop',
    '笔记本电脑',
    '电脑 计算机 客户端 客户机 pc computer notebook',
    136,
    90,
    box(12, 1, 112, 76, 6),
    box(19, 8, 98, 62, 0, white),
    shape('M 1 77 L 135 77 Q 134 89 124 89 L 12 89 Q 2 89 1 77 Z', tint),
    line('M 52 82 L 84 82'),
  );
  add(
    'mobile',
    '智能手机',
    '移动终端 手机 iphone phone smartphone',
    64,
    116,
    box(1, 1, 62, 114, 10),
    box(6, 13, 52, 86, 1, white),
    line('M 24 7 L 40 7', 2),
    oval(32, 107, 4),
  );
  add(
    'server',
    '服务器',
    '计算 存储 机架 主机 server rack host',
    112,
    94,
    ...list(3, (i) => [
      box(1, 1 + i * 32, 110, 28, 4),
      dot(14, 15 + i * 32, 4),
      dot(27, 15 + i * 32, 2),
      line(list(5, (j) => `M ${76 + j * 6} ${8 + i * 32} L ${76 + j * 6} ${22 + i * 32}`).join(' ')),
    ]).flat(),
  );
  add(
    'db-server',
    '数据仓库',
    '数据库 数据存储 磁盘 storage database sql disk',
    90,
    100,
    shape('M 1 15 C 1 -3 89 -3 89 15 L 89 85 C 89 103 1 103 1 85 Z'),
    ...list(3, (i) => line(`M 1 ${15 + i * 23} C 1 ${33 + i * 23} 89 ${33 + i * 23} 89 ${15 + i * 23}`)),
  );
  add(
    'chip',
    '芯片',
    '中央处理器 显卡 算力 cpu gpu processor chip',
    102,
    102,
    box(13, 13, 76, 76, 5),
    box(24, 24, 54, 54, 3, tint),
    line(
      list(6, (i) => {
        const p = 21 + i * 12;
        return `M ${p} 2 L ${p} 13 M ${p} 89 L ${p} 100 M 2 ${p} L 13 ${p} M 89 ${p} L 100 ${p}`;
      }).join(' '),
      3,
    ),
  );
  add(
    'drive',
    '硬盘',
    '存储设备 磁盘 disk hdd storage drive',
    104,
    78,
    shape('M 1 51 L 18 1 L 86 1 L 103 51 L 103 77 L 1 77 Z'),
    box(1, 51, 102, 26, 4, tint),
    dot(88, 64, 4),
    line('M 10 64 L 56 64', 3),
  );
  add(
    'switch',
    '交换机',
    '路由 网络设备 ethernet switch',
    134,
    50,
    box(1, 1, 132, 48, 6),
    ...list(6, (i) => box(9 + i * 17, 18, 11, 14, 1, white)),
    dot(119, 19, 3),
    dot(119, 31, 3),
  );
  add(
    'router',
    '路由器',
    '网关 网络设备 数据通信 gateway router',
    112,
    78,
    shape('M 1 27 C 1 -7 111 -7 111 27 L 111 51 C 111 85 1 85 1 51 Z'),
    line('M 1 27 C 1 61 111 61 111 27'),
    line(
      'M 25 14 L 87 40 M 25 40 L 87 14 M 36 13 L 25 14 L 28 21 M 75 41 L 87 40 L 83 33 M 28 33 L 25 40 L 36 41 M 75 13 L 87 14 L 83 21',
      2.6,
    ),
  );
  add(
    'wifi',
    '无线网络',
    '无线信号 无线网 wifi wlan',
    102,
    78,
    ...[0, 1, 2].map((i) =>
      line(`M ${3 + i * 13} ${25 + i * 13} Q 51 ${-16 + i * 24} ${99 - i * 13} ${25 + i * 13}`, 6),
    ),
    dot(51, 68, 8),
  );
  add(
    'internet',
    '互联网',
    '环球 网络 地球 经纬线 global globe www web',
    94,
    94,
    oval(47, 47, 46),
    oval(47, 47, 21, 46, 'none'),
    line('M 1 47 L 93 47 M 47 1 L 47 93 M 8 22 L 86 22 M 8 72 L 86 72'),
  );
  add(
    'firewall',
    '防火墙',
    '墙 安全 网络安全 wall firewall',
    118,
    86,
    box(1, 1, 116, 84),
    ...list(4, (i) =>
      line(
        list(
          2 + (i % 2),
          (j) =>
            `M ${39 + 39 * j - 20 * (i % 2)} ${1 + 21 * i} L ${39 + 39 * j - 20 * (i % 2)} ${22 + 21 * i}`,
        ).join(' '),
      ),
    ),
    line('M 1 22 L 117 22 M 1 43 L 117 43 M 1 64 L 117 64'),
  );
  add(
    'shield',
    '安全防护',
    '保护 盾牌 认证 安全 security protect shield',
    88,
    102,
    shape('M 44 1 Q 62 15 87 17 L 87 46 Q 85 82 44 101 Q 3 82 1 46 L 1 17 Q 26 15 44 1 Z'),
    line('M 21 48 L 39 66 L 69 32', 6),
  );
  add(
    'lock',
    '锁',
    '安全 密码 权限 保护 security password',
    80,
    98,
    shape('M 13 45 L 13 28 C 13 -8 67 -8 67 28 L 67 45 L 58 45 L 58 28 C 58 5 22 5 22 28 L 22 45 Z', tint),
    box(1, 40, 78, 57, 7),
    dot(40, 63, 8),
    line('M 40 67 L 40 82', 6),
  );
  add(
    'user',
    '用户',
    '人物 人员 个体 头像 账户 person profile account',
    88,
    96,
    oval(44, 24, 23),
    shape('M 1 95 Q 1 54 44 54 Q 87 54 87 95 Z'),
  );
  add(
    'users',
    '用户组',
    '群体 团队 组织 团体 people team group',
    132,
    94,
    ...[27, 105].flatMap((x) => [
      oval(x, 34, 15, 15, tint),
      shape(`M ${x - 26} 79 Q ${x - 26} 54 ${x} 54 Q ${x + 26} 54 ${x + 26} 79 Z`, tint),
    ]),
    oval(66, 24, 23),
    shape('M 24 93 Q 24 53 66 53 Q 108 53 108 93 Z'),
  );
  add(
    'mail',
    '邮件',
    '消息 通知 信封 email post envelope',
    114,
    76,
    box(1, 1, 112, 74, 5),
    line('M 3 3 L 57 47 L 111 3 M 3 73 L 45 37 M 111 73 L 69 37'),
  );
  add(
    'browser',
    '浏览器',
    '网页 网站 窗口 UI web page',
    128,
    92,
    box(1, 1, 126, 90, 6, white),
    line('M 1 21 L 127 21'),
    dot(11, 11),
    dot(21, 11),
    dot(31, 11),
    box(42, 6, 77, 10, 4),
  );
  add(
    'folder',
    '文件夹',
    '文件系统 目录 文件夹 资料夹 directory folder',
    116,
    90,
    shape('M 1 89 L 1 1 L 39 1 L 54 15 L 115 15 L 115 89 Z', tint),
    box(1, 24, 114, 65, 5),
  );
  add(
    'network',
    '网络节点',
    '拓扑图 节点 分布式 拓扑 topology nodes distributed',
    120,
    96,
    line(
      'M 13 32 L 60 12 L 107 32 L 94 83 L 26 83 Z M 13 32 L 60 50 L 60 12 M 107 32 L 60 50 L 94 83 M 26 83 L 60 50',
    ),
    ...[
      [13, 32],
      [60, 12],
      [107, 32],
      [94, 83],
      [26, 83],
    ].map(([x, y]) => oval(x, y, 11)),
    oval(60, 50, 13, 13, tint),
  );

  family('科研', '神经网络');
  const denseLayer = (x, count) => list(count, (i) => [x, 52 + (i - (count - 1) / 2) * 21]);
  const denseLayers = [denseLayer(10, 3), denseLayer(65, 5), denseLayer(120, 2)];
  const denseEdges = (a, b) =>
    line(a.flatMap(([x, y]) => b.map(([u, v]) => `M ${x} ${y} L ${u} ${v}`)).join(' '), 1.2, '#7398C3');
  add(
    'dense',
    '全连接层',
    '神经网络 机器学习 全连接层 深度学习 全连接网络 神经元 多层感知机 MLP FC dense layer neural network',
    130,
    104,
    ...denseLayers.slice(1).map((l, i) => denseEdges(denseLayers[i], l)),
    ...denseLayers.flatMap((l, i) => l.map(([x, y]) => oval(x, y, 8, 8, [pale, tint, accent][i]))),
  );
  add(
    'neuron',
    '神经元',
    '神经网络 感知机 加权求和 激活 neuron perceptron',
    134,
    96,
    line('M 6 6 L 72 48 L 6 90 M 6 48 L 130 48'),
    dot(6, 6, 5),
    dot(6, 48, 5),
    dot(6, 90, 5),
    oval(72, 48, 26),
    line('M 83 34 L 61 34 L 74 48 L 61 62 L 83 62', 3),
    solid('M 132 48 L 118 40 L 118 56 Z'),
  );
  add(
    'conv-stack',
    '卷积特征图',
    '矩阵 神经网络 卷积层 特征叠片 通道 CNN convolution feature map',
    110,
    100,
    ...list(4, (i) => box(31 - 10 * i, 1 + 8 * i, 78, 74, 0, i < 3 ? tint : pale)),
    line(
      list(
        4,
        (i) =>
          `M ${16.6 + 15.6 * i} 25 L ${16.6 + 15.6 * i} 99 M 1 ${39.8 + 14.8 * i} L 79 ${39.8 + 14.8 * i}`,
      ).join(' '),
      1.1,
    ),
    box(16.6, 39.8, 31.2, 29.6, 0, tint),
  );
  add(
    'convolution',
    '卷积操作',
    '神经网络 卷积核 滤波器 窗口 kernel CNN convolution',
    160,
    90,
    box(1, 1, 88, 88),
    line(
      list(7, (i) => `M ${12 + 11 * i} 1 L ${12 + 11 * i} 89 M 1 ${12 + 11 * i} L 89 ${12 + 11 * i}`).join(
        ' ',
      ),
      1.1,
    ),
    box(45, 23, 33, 33, 0, tint),
    box(111, 21, 48, 48),
    line(
      list(
        3,
        (i) => `M ${123 + 12 * i} 21 L ${123 + 12 * i} 69 M 111 ${33 + 12 * i} L 159 ${33 + 12 * i}`,
      ).join(' '),
      1.1,
    ),
    line('M 45 23 L 123 33 M 45 56 L 123 45 M 78 56 L 135 45 M 78 23 L 135 33', 1.3),
    box(123, 33, 12, 12, 0, accent),
  );
  add(
    'tensor',
    '三维张量',
    '数据立方体 数据块 张量 矩阵 3d tensor volume',
    102,
    92,
    shape('M 1 19 L 31 1 L 101 1 L 101 73 L 71 91 L 1 91 Z'),
    shape('M 71 19 L 101 1 L 101 73 L 71 91 Z', tint),
    line(
      'M 1 19 L 71 19 M 11 13 L 81 13 L 81 85 M 21 7 L 91 7 L 91 79 M 101 25 L 71 43 L 1 43 M 101 49 L 71 67 L 1 67 M 24 91 L 24 19 L 54 1 M 48 91 L 48 19 L 78 1',
    ),
  );
  add(
    'vector',
    '列向量',
    '数组 矩阵 单列特征 vector embedding',
    26,
    122,
    ...list(6, (i) => box(1, 1 + i * 20, 24, 20, 0, [tint, pale, accent, tint, pale, tint][i])),
  );
  add(
    'tokens',
    '嵌入序列',
    '词元 向量 序列 嵌入 token embedding',
    166,
    26,
    ...list(6, (i) => box(1 + i * 28, 1, 24, 24, 3, [pale, tint, pale, tint, accent, tint][i])),
  );
  add(
    'sequence',
    '单向时序层',
    '神经网络 循环神经网络 单向 序列 长短期记忆 recurrent RNN LSTM GRU SSM',
    178,
    90,
    ...list(4, (i) => {
      const x = 21 + 45 * i;
      return [
        line(`M ${x} 89 L ${x} 1`),
        solid(`M ${x} 1 L ${x - 5} 12 L ${x + 5} 12 Z`),
        box(x - 18, 27, 36, 36, 6),
      ];
    }).flat(),
    ...list(3, (i) => solid(`M ${39 + 45 * i} 41 L ${48 + 45 * i} 45 L ${39 + 45 * i} 49 Z`)),
  );
  add(
    'bidirectional',
    '双向时序层',
    '双向循环神经网络 双向序列 bidirectional RNN SSM LSTM',
    172,
    84,
    ...list(4, (i) => line(`M ${20 + i * 44} 15 L ${20 + i * 44} 70`)),
    ...list(4, (i) => [box(1 + i * 44, 1, 38, 28, 4), box(1 + i * 44, 55, 38, 28, 4, tint)]).flat(),
    ...list(3, (i) =>
      solid(
        `M ${39 + 44 * i} 10 L ${45 + 44 * i} 15 L ${39 + 44 * i} 20 Z M ${45 + 44 * i} 64 L ${39 + 44 * i} 69 L ${45 + 44 * i} 74 Z`,
      ),
    ),
  );
  add(
    'recurrent',
    '循环单元',
    '神经网络 时间序列 循环 反馈 recurrent RNN LSTM',
    112,
    98,
    box(1, 46, 110, 51, 6),
    line('M 84 46 L 84 18 Q 84 1 67 1 L 45 1 Q 28 1 28 18 L 28 41'),
    solid('M 28 46 L 21 31 L 35 31 Z'),
  );
  add(
    'residual',
    '残差连接',
    '跳跃连接 捷径连接 神经网络 residual skip connection ResNet',
    164,
    78,
    line('M 1 55 L 163 55 M 13 55 L 13 2 L 132 2 L 132 36'),
    dot(13, 55, 4),
    box(32, 33, 64, 44, 6),
    oval(132, 55, 17),
    line('M 123 55 L 141 55 M 132 46 L 132 64', 2.5),
    solid('M 163 55 L 153 50 L 153 60 Z'),
  );
  add(
    'pooling',
    '池化层',
    '神经网络 下采样 最大池化 降维 pooling downsampling',
    108,
    92,
    shape('M 1 1 L 107 25 L 107 67 L 1 91 Z'),
    line('M 1 31 L 107 39 M 1 61 L 107 53 M 27 7 L 27 85 M 54 13 L 54 79 M 81 19 L 81 73'),
  );
  add(
    'autoencoder',
    '自编码器',
    '编码器 解码器 潜变量 网络 瓶颈 encoder decoder autoencoder',
    144,
    96,
    shape('M 1 1 L 55 30 L 55 66 L 1 95 Z'),
    box(62, 30, 20, 36, 0, accent),
    shape('M 89 30 L 143 1 L 143 95 L 89 66 Z', tint),
  );
  add(
    'concat',
    '特征拼接',
    '拼接 节点 融合 concatenate concat',
    104,
    84,
    box(1, 1, 36, 24),
    box(1, 59, 36, 24, 0, tint),
    line('M 37 13 L 51 13 L 51 71 L 37 71 M 51 42 L 64 42'),
    box(65, 18, 38, 24),
    box(65, 42, 38, 24, 0, tint),
  );
  add(
    'attention',
    '注意力矩阵',
    '掩码 自注意力 变换器 矩阵 Transformer attention mask',
    96,
    96,
    ...list(6, (i) =>
      list(i + 1, (j) =>
        box(1 + 16 * j, 1 + 16 * i, 14, 14, 1, i === j ? accent : i - j === 1 ? tint : pale),
      ),
    ).flat(),
  );
  add(
    'activation-relu',
    '整流函数',
    '激活函数 深度学习 ReLU',
    90,
    72,
    line('M 1 62 L 89 62 M 37 1 L 37 71', 1.4, 'ink'),
    line('M 2 62 L 37 62 L 87 3', 3.6),
  );
  add(
    'activation-sigmoid',
    'S 型函数',
    '激活函数 逻辑函数 sigmoid logistic',
    110,
    70,
    line('M 1 35 L 109 35 M 55 1 L 55 69', 1.4, 'ink'),
    line('M 2 67 C 88 67 22 3 108 3', 3.6),
  );
  family('科研', '实验与测量');
  add(
    'sine',
    '正弦波',
    '周期 信号 波形示意 三角函数 sine signal wave',
    160,
    64,
    line('M 1 32 L 159 32', 1.2, 'ink'),
    line('M 2 32 Q 21 -28 41 32 Q 61 92 81 32 Q 101 -28 121 32 Q 140 92 158 32', 2.6),
  );
  add(
    'pulse',
    '方波',
    '脉冲 信号波形示意 周期 square wave pulse',
    160,
    64,
    line('M 2 62 L 21 62 L 21 2 L 61 2 L 61 62 L 101 62 L 101 2 L 141 2 L 141 62 L 158 62', 2.6),
  );
  add(
    'triangle-wave',
    '三角波',
    '锯齿波 波形示意 信号 triangle wave',
    160,
    64,
    line('M 2 32 L 21 2 L 60 62 L 100 2 L 139 62 L 158 32', 2.6),
  );
  add(
    'spectrum',
    '频谱示意',
    '频域 频率 信号 spectrum frequency FFT',
    120,
    80,
    axes,
    line(
      [7, 11, 18, 14, 9, 19, 52, 70, 42, 21, 18, 32, 44, 29, 8, 18, 34, 18, 7]
        .map((v, i) => `M ${9 + 6 * i} 77 L ${9 + 6 * i} ${77 - v}`)
        .join(' '),
      3.2,
    ),
  );
  add(
    'axis',
    '坐标轴',
    '二维 直角坐标系 xy coordinates axis',
    126,
    90,
    line('M 10 89 L 10 7 M 1 80 L 119 80'),
    solid('M 10 1 L 4 15 L 16 15 Z M 125 80 L 111 74 L 111 86 Z'),
  );
  add(
    'axis-xyz',
    '三维坐标轴',
    '直角坐标系 xyz 3d coordinates axis',
    112,
    108,
    line('M 4 104 L 41 68 L 106 68 M 41 68 L 41 7'),
    solid('M 41 1 L 35 15 L 47 15 Z M 111 68 L 97 62 L 97 74 Z M 1 107 L 17 101 L 8 92 Z'),
  );
  add(
    'flask',
    '锥形瓶',
    '实验室 化学 烧瓶 试剂 chemistry flask',
    96,
    108,
    shape(
      'M 29 1 L 67 1 L 67 9 L 61 9 L 61 39 L 93 95 Q 98 107 86 107 L 10 107 Q -2 107 3 95 L 35 39 L 35 9 L 29 9 Z',
      white,
    ),
    shape('M 28 63 Q 38 55 48 63 Q 58 71 68 63 L 88 99 L 8 99 Z', tint),
    dot(48, 82, 5),
    dot(56, 47, 3),
  );
  add(
    'tube-lab',
    '试管',
    '实验室 化学 试剂 tube test lab',
    46,
    122,
    shape('M 1 1 L 45 1 L 45 9 L 40 9 L 40 98 C 40 128 6 128 6 98 L 6 9 L 1 9 Z', white),
    shape('M 11 53 Q 17 47 23 53 Q 29 59 35 53 L 35 98 C 35 121 11 121 11 98 Z', tint),
    line('M 6 22 L 19 22 M 6 33 L 15 33 M 6 44 L 19 44'),
  );
  add(
    'thermometer',
    '温度计',
    '测量 温度 气温 thermometer temperature',
    46,
    126,
    shape('M 12 84 L 12 12 C 12 -2 34 -2 34 12 L 34 84 C 53 96 46 125 23 125 C 0 125 -7 96 12 84 Z'),
    line('M 23 44 L 23 106', 7),
    dot(23, 103, 13),
  );
  add(
    'atom',
    '原子',
    '物理 电子 原子核 轨道 physics atom',
    108,
    100,
    ...[0, 1, 2].map((i) =>
      line(
        poly(
          list(73, (j) => {
            const a = (j * Math.PI) / 36,
              b = (i * Math.PI) / 3,
              x = 52 * Math.cos(a),
              y = 19 * Math.sin(a);
            return [54 + x * Math.cos(b) - y * Math.sin(b), 50 + x * Math.sin(b) + y * Math.cos(b)];
          }),
        ),
        2,
      ),
    ),
    dot(54, 50, 8),
    dot(28, 95, 4),
    dot(80, 5, 4),
    dot(104, 50, 4),
  );
  add(
    'molecule',
    '分子结构',
    '化学 键 原子 球棍 molecule chemistry',
    118,
    98,
    line('M 16 22 L 56 47 L 102 17 M 56 47 L 89 82 M 56 47 L 17 82', 5),
    oval(56, 47, 19, 19, tint),
    oval(16, 22, 14),
    oval(102, 17, 15),
    oval(89, 82, 13),
    oval(17, 82, 11),
  );
  add(
    'dna',
    'DNA 双螺旋',
    '遗传 基因 核酸 生物学 helix DNA RNA',
    68,
    132,
    line(
      list(12, (i) => {
        const y = 5 + 11 * i,
          dx = fmt(29 * Math.cos((Math.PI * (y - 1)) / 65));
        return `M ${fmt(34 - dx)} ${y} L ${fmt(34 + dx)} ${y}`;
      }).join(' '),
      2,
      '#7298C5',
    ),
    line('M 5 3 C 5 33 63 33 63 66 C 63 98 5 98 5 129', 5),
    line('M 63 3 C 63 33 5 33 5 66 C 5 98 63 98 63 129', 5, '#267F76'),
  );

  family('数学', '运算符号');
  const ops = [
    ['plus', '加号', '加法 加 sum add', 'M 8 32 L 56 32 M 32 8 L 32 56'],
    ['minus', '减号', '减法 减 subtract', 'M 8 32 L 56 32'],
    ['times', '乘号', '乘法 乘 multiply product', 'M 12 12 L 52 52 M 12 52 L 52 12'],
    ['divide', '除号', '除法 除 division', 'M 8 32 L 56 32', dot(32, 13, 5), dot(32, 51, 5)],
    ['equal', '等号', '相等 等于 equals', 'M 8 21 L 56 21 M 8 43 L 56 43'],
    ['not-equal', '不等号', '不等于 unequal', 'M 8 21 L 56 21 M 8 43 L 56 43 M 44 5 L 20 59'],
    [
      'approx',
      '约等号',
      '近似等于 约等于 approximate',
      'M 6 25 C 19 4 43 39 58 18 M 6 46 C 19 25 43 60 58 39',
    ],
    ['plus-minus', '正负号', '加减 误差 plus minus', 'M 8 24 L 56 24 M 32 4 L 32 44 M 8 55 L 56 55'],
    ['square-root', '根号', '平方根 开方 sqrt radical', 'M 3 29 L 12 29 L 24 57 L 39 8 L 61 8'],
    ['sum', '求和', '累加 西格玛 sigma summation', 'M 53 16 L 53 6 L 11 6 L 34 32 L 11 58 L 53 58 L 53 48'],
    ['product', '连乘', '乘积 求积 pi product', 'M 4 7 L 60 7 M 17 7 L 17 60 M 47 7 L 47 60'],
    ['integral', '积分', '微积分 integral calculus', 'M 49 8 C 23 -9 41 73 15 56'],
    [
      'infinity',
      '无穷大',
      '无限 循环 无穷 infinity',
      'M 32 32 C 43 14 59 13 59 32 C 59 51 43 50 32 32 C 21 14 5 13 5 32 C 5 51 21 50 32 32 Z',
    ],
    ['union', '并集', '集合 合并 union set', 'M 9 6 L 9 36 C 9 65 55 65 55 36 L 55 6'],
    ['intersection', '交集', '集合 相交 intersection set', 'M 9 58 L 9 28 C 9 -1 55 -1 55 28 L 55 58'],
    [
      'element',
      '属于',
      '集合 membership member element of',
      'M 56 9 L 31 9 C 1 9 1 55 31 55 L 56 55 M 9 32 L 51 32',
    ],
    ['therefore', '所以', '推导 因此 therefore', null, dot(32, 12, 5), dot(11, 48, 5), dot(53, 48, 5)],
    [
      'oplus',
      '逐元素相加',
      '加法 节点 运算 加号 plus add elementwise tensor',
      'M 15 32 L 49 32 M 32 15 L 32 49',
    ],
    [
      'otimes',
      '逐元素相乘',
      '乘法 节点 运算 乘号 times multiply elementwise tensor',
      'M 20 20 L 44 44 M 20 44 L 44 20',
    ],
    ['odot', '点乘', '内积 运算 dot product', null, dot(32, 32, 6)],
    ['concatenate', '连接运算', '拼接 合并 concat concatenate', 'M 46 22 C 29 0 5 37 27 47 Q 38 52 46 42'],
  ];
  for (const [id, label, tags, d, ...marks] of ops) {
    const circled = ['oplus', 'otimes', 'odot', 'concatenate'].includes(id);
    const parts = circled ? [oval(32, 32, 31)] : [];
    if (d) parts.push(line(d, circled ? 3.6 : 5));
    add(id, label, tags, 64, 64, ...parts, ...marks);
  }
  family('科研', '电路符号');
  add(
    'resistor',
    '电阻',
    '电路 元件 电阻器 resistor circuit',
    118,
    32,
    line('M 1 16 L 18 16 L 25 2 L 38 30 L 52 2 L 66 30 L 80 2 L 93 30 L 100 16 L 117 16', 2),
  );
  add(
    'capacitor',
    '电容',
    '电路 元件 电容器 capacitor circuit',
    110,
    56,
    line('M 1 28 L 47 28 M 63 28 L 109 28 M 47 1 L 47 55 M 63 1 L 63 55', 2),
  );
  add(
    'inductor',
    '电感',
    '电路 元件 线圈 coil circuit',
    136,
    32,
    line(
      'M 1 30 L 16 30 ' +
        list(4, (i) => `C ${16 + 26 * i} -8 ${42 + 26 * i} -8 ${42 + 26 * i} 30`).join(' ') +
        ' L 135 30',
      2,
    ),
  );
  add(
    'diode',
    '二极管',
    '电路 元件 单向 导通 diode circuit',
    110,
    60,
    line('M 1 30 L 109 30 M 75 1 L 75 59', 2),
    shape('M 35 2 L 75 30 L 35 58 Z'),
  );
  add(
    'battery',
    '电池',
    '电源 直流 电路 正负 battery power circuit',
    120,
    72,
    line('M 1 36 L 33 36 M 87 36 L 119 36 M 33 1 L 33 71 M 69 1 L 69 71', 2),
    line('M 51 17 L 51 55 M 87 17 L 87 55', 5),
  );
  add(
    'ground',
    '接地',
    '地线 电路 元件 ground earth',
    70,
    72,
    line('M 35 2 L 35 41 M 2 41 L 68 41 M 12 55 L 58 55 M 24 69 L 46 69', 3),
  );
  add(
    'switch-open',
    '断开开关',
    '电路 元件 开关 switch circuit',
    114,
    46,
    line('M 1 39 L 30 39 L 80 2 M 84 39 L 113 39', 2),
    oval(30, 39, 6),
    oval(84, 39, 6),
  );
  add(
    'lamp',
    '灯泡',
    '电路 电灯 照明 bulb light circuit',
    114,
    62,
    line('M 1 31 L 113 31', 2),
    oval(57, 31, 30),
    line('M 36 10 L 78 52 M 36 52 L 78 10', 2),
  );
  add(
    'opamp',
    '运算放大器',
    '电路 元件 运放 amplifier',
    120,
    90,
    line('M 1 22 L 26 22 M 1 68 L 26 68 M 95 45 L 119 45', 2),
    shape('M 26 1 L 95 45 L 26 89 Z'),
    line('M 33 22 L 46 22 M 33 68 L 46 68 M 39.5 61 L 39.5 75', 2),
  );
  const gates = line('M 1 19 L 39 19 M 1 55 L 39 55 M 87 37 L 121 37', 2);
  const gateOr = shape('M 16 1 Q 78 1 99 37 Q 78 73 16 73 Q 42 37 16 1 Z');
  add(
    'and',
    '与门',
    '数字电路 逻辑门 logic gate and',
    122,
    74,
    gates,
    shape('M 23 1 L 63 1 C 111 1 111 73 63 73 L 23 73 Z'),
  );
  add('or', '或门', '数字电路 逻辑门 logic gate or', 122, 74, gates, gateOr);
  add('xor', '异或门', '数字电路 逻辑门 logic gate xor', 122, 74, gates, gateOr, line('M 7 1 Q 33 37 7 73'));
  add(
    'not',
    '非门',
    '数字电路 逻辑门 反相器 logic gate not inverter',
    122,
    74,
    line('M 1 37 L 121 37', 2),
    shape('M 22 1 L 84 37 L 22 73 Z'),
    oval(91, 37, 7),
  );

  // Common shapes are shown first regardless of the active family.
  const pinned = [
    'diamond',
    'round-rect',
    'pill',
    'circle',
    'triangle',
    'parallelogram',
    'hexagon',
    'cylinder',
    'document',
    'cloud',
    'cube',
    'arrow-right',
    'arrow-double',
    'speech',
    'star',
    'folded-page',
    'pointer-right',
    'brackets',
    'table',
    'tree',
  ];
  const order = new Map(pinned.map((slug, index) => [slug, index]));
  rows.sort((a, b) => (order.get(a[0]) ?? pinned.length) - (order.get(b[0]) ?? pinned.length));
  return rows;
})();
