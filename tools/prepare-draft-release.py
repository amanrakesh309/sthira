#!/usr/bin/env python3
"""Create/update only this unpublished draft from an already-passing candidate run."""
import hashlib
import io
import json
import os
import re
from pathlib import Path
import urllib.parse
import urllib.request
import zipfile

REPOSITORY = "amanrakesh309/sthira"
TAG = "v0.1.0-beta.1"
API = f"https://api.github.com/repos/{REPOSITORY}"


class ArtifactRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        redirected = super().redirect_request(req, fp, code, msg, headers, newurl)
        if redirected and urllib.parse.urlparse(newurl).hostname != urllib.parse.urlparse(req.full_url).hostname:
            redirected.remove_header("Authorization")
        return redirected


def require(ok, message):
    if not ok:
        raise RuntimeError(message)


def candidate_selection(env):
    source = env.get("STHIRA_CANDIDATE_SHA", "")
    run = env.get("STHIRA_CANDIDATE_RUN", "")
    require(bool(re.fullmatch(r"[0-9a-f]{40}", source)), "Select an exact candidate commit SHA.")
    require(bool(re.fullmatch(r"[1-9][0-9]*", run)), "Select a positive candidate run ID.")
    return source, int(run)


def main():
    source, candidate_run = candidate_selection(os.environ)
    marker = f"<!-- sthira-private-draft:{source} -->"
    require(os.environ.get("GITHUB_REPOSITORY") == REPOSITORY, "Unexpected repository.")
    token = os.environ["GH_TOKEN"]
    opener = urllib.request.build_opener(ArtifactRedirect())

    def request(url, method="GET", value=None, binary=False):
        parsed = urllib.parse.urlparse(url)
        require(parsed.scheme == "https" and parsed.hostname in {"api.github.com", "uploads.github.com"}
                and parsed.path.startswith(f"/repos/{REPOSITORY}/"), "Unexpected GitHub API destination.")
        headers = {"Authorization": f"Bearer {token}", "User-Agent": "Sthira-draft",
                   "Accept": "application/vnd.github+json"}
        data = None
        if value is not None:
            data = value if binary else json.dumps(value).encode()
            headers["Content-Type"] = "application/octet-stream" if binary else "application/json"
        with opener.open(urllib.request.Request(url, headers=headers, data=data, method=method), timeout=60) as response:
            result = response.read()
        return result if binary and method == "GET" else json.loads(result)

    run = request(f"{API}/actions/runs/{candidate_run}")
    require(run["head_sha"] == source and run["conclusion"] == "success", "Candidate run is not a passing exact source build.")
    jobs = request(f"{API}/actions/runs/{candidate_run}/jobs?per_page=100")["jobs"]
    require(len(jobs) == 2 and all(job["conclusion"] == "success" for job in jobs), "Both architecture jobs must pass.")
    artifacts = request(f"{API}/actions/runs/{candidate_run}/artifacts?per_page=100")["artifacts"]
    require({a["name"] for a in artifacts} == {"sthira-macos-arm64-candidate", "sthira-macos-x86_64-candidate"}, "Expected both native artifacts.")
    notes = Path("docs/release/draft-notes.md").read_text().partition("\n")[2].strip() + "\n\n" + marker
    uploads = {}
    for artifact in artifacts:
        require(not artifact["expired"], "Candidate artifact expired. Rebuild before preparing the draft.")
        archive = request(f"{API}/actions/artifacts/{artifact['id']}/zip", binary=True)
        require("sha256:" + hashlib.sha256(archive).hexdigest() == artifact["digest"], "Uploaded artifact digest mismatch.")
        arch = "arm64" if artifact["name"] == "sthira-macos-arm64-candidate" else "x86_64"
        with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
            entries = zipped.namelist()
            def report(name):
                matches = [path for path in entries if path.endswith("/" + name) or path == name]
                require(len(matches) == 1 and zipped.getinfo(matches[0]).file_size < 100000, "Missing or oversized candidate metadata.")
                return matches[0], json.loads(zipped.read(matches[0]))
            manifest_path, manifest = report("candidate.json")
            _, validation = report("validation.json")
            require(manifest["revision"] == source and not manifest["dirty"] and manifest["release_profile"] == "personal-public-beta", "Candidate source/profile mismatch.")
            require(manifest["platform"] == "macos-" + arch and validation["platform"] == manifest["platform"] and validation["revision"] == source, "Architecture or validation source mismatch.")
            require(not validation.get("failure") and not validation.get("cleanup_failure") and len(validation["checks"]) >= 4 and all(v == "PASS" for v in validation["checks"].values()), "Package validation failed.")
            require(validation["public_release_approved"] is False, "This action prepares test candidates only.")
            prefix = str(Path(manifest_path).parent)
            for name, digest in manifest["files"].items():
                require(Path(name).name == name, "Invalid candidate asset name.")
                entry = name if prefix == "." else prefix + "/" + name
                require(zipped.getinfo(entry).file_size < 256 * 1024 * 1024, "Candidate asset is unexpectedly large.")
                data = zipped.read(entry)
                require(hashlib.sha256(data).hexdigest() == digest, "Inner candidate checksum mismatch.")
                suffix = ".dmg" if name.endswith(".dmg") else ".app.zip" if name.endswith(".app.zip") else None
                require(suffix is not None, "Unexpected candidate asset type.")
                uploads[f"Sthira_0.1.0_macos_{arch}{suffix}"] = data
            uploads[f"candidate-macos-{arch}.json"] = (json.dumps(manifest, indent=2) + "\n").encode()
            uploads[f"validation-macos-{arch}.json"] = (json.dumps(validation, indent=2) + "\n").encode()
    require(sum(name.endswith(".dmg") for name in uploads) == 2 and sum(name.endswith(".app.zip") for name in uploads) == 2, "Expected both package formats for each architecture.")
    uploads["SHA256SUMS"] = "".join(f"{hashlib.sha256(data).hexdigest()}  {name}\n" for name, data in sorted(uploads.items())).encode()
    releases = request(f"{API}/releases?per_page=100")
    matches = [release for release in releases if release["tag_name"] == TAG]
    require(len(matches) <= 1, "Ambiguous release tag.")
    payload = {"tag_name": TAG, "target_commitish": source, "name": "Sthira 0.1.0 beta 1",
               "body": notes, "draft": True, "prerelease": True, "make_latest": "false"}
    if matches:
        release = matches[0]
        require(release["draft"] and release["target_commitish"] == source and marker in (release["body"] or ""), "Refusing to alter a published or unrelated release.")
        release = request(f"{API}/releases/{release['id']}", "PATCH", payload)
    else:
        release = request(f"{API}/releases", "POST", payload)
    require(release["draft"] and release["prerelease"] and not release["published_at"], "Release must remain unpublished.")
    existing = {asset["name"]: asset for asset in request(release["assets_url"] + "?per_page=100")}
    upload_url = release["upload_url"].split("{", 1)[0]
    for name, data in uploads.items():
        if name in existing:
            asset = existing[name]
            require(asset.get("digest") == "sha256:" + hashlib.sha256(data).hexdigest(), "Existing draft asset differs; review before replacing: " + name)
            continue
        request(upload_url + "?" + urllib.parse.urlencode({"name": name}), "POST", data, binary=True)
    current = request(f"{API}/releases/{release['id']}")
    require(current["draft"] and current["prerelease"] and not current["published_at"] and current["body"] == notes, "Draft read-back mismatch.")
    require(set(uploads) <= {a["name"] for a in current["assets"]}, "Draft assets are incomplete.")
    receipt = {key: current[key] for key in ["id", "html_url", "tag_name", "target_commitish", "draft", "prerelease", "published_at"]}
    receipt["asset_names"] = sorted(uploads)
    print("Draft receipt:", json.dumps(receipt))
    # This contains only the draft URL/state, not credentials or private project content.
    print("::notice title=Unpublished draft prepared::" + current["html_url"])
    with open(os.environ["GITHUB_STEP_SUMMARY"], "a") as summary:
        summary.write(f"[Open the unpublished draft]({current['html_url']})\n\nDraft: true; pre-release: true; published: no. Candidate source: `{source}`.\n")


if __name__ == "__main__":
    main()
