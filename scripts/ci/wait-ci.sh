#!/usr/bin/env bash
# Wait for the newest non-cancelled ci.yml run on a commit.
# Prints passed=true or passed=false. Appends the same line to $GITHUB_OUTPUT when set.
# Exits 1 when that run failed or the wait timed out. Needs gh with GH_TOKEN and GH_REPO, and jq.
set -euo pipefail

sha=${1:?usage: wait-ci.sh <commit-sha>}
grace=${WAIT_CI_GRACE:-120}
timeout=${WAIT_CI_TIMEOUT:-2700}
interval=${WAIT_CI_INTERVAL:-30}
start=$SECONDS

output() {
  echo "passed=$1"
  if [ -n "${GITHUB_OUTPUT:-}" ]; then echo "passed=$1" >> "$GITHUB_OUTPUT"; fi
}

while :; do
  runs=$(gh run list --workflow ci.yml --commit "$sha" --limit 20 --json databaseId,status,conclusion)
  run=$(jq -c 'map(select(.conclusion != "cancelled")) | .[0] // empty' <<<"$runs")
  elapsed=$((SECONDS - start))

  if [ -z "$run" ]; then
    if [ "$elapsed" -ge "$grace" ]; then
      output false
      exit 0
    fi
  else
    id=$(jq -r .databaseId <<<"$run")
    status=$(jq -r .status <<<"$run")
    conclusion=$(jq -r .conclusion <<<"$run")
    if [ "$status" = completed ]; then
      if [ "$conclusion" = success ]; then
        output true
        exit 0
      fi
      echo "::error::CI run $id on $sha ended with conclusion '$conclusion'. Fix CI, then push a new tag." >&2
      exit 1
    fi
  fi

  if [ "$elapsed" -ge "$timeout" ]; then
    echo "::error::Timed out after ${timeout}s waiting for CI on $sha" >&2
    exit 1
  fi
  sleep "$interval"
done
