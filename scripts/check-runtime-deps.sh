#!/bin/sh
# SPDX-License-Identifier: GPL-3.0-only
# NFR-15: the binary may only link libraries from the allowlist (Linux: readelf NEEDED entries;
# Windows: DLL imports of an .exe, read with llvm-readobj on any platform; macOS: otool -L).
# Usage: scripts/check-runtime-deps.sh [binary]   (default: target/release/pt-print)
set -eu

binary="${1:-target/release/pt-print}"
[ -f "$binary" ] || { echo "$binary: not found" >&2; exit 1; }

# llvm-readobj from PATH or from the rustup component llvm-tools
find_readobj() {
    if command -v llvm-readobj; then return; fi
    libdir=$(rustc --print target-libdir | tr '\\' '/')
    for tool in "${libdir%/lib}/bin/llvm-readobj" "${libdir%/lib}/bin/llvm-readobj.exe"; do
        if [ -x "$tool" ]; then echo "$tool"; return; fi
    done
    echo "llvm-readobj not found (rustup component add llvm-tools-preview)" >&2
    return 1
}

# Mach-O, 64 bit, little endian
is_macho() { [ "$(od -An -tx1 -N4 "$1" | tr -d ' \n')" = cffaedfe ]; }

case "$binary" in
*.exe)
    # Only DLLs that come with Windows. Not among them: VCRUNTIME140.dll of the Visual C++
    # Redistributable; .cargo/config.toml links the C runtime statically (ADR 0020), so the
    # api-ms-win-crt-*.dll must not appear either. msvcrt.dll: MinGW build.
    allowed='^((advapi32|bcryptprimitives|cfgmgr32|combase|dwrite|kernel32|msvcrt|ntdll|oleaut32|rpcrt4|setupapi|shell32|userenv|ws2_32)|api-ms-win-core-[a-z0-9-]+)\.dll$'
    readobj=$(find_readobj)
    imports=$("$readobj" --coff-imports "$binary")
    needed=$(echo "$imports" | tr -d '\r' | sed -n 's/^ *Name: //p' | tr '[:upper:]' '[:lower:]' | sort -u)
    ;;
*)
    if is_macho "$binary"; then
        # Only what comes with macOS; nothing from Homebrew (/opt/homebrew, /usr/local) or @rpath.
        allowed='^/(usr/lib|System/Library/Frameworks)/'
        otool=$(command -v otool || command -v llvm-otool) || { echo "otool not found" >&2; exit 1; }
        libraries=$("$otool" -L "$binary")
        # the first line is the name of the binary
        needed=$(echo "$libraries" | sed -n '2,$ s/^[[:space:]]*\(.*\) (compatibility.*/\1/p')
    else
        # glibc and libgcc_s (Rust std). libdbus-1 is on the NFR-15 allowlist, but bluer's RFCOMM part
        # does not link it (checked at M5).
        # libfontconfig is loaded with dlopen and must not appear here.
        allowed='^(libc\.so\.6|libm\.so\.6|libgcc_s\.so\.1|ld-linux-[a-z0-9_-]+\.so\.[0-9]+|libdbus-1\.so\.3)$'
        dynamic=$(readelf -d "$binary")
        needed=$(echo "$dynamic" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p')
    fi
    ;;
esac

# Every program needs at least one library: an empty list means that reading it failed.
[ -n "$needed" ] || { echo "$binary: no libraries found" >&2; exit 1; }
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
