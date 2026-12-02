#!/usr/bin/env sh
# Re-copies the admin-ui build (brand admin + retailer portal) into
# crates/obx-portal-ui/dist, where it is embedded in the obx-portal-ui crate
# and the node-rs binary.
#
#   scripts/update-ui.sh [path-to-admin-ui-checkout]   (default: ../admin-ui)
#
# Set BUILD=1 to run "bun install --frozen-lockfile && bun run build" in the admin-ui checkout first;
# otherwise its committed dist/ is used as is.
set -eu
HERE="$(cd "$(dirname "$0")/.." && pwd)"
UI="${1:-$HERE/../admin-ui}"
DEST="$HERE/crates/obx-portal-ui/dist"
if [ "${BUILD:-0}" = "1" ]; then
  (cd "$UI" && bun install --frozen-lockfile && bun run build)
fi
if [ ! -f "$UI/dist/index.html" ] || [ ! -f "$UI/dist/locales/en.json" ]; then
  echo "no admin-ui build found at $UI/dist (run with BUILD=1, or bun install --frozen-lockfile && bun run build there)" >&2
  exit 1
fi
rm -rf "$DEST"
mkdir -p "$DEST"
cp -R "$UI/dist/." "$DEST/"
(cd "$UI" && git rev-parse HEAD 2>/dev/null || echo unknown) > "$DEST/ADMIN_UI_COMMIT"
echo "vendored admin-ui $(cat "$DEST/ADMIN_UI_COMMIT") into crates/obx-portal-ui/dist"
