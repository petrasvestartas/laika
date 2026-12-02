# New Visual Class - Python Template

## Class Structure (`laika_py/src/laika_py/name.py`)

```python
from __future__ import annotations

import uuid

from .color import Color
from .xform import Xform


class Name:
    def __init__(self, x: float = 0.0, y: float = 0.0, z: float = 0.0) -> None:
        self._guid: str = ""
        self.name = "my_name"
        self._x = float(x)
        self._y = float(y)
        self._z = float(z)
        self.width = 1.0
        self.pointcolor = Color.black()
        self.is_visible = True
        self.is_locked = False

    @property
    def guid(self) -> str:
        if not self._guid:
            self._guid = str(uuid.uuid4())
        return self._guid

    @guid.setter
    def guid(self, value: str) -> None:
        self._guid = value

    def duplicate(self) -> Name:
        copy = Name(self._x, self._y, self._z)
        copy.name = self.name
        copy.width = self.width
        copy.pointcolor = self.pointcolor.duplicate()
        copy.is_visible = self.is_visible
        copy.is_locked = self.is_locked
        return copy

    def transform(self, xform: Xform) -> None:
        nx = xform[0] * self._x + xform[4] * self._y + xform[8] * self._z + xform[12]
        ny = xform[1] * self._x + xform[5] * self._y + xform[9] * self._z + xform[13]
        nz = xform[2] * self._x + xform[6] * self._y + xform[10] * self._z + xform[14]
        self._x = nx
        self._y = ny
        self._z = nz

    def transformed(self, xform: Xform) -> Name:
        result = self.duplicate()
        result.transform(xform)
        return result
```

## Transformation Test (`laika_py/src/laika_py/name_test.py`)

```python
@MINI_TEST("Name", "Transformation")
def test_name_transformation():
    from laika_py import Name
    from laika_py import Xform

    obj = Name(1.0, 2.0, 3.0)
    xf = Xform.translation(10.0, 0.0, 0.0)

    moved = obj.transformed(xf)
    obj.transform(xf)

    MINI_CHECK(moved[0] == 11.0)
    MINI_CHECK(obj[0] == 11.0)
```
