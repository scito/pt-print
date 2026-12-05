# SPDX-License-Identifier: GPL-3.0-only
# Homebrew formula for macOS (FR-PLT-05, Q-35): builds pt-print from the source archive of a
# release tag. Before publishing it in a tap, replace OWNER and the sha256 of the archive
# (`shasum -a 256 v<version>.tar.gz`).
class PtPrint < Formula
  desc "Print labels on Brother P-Touch printers via USB, Bluetooth or lp"
  homepage "https://github.com/OWNER/pt-print"
  url "https://github.com/OWNER/pt-print/archive/refs/tags/v0.1.0.tar.gz"
  sha256 "0000000000000000000000000000000000000000000000000000000000000000"
  license "GPL-3.0-only"
  head "https://github.com/OWNER/pt-print.git", branch: "master"

  depends_on "rust" => :build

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
