"""Check the specification's v1 change fixtures and the rejection contract."""
import json
from pathlib import Path
from jsonschema import Draft202012Validator

root = Path(__file__).resolve().parents[2]
spec = (root / "科研绘图软件开发说明书.md").read_text(encoding="utf-8")


def schema(name):
    path = root / "packages" / "contracts" / (name + ".schema.json")
    body = json.loads(path.read_bytes())
    Draft202012Validator.check_schema(body)
    return Draft202012Validator(body)


change, error = schema("change"), schema("error")
for fixture in ("change", "branch-preview", "redraw", "structure"):
    request = json.loads((root / "resources/examples" / (fixture + ".json")).read_bytes())
    change.validate(request)
    assert not change.is_valid(dict(request, ops=[]))
    assert not change.is_valid(dict(request, unknownField=0))
    assert not change.is_valid(dict(request, ops=[{"op": "unsupported"}]))
    assert not change.is_valid(dict(request, baseRevision=-1))

sample = json.loads(spec.split("另一条过期请求的预期返回", 1)[1].split("\x60\x60\x60json", 1)[1].split("\x60\x60\x60", 1)[0])
error.validate(sample)
assert not error.is_valid(dict(sample, committed=True))
assert not error.is_valid(dict(sample, status="committed"))
assert not error.is_valid(dict(sample, code=""))
print("protocol: 4 valid fixtures accepted, 19 invalid requests and receipts rejected")
