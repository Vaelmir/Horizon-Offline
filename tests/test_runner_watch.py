import datetime as dt
import importlib.util
import json
from pathlib import Path
import sys
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "tools" / "ci"))
import runner_watch as rw  # noqa: E402

NOW = dt.datetime(2026, 11, 10, 12, 0, tzinfo=dt.timezone.utc)
LIGHT = ["self-hosted", "linux", "horizon-light"]
GAME = ["self-hosted", "linux", "horizon-game"]
MAC_NIGHTLY = ["self-hosted", "macOS", "horizon-nightly"]


def job(labels, hours_ago, status="queued", name="j"):
    created = (NOW - dt.timedelta(hours=hours_ago)).strftime("%Y-%m-%dT%H:%M:%SZ")
    return {"name": name, "labels": labels, "status": status, "created_at": created, "html_url": f"https://x/{name}"}


class WaitingJobs(unittest.TestCase):
    def test_a_job_waiting_past_the_limit_in_an_idle_pool_counts(self):
        waiting = rw.waiting_jobs([job(LIGHT, 3, name="triage")], NOW, 2)
        self.assertEqual([j["name"] for j in waiting], ["triage"])
        self.assertAlmostEqual(waiting[0]["waited_h"], 3)

    def test_recent_jobs_github_hosted_jobs_and_finished_jobs_do_not(self):
        jobs = [job(LIGHT, 1), job(["ubuntu-latest"], 9), job(GAME, 9, status="completed")]
        self.assertEqual(rw.waiting_jobs(jobs, NOW, 2), [])

    def test_a_busy_pool_is_not_offline_but_another_idle_pool_still_is(self):
        jobs = [job(GAME, 7, name="parity"), job(GAME, 0.5, status="in_progress"), job(MAC_NIGHTLY, 5, name="mac")]
        self.assertEqual([j["name"] for j in rw.waiting_jobs(jobs, NOW, 2)], ["mac"])


class Plan(unittest.TestCase):
    def test_opens_once_then_updates_then_closes(self):
        waiting = rw.waiting_jobs([job(LIGHT, 3), job(LIGHT, 5, name="claim"), job(MAC_NIGHTLY, 4)], NOW, 2)
        action, text = rw.plan(waiting, None, NOW)
        self.assertEqual(action, "open")
        self.assertIn("| `horizon-light` | 2 | 5 h | [claim](https://x/claim) |", text)
        self.assertIn("SELF_HOSTED_CI", text)  # the fix for the light pool is named
        self.assertIn("no Nightly is published", text)  # and what the Mac pool stops
        self.assertNotIn("parity job waits", text)  # pools with nothing waiting are left out
        self.assertEqual(rw.plan(waiting, 42, NOW)[0], "update")
        self.assertEqual(rw.plan([], 42, NOW)[0], "close")
        self.assertEqual(rw.plan([], None, NOW), (None, ""))

    def test_an_unknown_label_set_is_still_reported_by_its_labels(self):
        waiting = rw.waiting_jobs([job(["self-hosted", "gpu-box"], 3)], NOW, 2)
        self.assertIn("| `gpu-box` | 1 |", rw.plan(waiting, None, NOW)[1])


class AllJobs(unittest.TestCase):
    def test_reads_every_page_of_runs_and_jobs(self):
        calls = []
        runs = [{"workflow_runs": [{"id": 1}, {"id": 2}]}, {"workflow_runs": [{"id": 3}]}]
        # Run 1 has two different job pages; dropping the second must fail this test.
        jobs = {1: [[{"id": 11}], [{"id": 12}]], 2: [[{"id": 21}]], 3: [[{"id": 31}]]}

        def fake_gh(*arguments):
            calls.append(arguments)
            url = arguments[3]
            if "status=queued" in url:
                return json.dumps(runs)
            if "status=in_progress" in url:
                return json.dumps([{"workflow_runs": []}])
            run = int(url.split("/runs/")[1].split("/")[0])
            return json.dumps([{"jobs": page} for page in jobs[run]])

        with mock.patch.object(rw, "gh", fake_gh):
            self.assertEqual([job["id"] for job in rw.all_jobs("o/r", "2026-11-15")], [11, 12, 21, 31])
        self.assertTrue(all("--paginate" in call for call in calls))


# Repository targeting for the runner-watch workflow repair: the workflow passes
# --repo "$GITHUB_REPOSITORY" so the watchdog queries the repository it runs in. These
# tests pin both halves of that contract, with the gh transport stubbed (no network
# requests, no issues created, no GitHub state changed).
SCRIPT = Path(__file__).resolve().parents[1] / "tools" / "ci" / "runner_watch.py"


def load_runner_watch():
    spec = importlib.util.spec_from_file_location("runner_watch_targeting", SCRIPT)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class StubGh:
    """Captures every gh invocation and answers with in-memory fixtures."""

    def __init__(self):
        self.calls = []

    def __call__(self, *arguments):
        self.calls.append(list(arguments))
        joined = " ".join(arguments)
        if "actions/runs?status=" in joined:
            return json.dumps([{"workflow_runs": [{"id": 1}]}])
        if "/actions/runs/1/jobs" in joined:
            job = {"id": 10, "name": "job", "status": "in_progress",
                   "labels": ["self-hosted", "horizon-light"],
                   "created_at": "2026-01-01T00:00:00Z"}
            return json.dumps([{"jobs": [job]}])
        if "issue list" in joined:
            return "[]"
        return ""


def api_paths(calls):
    return [" ".join(arguments) for arguments in calls if any("repos/" in part for part in arguments)]


def test_supplied_repository_is_used_in_the_api_request():
    rw_targeting = load_runner_watch()
    stub = StubGh()
    rw_targeting.gh = stub
    rw_targeting.all_jobs("Vaelmir/Horizon-Offline", "2026-12-01")
    paths = api_paths(stub.calls)
    assert any("repos/Vaelmir/Horizon-Offline/actions/runs?status=queued" in path for path in paths)
    assert any("repos/Vaelmir/Horizon-Offline/actions/runs/1/jobs" in path for path in paths)
    assert not any("horizon-rust/horizon" in path for path in paths)


def test_omitted_argument_keeps_the_documented_default():
    rw_targeting = load_runner_watch()
    stub = StubGh()
    rw_targeting.gh = stub
    argv = sys.argv
    sys.argv = ["runner_watch.py"]
    try:
        assert rw_targeting.main() == 0
    finally:
        sys.argv = argv
    paths = api_paths(stub.calls)
    assert paths, "the default repository must still be queried"
    assert any("repos/horizon-rust/horizon/actions/runs?status=queued" in path for path in paths)


def test_main_passes_the_repository_argument_through():
    rw_targeting = load_runner_watch()
    stub = StubGh()
    rw_targeting.gh = stub
    argv = sys.argv
    sys.argv = ["runner_watch.py", "--repo", "Vaelmir/Horizon-Offline"]
    try:
        assert rw_targeting.main() == 0
    finally:
        sys.argv = argv
    paths = api_paths(stub.calls)
    assert any("repos/Vaelmir/Horizon-Offline/actions/runs?status=queued" in path for path in paths)
    assert not any("repos/horizon-rust/horizon/actions" in path for path in paths)


if __name__ == "__main__":
    unittest.main()
