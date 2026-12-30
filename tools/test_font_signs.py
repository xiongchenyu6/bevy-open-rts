"""Every Chinese sign in the game has to be in its typeface: otherwise the player sees a box."""
from pathlib import Path
import struct
import unittest

ROOT = Path(__file__).resolve().parent.parent
FIRST_CHINESE = 0x2E80


def signs_of(font: bytes) -> set[int]:
    """The code points for which a TrueType font has a picture."""
    tables = {}
    for i in range(struct.unpack_from(">H", font, 4)[0]):
        name, _, start, _ = struct.unpack_from(">4sIII", font, 12 + 16 * i)
        tables[name] = start
    cmap = tables[b"cmap"]
    signs = set()
    for i in range(struct.unpack_from(">H", font, cmap + 2)[0]):
        at = cmap + struct.unpack_from(">HHI", font, cmap + 4 + 8 * i)[2]
        kind = struct.unpack_from(">H", font, at)[0]
        if kind == 4:
            count = struct.unpack_from(">H", font, at + 6)[0] // 2
            lasts = struct.unpack_from(f">{count}H", font, at + 14)
            firsts = struct.unpack_from(f">{count}H", font, at + 16 + 2 * count)
            ranges = zip(firsts, lasts)
        elif kind == 12:
            count = struct.unpack_from(">I", font, at + 12)[0]
            ranges = [struct.unpack_from(">II", font, at + 16 + 12 * i) for i in range(count)]
        else:
            continue
        for first, last in ranges:
            signs.update(range(first, last + 1))
    return signs


class FontSigns(unittest.TestCase):
    def test_every_chinese_sign_of_the_game_is_in_its_typeface(self):
        known = signs_of((ROOT / "assets/fonts/wqy-microhei-ui.ttf").read_bytes())
        used = {sign for path in (ROOT / "src").rglob("*.rs") for sign in path.read_text(encoding="utf-8")}
        missing = {sign for sign in used if ord(sign) >= FIRST_CHINESE} - {chr(code) for code in known}
        self.assertEqual("".join(sorted(missing)), "", "run scripts/subset_font.sh")


if __name__ == "__main__":
    unittest.main()
