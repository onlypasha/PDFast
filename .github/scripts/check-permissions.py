"""Keep CI read-only. A future publisher requires an explicit policy review."""
from pathlib import Path
import sys

import yaml


def check(scope, permissions):
    if permissions == "read-all":
        return
    if not isinstance(permissions, dict) or any(
        level not in ("read", "none") for level in permissions.values()
    ):
        sys.exit(f"{scope}: explicitly scope token permissions to read/none")


def main():
    workflows = Path(__file__).resolve().parents[1] / "workflows"
    for path in sorted(workflows.iterdir()):
        if path.suffix not in (".yml", ".yaml"):
            continue
        data = yaml.safe_load(path.read_text(encoding="utf-8"))
        check(path.name, data.get("permissions"))
        for name, job in data["jobs"].items():
            if "permissions" in job:
                check(f"{path.name}:{name}", job["permissions"])
    print("All workflows have explicit non-writing GitHub token permissions.")


if __name__ == "__main__":
    main()
