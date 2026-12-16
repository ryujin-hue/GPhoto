#!/usr/bin/env python3
"""Fail when any native library in an APK is not aligned for 16 KB pages."""

import argparse
import subprocess
import tempfile
import zipfile
from pathlib import Path


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--apk", required=True, type=Path)
    parser.add_argument("--readelf", required=True, type=Path)
    args = parser.parse_args()

    try:
        with zipfile.ZipFile(args.apk) as apk:
            libraries = [
                item for item in apk.infolist()
                if item.filename.startswith("lib/") and item.filename.endswith(".so")
            ]
            if not libraries:
                raise RuntimeError("APK contains no native .so libraries")

            failures = []
            for library in libraries:
                with tempfile.TemporaryDirectory() as temporary_directory:
                    shared_object = Path(temporary_directory) / Path(library.filename).name
                    shared_object.write_bytes(apk.read(library))
                    output = subprocess.check_output(
                        [str(args.readelf), "-lW", str(shared_object)],
                        text=True,
                        stderr=subprocess.STDOUT,
                    )

                load_segments = [
                    (int(fields[1], 16), int(fields[2], 16), int(fields[-1], 16))
                    for line in output.splitlines()
                    if (fields := line.split()) and fields[0] == "LOAD"
                ]
                if not load_segments:
                    failures.append(f"{library.filename}: no ELF LOAD segments found")
                    continue

                bad_segments = [
                    (offset, virtual_address, alignment)
                    for offset, virtual_address, alignment in load_segments
                    if alignment < 0x4000
                    or offset % 0x4000 != virtual_address % 0x4000
                ]
                if bad_segments:
                    details = "; ".join(
                        f"offset=0x{offset:x}, vaddr=0x{virtual_address:x}, align=0x{alignment:x}"
                        for offset, virtual_address, alignment in bad_segments
                    )
                    failures.append(f"{library.filename}: noncompliant LOAD segment(s): {details}")
                else:
                    print(f"OK: {library.filename} LOAD segments are 16 KB aligned")

            if failures:
                raise RuntimeError("\n".join(failures))
    except (OSError, ValueError, zipfile.BadZipFile, subprocess.CalledProcessError, RuntimeError) as error:
        print(f"16 KB ELF alignment check failed: {error}")
        return 1

    return 0


if __name__ == "__main__":
    raise SystemExit(main())
