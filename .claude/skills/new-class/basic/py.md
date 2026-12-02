# New Basic Class - Python Template

## Implementation (`laika_py/src/laika_py/name.py`)

```python
from __future__ import annotations

import json
import math
import uuid
from typing import Any


class Name:
    def __init__(self, x: float = 0.0, y: float = 0.0, z: float = 0.0) -> None:
        self._guid: str = ""
        self.name = "my_name"
        self._x = float(x)
        self._y = float(y)
        self._z = float(z)

    @property
    def guid(self) -> str:
        if not self._guid:
            self._guid = str(uuid.uuid4())
        return self._guid

    @guid.setter
    def guid(self, value: str) -> None:
        self._guid = value

    def __getitem__(self, i: int) -> float:
        if i == 0:
            return self._x
        if i == 1:
            return self._y
        if i == 2:
            return self._z
        raise IndexError("Index out of bounds")

    def __setitem__(self, i: int, value: float) -> None:
        if i == 0:
            self._x = float(value)
        elif i == 1:
            self._y = float(value)
        elif i == 2:
            self._z = float(value)
        else:
            raise IndexError("Index out of bounds")

    def __eq__(self, other: object) -> bool:
        if not isinstance(other, Name):
            return False
        return self._x == other._x and self._y == other._y and self._z == other._z

    def is_valid(self) -> bool:
        return math.isfinite(self._x) and math.isfinite(self._y) and math.isfinite(self._z)

    def duplicate(self) -> Name:
        copy = Name(self._x, self._y, self._z)
        copy.name = self.name
        return copy

    def __jsondump__(self) -> dict[str, Any]:
        return {
            "guid": self.guid,
            "name": self.name,
            "type": "Name",
            "x": self._x,
            "y": self._y,
            "z": self._z,
        }

    @staticmethod
    def __jsonload__(data: dict[str, Any]) -> Name:
        obj = Name(data["x"], data["y"], data["z"])
        obj.guid = data.get("guid", "")
        obj.name = data.get("name", "my_name")
        return obj

    def file_json_dumps(self) -> str:
        return json.dumps(self.__jsondump__(), indent=2)

    @staticmethod
    def file_json_loads(raw: str) -> Name:
        return Name.__jsonload__(json.loads(raw))

    def file_json_dump(self, filename: str) -> None:
        with open(filename, "w", encoding="utf-8") as f:
            f.write(self.file_json_dumps())

    @staticmethod
    def file_json_load(filename: str) -> Name:
        with open(filename, encoding="utf-8") as f:
            return Name.file_json_loads(f.read())
```

## Package Registration (`laika_py/src/laika_py/__init__.py`)

```python
from .name import Name
```
