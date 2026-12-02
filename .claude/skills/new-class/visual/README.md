# New Visual Class

Use this for displayable geometry classes (`Point`, `Line`, `Plane`, `Polyline`, `NurbsCurve`, `NurbsSurface`, `Mesh`, `BRep`).

## Visual Fields & Transform Contract

| Field | Type | Default |
|-------|------|---------|
| `width` | `double` / `f64` / `float` | `1.0` |
| `pointcolor` / `linecolor` / `objectcolor` | `Color` | `Color::black()` / `Color::white()` |
| `is_visible` | `bool` | `true` |
| `is_locked` | `bool` | `false` |

Note: Local placement `Xform`s live centrally on `Session` (`Session.xforms`), NOT as a field on individual geometry structs. Geometry classes implement:
- `transform(xform)` — transform coordinates in place by `xform`
- `transformed(xform)` — return a transformed duplicate with a fresh GUID

## Templates

- `cpp.md`, `py.md`, `rust.md`
