"""Writes the Homebrew formula for a released tag.

The tap is a separate repository, `github.com/thomergil/homebrew-quad`, so the formula's text
lives here and its checksum is computed from what GitHub serves. Nobody edits the file in the
tap: it is this script's output, redirected there.

    python3 tools/release/build_formula.py v0.1.0 > ~/src/homebrew-quad/Formula/quad.rb

The formula builds `quadc` from the source tarball GitHub writes for the tag, which is why the
release workflow's own binaries are not named here. That tarball exists the moment the tag is
pushed, so `brew install` works whether or not the workflow finished.

`--sha256` skips the download and takes the checksum as given, for a rerun without the network.
"""

import argparse
import hashlib
import os
import re
import sys
import urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
REPO = "https://github.com/thomergil/quad"

# The one example the formula compiles when Homebrew tests it. It is the smallest diagram that
# exercises what quadc does: a source is read, two boxes are measured and placed, an arrow is
# routed between them, and a file is written.
TEST_SOURCE = """\
      diagram "Test" { flow down }

      box a "A"
      box b "B"
      a -> b
"""

FORMULA = """\
class Quad < Formula
  desc "Language for drawing tidy flow diagrams on a grid (installs quadc)"
  homepage "https://thomer.com/quad"
  url "{repo}/archive/refs/tags/{tag}.tar.gz"
  sha256 "{sha256}"
  license "MIT"
  head "{repo}.git", branch: "main"

  depends_on "rust" => :build

  def install
    system "cargo", "install", *std_cargo_args(path: "crates/quadc")
    doc.install "docs/quad-book.pdf"
  end

  test do
    (testpath/"diagram.quad").write <<~QUAD
{test_source}    QUAD
    system bin/"quadc", "build", "diagram.quad", "-o", "diagram.svg"
    assert_match "<svg", (testpath/"diagram.svg").read
  end
end
"""


def declared_version():
    """The version the whole workspace is built at."""
    manifest = open(os.path.join(ROOT, "Cargo.toml")).read()
    found = re.search(r'^version = "(.*)"$', manifest, re.M)
    if not found:
        sys.exit("Cargo.toml states no [workspace.package] version")
    return found.group(1)


def checksum(url):
    """What Homebrew will compare the download against."""
    with urllib.request.urlopen(url) as response:
        return hashlib.sha256(response.read()).hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("tag", help="the released tag, such as v0.1.0")
    parser.add_argument("--sha256", help="the tarball's checksum, instead of downloading it")
    parser.add_argument("-o", dest="out", help="write here instead of to standard output")
    arguments = parser.parse_args()

    tag = arguments.tag
    version = declared_version()
    if tag != f"v{version}":
        sys.exit(f"the tag says {tag} and Cargo.toml says {version}")

    url = f"{REPO}/archive/refs/tags/{tag}.tar.gz"
    sha256 = arguments.sha256 or checksum(url)

    formula = FORMULA.format(repo=REPO, tag=tag, sha256=sha256, test_source=TEST_SOURCE)
    if arguments.out:
        open(arguments.out, "w").write(formula)
        print(f"wrote {arguments.out}", file=sys.stderr)
    else:
        sys.stdout.write(formula)


if __name__ == "__main__":
    main()
