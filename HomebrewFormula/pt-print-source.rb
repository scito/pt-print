# SPDX-License-Identifier: GPL-3.0-only
# Homebrew formula for macOS (FR-PLT-06, Q-162): builds pt-print from the source archive of a
# release tag; pt-print.rb installs the finished program.
# Publishing a release sets url and sha256 (scripts/homebrew-formula.sh).
#   brew tap scito/pt-print https://github.com/scito/pt-print
#   brew install scito/pt-print/pt-print-source
class PtPrintSource < Formula
  desc "Print labels on Brother P-Touch printers via USB, Bluetooth or lp"
  homepage "https://github.com/scito/pt-print"
  url "https://github.com/scito/pt-print/archive/refs/tags/v0.2.6.tar.gz"
  sha256 "ad0236936881bac9a32b154e95fb7dc93c235047b45d1f877e921aa778baee89"
  license "GPL-3.0-only"
  head "https://github.com/scito/pt-print.git", branch: "master"

  depends_on "rust" => :build

  conflicts_with "scito/pt-print/pt-print", because: "both install the same files"

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/pt-print")
    man1.install "man/macos/pt-print.1"
    pkgshare.install "docs/config.example.toml"
  end

  test do
    assert_match "pt-print", shell_output("#{bin}/pt-print --version")
    system bin/"pt-print", "--force-tape-width", "76", "-w", testpath/"label.png", "Hello"
    assert_path_exists testpath/"label.png"
  end
end
