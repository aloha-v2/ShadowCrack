#!/usr/bin/env python3
"""Архивирует проект в zip, пропуская сборочный мусор (node_modules, target, dist и т.д.).

Примеры:
    python archive_project.py                     # ../<имя_проекта>_YYYY-MM-DD_HH-MM-SS.zip
    python archive_project.py -o backup.zip       # свой путь
    python archive_project.py -x docs -x "*.psd"  # дополнительные исключения
    python archive_project.py --dry-run           # только показать, что попадёт в архив
    python archive_project.py --with-env          # не исключать .env-файлы
"""

from __future__ import annotations

import argparse
import fnmatch
import os
import sys
import zipfile
from datetime import datetime
from pathlib import Path

# Папки, которые пропускаются на любом уровне вложенности (по имени).
EXCLUDE_DIRS = {
    # зависимости и сборка
    "node_modules", "target", "dist", "build", "out",
    ".vite", ".next", ".nuxt", ".turbo", ".parcel-cache", ".cache", ".svelte-kit",
    "coverage", ".nyc_output",
    # python
    "__pycache__", ".venv", "venv", ".mypy_cache", ".pytest_cache", ".ruff_cache",
    # vcs и IDE
    ".git", ".svn", ".hg", ".idea", ".vs",
}

# Пути относительно корня проекта (через /), которые пропускаются целиком.
EXCLUDE_PATHS = {
    "src-tauri/target",
    "src-tauri/gen/schemas",
}

# Шаблоны имён файлов.
EXCLUDE_FILES = [
    "*.log", "*.pyc", "*.pyo", "*.tmp", "*.swp", "*.zip",
    ".DS_Store", "Thumbs.db", "desktop.ini",
]

ENV_PATTERNS = [".env", ".env.*", "*.pem", "*.key"]


def is_excluded_dir(rel: str, name: str, extra: list[str]) -> bool:
    return (
        name in EXCLUDE_DIRS
        or rel in EXCLUDE_PATHS
        or any(fnmatch.fnmatch(name, p) or fnmatch.fnmatch(rel, p) for p in extra)
    )


def is_excluded_file(rel: str, name: str, patterns: list[str]) -> bool:
    return any(fnmatch.fnmatch(name, p) or fnmatch.fnmatch(rel, p) for p in patterns)


def collect(root: Path, out_file: Path, with_env: bool, extra: list[str]):
    file_patterns = EXCLUDE_FILES + ([] if with_env else ENV_PATTERNS) + extra
    out_resolved = out_file.resolve()

    for dirpath, dirnames, filenames in os.walk(root):
        base = Path(dirpath)
        rel_base = base.relative_to(root).as_posix()
        rel_base = "" if rel_base == "." else rel_base

        # Обрезаем обход исключённых папок на месте.
        dirnames[:] = sorted(
            d for d in dirnames
            if not is_excluded_dir(f"{rel_base}/{d}".lstrip("/"), d, extra)
        )

        for fname in sorted(filenames):
            path = base / fname
            rel = f"{rel_base}/{fname}".lstrip("/")
            if path.resolve() == out_resolved or path.is_symlink():
                continue
            if is_excluded_file(rel, fname, file_patterns):
                continue
            yield path, rel


def human(size: int) -> str:
    for unit in ("Б", "КБ", "МБ", "ГБ"):
        if size < 1024 or unit == "ГБ":
            return f"{size:.1f} {unit}" if unit != "Б" else f"{size} {unit}"
        size /= 1024
    return str(size)


def main() -> int:
    root = Path(__file__).resolve().parent

    parser = argparse.ArgumentParser(description="Архивация проекта без лишних файлов и папок.")
    parser.add_argument("-o", "--output", type=Path, help="путь к итоговому zip")
    parser.add_argument("-x", "--exclude", action="append", default=[], metavar="PATTERN",
                        help="доп. исключение (имя или шаблон, можно несколько раз)")
    parser.add_argument("--with-env", action="store_true",
                        help="включить .env, *.pem, *.key (по умолчанию исключаются)")
    parser.add_argument("--dry-run", action="store_true", help="только вывести список файлов")
    parser.add_argument("-v", "--verbose", action="store_true", help="печатать каждый файл")
    args = parser.parse_args()

    stamp = datetime.now().strftime("%Y-%m-%d_%H-%M-%S")
    out_file = args.output or root.parent / f"{root.name}_{stamp}.zip"
    out_file = out_file.resolve()

    files = list(collect(root, out_file, args.with_env, args.exclude))
    total = sum(p.stat().st_size for p, _ in files)

    if args.dry_run:
        for _, rel in files:
            print(rel)
        print(f"\nФайлов: {len(files)}, размер: {human(total)} (архив не создан)")
        return 0

    out_file.parent.mkdir(parents=True, exist_ok=True)
    try:
        with zipfile.ZipFile(out_file, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
            for path, rel in files:
                zf.write(path, f"{root.name}/{rel}")
                if args.verbose:
                    print(rel)
    except BaseException:
        out_file.unlink(missing_ok=True)  # не оставляем битый архив
        raise

    print(f"Готово: {out_file}")
    print(f"Файлов: {len(files)}, исходно {human(total)}, архив {human(out_file.stat().st_size)}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
