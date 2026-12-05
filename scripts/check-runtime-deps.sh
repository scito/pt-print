#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# NFR-15: the binary may only link libraries from the allowlist (readelf NEEDED entries).
# Usage: scripts/check-runtime-deps.sh [binary]   (default: target/release/pt-print)
set -eu

binary="${1:-target/release/pt-print}"
# glibc and libgcc_s (Rust std). libdbus-1 is on the NFR-15 allowlist, but bluer's RFCOMM part
# does not link it (checked at M5).
# libfontconfig is loaded with dlopen and must not appear here.
allowed='^(libc\.so\.6|libm\.so\.6|libgcc_s\.so\.1|ld-linux-[a-z0-9_-]+\.so\.[0-9]+|libdbus-1\.so\.3)$'

needed=$(readelf -d "$binary" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
status=0
for library in $needed; do
    if echo "$library" | grep -Eq "$allowed"; then
        echo "ok        $library"
    else
        echo "FORBIDDEN $library (NFR-15: extend the allowlist only with an ADR)"
        status=1
    fi
done
exit $status
