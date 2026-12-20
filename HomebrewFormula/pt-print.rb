# SPDX-License-Identifier: GPL-3.0-only
# Homebrew formula for macOS (FR-PLT-06, Q-162): installs the finished program from the tarball of
# the GitHub release; pt-print-source.rb builds the same release from source.
# Publishing a release sets url, version and sha256 (scripts/homebrew-formula.sh).
# The repository is its own tap (Q-160); Homebrew looks for formulas in this directory:
#   brew tap scito/pt-print https://github.com/scito/pt-print
#   brew install scito/pt-print/pt-print
class PtPrint < Formula
  desc "Print labels on Brother P-Touch printers via USB, Bluetooth or lp"
  homepage "https://github.com/scito/pt-print"
  url "https://github.com/scito/pt-print/releases/download/v0.2.5/pt-print-v0.2.5-macos-arm64.tar.gz"
  version "0.2.5"
  sha256 "253976e077735f33b1995b171e40e29d2cfccdc8b327bcb13e96d22a7ba4e2de"
  license "GPL-3.0-only"

  depends_on arch: :arm64
  depends_on :macos

  conflicts_with "scito/pt-print/pt-print-source", because: "both install the same files"

  def install
    bin.install "pt-print"
    man1.install "pt-print.1"
    pkgshare.install "config.example.toml", "licenses"
  end

  test do
    assert_match "pt-print", shell_output("#{bin}/pt-print --version")
    system bin/"pt-print", "--force-tape-width", "76", "-w", testpath/"label.png", "Hello"
    assert_path_exists testpath/"label.png"
  end
end
