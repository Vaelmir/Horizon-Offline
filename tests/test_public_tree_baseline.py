# Fixed public-tree baseline: the reviewed compatibility exception and its boundary.
#
# The checker grandfathers a prohibited artifact only at its exact baseline (path, blob) pair.
# These tests prove both halves: the reviewed baseline is accepted, and every other shape of a
# prohibited artifact (new, modified, renamed, copied, historical, missing, corrupt, unknown
# repository) is still rejected. Scratch repositories carry a synthetic baseline so the checker's
# pinned commit can be pointed at them; the real worktree is checked against the real manifest.

import re
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[1]
CHECKER = ROOT / "tools" / "check_public_tree.py"
MANIFEST = ROOT / "tools" / "ci" / "public-tree-baseline.txt"
BASELINE_COMMIT = "c9190a36154e157a9e95e090c6a93b9b34a4c21f"


def run(*arguments, cwd):
    return subprocess.run([sys.executable, *arguments], cwd=cwd,
                          capture_output=True, text=True)


def git(repo, *arguments):
    return subprocess.run(["git", "-C", str(repo), *arguments],
                          capture_output=True, text=True, check=True).stdout.strip()


def checker_source(baseline_commit):
    text = CHECKER.read_text(encoding="utf-8")
    return re.sub(r'BASELINE_COMMIT = "[0-9a-f]+"',
                  f'BASELINE_COMMIT = "{baseline_commit}"', text, count=1)


def make_repo(tmp_path, baseline=True, sha256=False, extra_class=False):
    """A scratch repository with a synthetic baseline commit holding one .class artifact."""
    repo = tmp_path / "repo"
    repo.mkdir()
    init = ["init", "--object-format=sha256"] if sha256 else ["init"]
    git(repo, *init)
    git(repo, "config", "user.email", "test@example.com")
    git(repo, "config", "user.name", "Test")
    (repo / "tools" / "ci").mkdir(parents=True)
    (repo / "tools" / "check_public_tree.py").write_text(
        checker_source(BASELINE_COMMIT), encoding="utf-8")
    artifact = repo / "exporters" / "dev" / "Example.class"
    artifact.parent.mkdir(parents=True)
    artifact.write_bytes(b"\xca\xfe\xba\xbe example")
    blob = git(repo, "hash-object", "-w", str(artifact))
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        f"# synthetic baseline\n{blob}\texporters/dev/Example.class\n", encoding="utf-8")
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "baseline")
    baseline_commit = git(repo, "rev-parse", "HEAD")
    if baseline:
        (repo / "tools" / "check_public_tree.py").write_text(
            checker_source(baseline_commit), encoding="utf-8")
    if extra_class:
        (repo / "exporters" / "dev" / "Other.class").write_bytes(b"\xca\xfe\xba\xbe other")
        git(repo, "add", "-A")
        git(repo, "commit", "-m", "extra class")
    return repo, baseline_commit, blob


def pushed(repo):
    return f"refs/heads/test {git(repo, 'rev-parse', 'HEAD')} refs/heads/test {0:040d}\n"


def check(repo, *modes):
    arguments = ["tools/check_public_tree.py", *modes]
    if "--pre-push" in modes:
        return subprocess.run([sys.executable, *arguments], cwd=repo,
                              input=pushed(repo), capture_output=True, text=True)
    return run(*arguments, cwd=repo)


def assert_rejected(result):
    assert result.returncode != 0, result.stdout
    assert "Private game/profiling artifacts" in result.stderr or "public tree check" in result.stderr


# The real worktree: the manifest is exactly the reviewed baseline and every mode passes.

def test_real_manifest_is_exactly_the_reviewed_baseline():
    entries = {}
    for raw in MANIFEST.read_text(encoding="utf-8").splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        blob, _, path = line.partition("\t")
        entries[path] = blob
    out = subprocess.check_output(
        ["git", "-C", str(ROOT), "ls-tree", "-r", "-z", BASELINE_COMMIT])
    expected = {}
    for entry in out.decode("utf-8", "surrogateescape").split("\0"):
        if "\t" not in entry:
            continue
        metadata, path = entry.split("\t", 1)
        parts = metadata.split()
        if len(parts) >= 3 and parts[1] == "blob" and path.endswith(".class"):
            expected[path] = parts[2]
    assert len(entries) == 75
    assert entries == expected


@pytest.mark.parametrize("modes", [(), ("--history",), ("--pre-push",)])
def test_real_worktree_passes_every_mode(modes):
    result = check(ROOT, *modes)
    assert result.returncode == 0, result.stderr


# The synthetic baseline: the exact pair is accepted in every mode.

@pytest.mark.parametrize("modes", [(), ("--history",), ("--pre-push",)])
def test_baseline_pair_is_accepted(tmp_path, modes):
    repo, _, _ = make_repo(tmp_path)
    result = check(repo, *modes)
    assert result.returncode == 0, result.stderr


def test_new_class_is_rejected_in_every_mode(tmp_path):
    repo, _, _ = make_repo(tmp_path, extra_class=True)
    for modes in [(), ("--history",), ("--pre-push",)]:
        assert_rejected(check(repo, *modes))


def test_modified_baseline_artifact_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "exporters" / "dev" / "Example.class").write_bytes(b"tampered")
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "tamper")
    for modes in [(), ("--history",), ("--pre-push",)]:
        assert_rejected(check(repo, *modes))


def test_renamed_artifact_is_rejected(tmp_path):
    repo, _, blob = make_repo(tmp_path)
    (repo / "exporters" / "dev" / "Example.class").unlink()
    (repo / "exporters" / "dev" / "Renamed.class").write_bytes(b"\xca\xfe\xba\xbe example")
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "rename")
    for modes in [(), ("--history",), ("--pre-push",)]:
        assert_rejected(check(repo, *modes))


def test_copied_artifact_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "exporters" / "dev" / "Copy.class").write_bytes(b"\xca\xfe\xba\xbe example")
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "copy")
    for modes in [(), ("--history",), ("--pre-push",)]:
        assert_rejected(check(repo, *modes))


def test_add_then_remove_historical_artifact_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "exporters" / "dev" / "Gone.class").write_bytes(b"\xca\xfe\xba\xbe gone")
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "add")
    (repo / "exporters" / "dev" / "Gone.class").unlink()
    git(repo, "add", "-A")
    git(repo, "commit", "-m", "remove")
    assert_rejected(check(repo, "--history"))
    assert_rejected(check(repo, "--pre-push"))


# Manifest integrity and availability: every defect fails closed.

def test_missing_manifest_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").unlink()
    assert_rejected(check(repo))


def test_corrupt_manifest_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        "not-a-tab-line\n", encoding="utf-8")
    assert_rejected(check(repo))


def test_duplicate_entry_is_rejected(tmp_path):
    repo, _, blob = make_repo(tmp_path)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        f"{blob}\texporters/dev/Example.class\n{blob}\texporters/dev/Example.class\n",
        encoding="utf-8")
    assert_rejected(check(repo))


def test_extra_entry_is_rejected(tmp_path):
    repo, _, blob = make_repo(tmp_path)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        f"{blob}\texporters/dev/Example.class\n{blob}\texporters/dev/Invented.class\n",
        encoding="utf-8")
    assert_rejected(check(repo))


def test_missing_baseline_entry_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        "# empty baseline\n", encoding="utf-8")
    assert_rejected(check(repo))


def test_unknown_repository_is_rejected(tmp_path):
    repo, _, _ = make_repo(tmp_path, baseline=False)
    assert_rejected(check(repo))


def test_missing_baseline_commit_is_rejected(tmp_path):
    repo, baseline_commit, _ = make_repo(tmp_path)
    # A repository that has the manifest but not the pinned baseline commit: no exemption.
    (repo / "tools" / "check_public_tree.py").write_text(
        checker_source("0" * 40), encoding="utf-8")
    assert_rejected(check(repo))


# Object format: the manifest hash length follows the repository, never a guess.

def test_sha256_repository_accepts_64_hex_baseline(tmp_path):
    repo, _, _ = make_repo(tmp_path, sha256=True)
    assert check(repo).returncode == 0


def test_sha256_repository_rejects_sha1_length_manifest(tmp_path):
    repo, _, _ = make_repo(tmp_path, sha256=True)
    (repo / "tools" / "ci" / "public-tree-baseline.txt").write_text(
        "# wrong length\n" + "a" * 40 + "\texporters/dev/Example.class\n", encoding="utf-8")
    assert_rejected(check(repo))