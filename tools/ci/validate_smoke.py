"""Validates a Nightly smoke report (game-build.yml's 1500-frame offscreen run).

Exit 0: the report is well-formed and says the client drew a world (the same criteria the smoke
step itself applies, game-build.yml "The game runs (offscreen, a new world, 1500 frames)").
Exit 1: absent field, wrong type, an error recorded, fewer than 1500 frames, no meshed sections,
or no player. The production signing readiness job refuses to run without this passing.

Usage: python3 tools/ci/validate_smoke.py dist/smoke-test.json [--min-frames N]
"""
import json
import sys


def problem(report: dict, min_frames: int = 1500) -> str:
    """Why the report does not establish that a world was drawn, or '' when it does."""
    if not isinstance(report, dict):
        return "the smoke report is not a JSON object"
    if report.get("error") is not None:
        return f"the smoke run recorded an error: {report.get('error')!r}"
    frames = report.get("frames")
    if not isinstance(frames, int) or isinstance(frames, bool) or frames < 0:
        return "the smoke report has no usable frame count"
    if frames < min_frames:
        return f"the smoke run drew only {frames} frames (need {min_frames})"
    for field in ("chunks", "meshed_sections"):
        value = report.get(field)
        if not isinstance(value, (list, dict)) or len(value) == 0:
            return f"the smoke report records no {field}"
    if not report.get("player"):
        return "the smoke report records no player"
    return ""


def main(argv: list[str]) -> int:
    args = list(argv)
    min_frames = 1500
    if "--min-frames" in args:
        index = args.index("--min-frames")
        try:
            min_frames = int(args[index + 1])
        except (IndexError, ValueError):
            print("usage: validate_smoke.py <report.json> [--min-frames N]", file=sys.stderr)
            return 2
        args = args[:index] + args[index + 2:]
    if len(args) != 1:
        print("usage: validate_smoke.py <report.json> [--min-frames N]", file=sys.stderr)
        return 2
    try:
        with open(args[0], encoding="utf-8") as handle:
            report = json.load(handle)
    except (OSError, ValueError) as error:
        print(f"invalid smoke report: {error}", file=sys.stderr)
        return 1
    print(json.dumps(report, sort_keys=True))
    why = problem(report, min_frames)
    if why:
        print(f"invalid smoke report: {why}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
