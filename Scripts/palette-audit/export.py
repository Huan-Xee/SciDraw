"""Offline, developer-only palette census. No upstream scripts are bundled in SciDraw."""
import argparse
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
TOOLS = HERE.parents[1] / 'tools/scidraw-dev/Cargo.toml'
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent))
from diagram_source import Archive, WEB

# Run only locally installed, audited web assets. Never run the Electron entry point.
DIGESTS = {
    'js/app.min.js': '26616c4b551e83d7107b5d7c212b790227fa842d68869e1b85cf97bfe53ceed7',
    'js/stencils.min.js': '989d72d18bbf02e61c74937d7f51f048d198bb559c3ede4ae66c08e52544b983',
    'js/shapes-14-6-5.min.js': '40be90919b66b0cce524989d33a5d37349e13ef5d84100977eb24285dde36091',
    'resources/dia.txt': '9a23eed2b71c81af2c60df523c3896622f026ee928eac52e8ef8b0e789b5af2e',
    'styles/default.xml': 'e5767817bbbd86639f6db53d753fc9793f5993f892f738bedc35b896b2688ea6',
}


def prepare(page):
    archive = Archive()
    if json.loads(archive.read('package.json'))['version'] != '32.7.4':
        raise SystemExit('需要本机 draw.io 32.7.4')
    assets = {}
    for name, digest in DIGESTS.items():
        raw = archive.read(WEB + name)
        if sha256(raw).hexdigest() != digest:
            raise SystemExit(f'本机资源校验失败 {name}')
        if name.endswith('.js'):
            (page / Path(name).name).write_bytes(raw)
        assets[name] = raw.decode('utf8')
    paths = re.findall(r"f\['([^']+\.xml)'\]", assets['js/stencils.min.js'])
    if len(paths) != 204:
        raise SystemExit('本机图形包数量不符')
    (page / 'metadata.js').write_text(
        'mxResources.parse(' + json.dumps(assets['resources/dia.txt']) + ');\n'
        'const sheet=' + json.dumps(assets['styles/default.xml']) + ';\n'
        'const bundles=' + json.dumps(paths) + ';\n', encoding='utf8')
    for name in ('audit.html', 'prelude.js', 'audit.js'):
        shutil.copyfile(HERE / name, page / name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('output', nargs='?', type=Path, help='Output directory under /private/tmp')
    args = parser.parse_args()
    root = Path('/private/tmp')
    output = args.output.resolve() if args.output else Path(tempfile.mkdtemp(dir=root, prefix='scidraw-audit-'))
    if root not in output.parents:
        parser.error('请指定 /private/tmp 下的独立输出目录')
    output.mkdir(mode=0o700, parents=True, exist_ok=True)
    filenames = ('entries.json', 'rendered.json')
    if any((output / f).exists() or (output / f).is_symlink() for f in filenames):
        parser.error('输出文件已存在，请指定新目录')
    with tempfile.TemporaryDirectory(dir=output) as folder:
        work = Path(folder)
        page = work / 'page'
        page.mkdir()
        prepare(page)
        subprocess.run(['cargo', 'build', '--offline', '--locked', '--bin', 'palette-host',
                        '--manifest-path', str(TOOLS), '--target-dir', str(work / 'build')],
                       check=True)
        subprocess.run([str(work / 'build/debug/palette-host')], cwd=work, check=True, timeout=200)
        data, svgs = [json.loads((work / f).read_bytes()) for f in filenames]
        if (len(data['palettes']) != 504 or len(data['rows']) != 13989
                or data['errors'] or len(svgs) != len(data['rows'])
                or not all(s and s.startswith('<svg ') for s in svgs)):
            raise SystemExit('组件数量或 SVG 导出校验失败')
        for f in filenames:
            # The workspace is on the same filesystem. Link without replacing
            # an existing file even if it appeared after the check above.
            os.link(work / f, output / f)
    print(f"已导出 {len(data['palettes'])} 个面板，{len(svgs)} 个条目，目录 {output}")


if __name__ == '__main__':
    main()
