"""Checks a pedal against the standard and draws its face.

    python3 tools/pedal/pedal.py <folder> [face.svg]

Prints every rule that is broken, one per line, and exits with 3 if there is one. `cargo xtask pedal`
runs this, then turns the face into an image.
"""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from sheet import check_folder  # noqa: E402


BROKEN = 3      # not 1: Python exits with 1 when the script itself fails


def main(args):
    if len(args) not in (1, 2):
        print(__doc__, file=sys.stderr)
        return 2
    sheet, problems = check_folder(args[0])
    if not problems:
        from face import FaceError, svg
        try:
            drawing = svg(sheet)
        except FaceError as e:
            problems.append(str(e))
        else:
            if len(args) == 2:
                Path(args[1]).write_text(drawing, encoding='utf-8')
    for problem in problems:
        print(f'  {problem}')
    return BROKEN if problems else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
