#!/usr/bin/env bash
set -euo pipefail

repo=$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)
dir=$(mktemp -d)
trap 'chmod u+w "$dir/bundle" "$dir/bundle/nested"; rm -r "$dir"' EXIT
export XDG_CACHE_HOME="$dir/cache"
mkdir -p "$dir/bundle/nested" "$dir/bin"
printf 'fixture\n' > "$dir/config"
cp "$dir/config" "$dir/bundle/nested/index.js"
ln -s bundle "$dir/bundle-link"
ln -s nested/index.js "$dir/bundle/internal"
ln -s "$dir/bundle/nested/index.js" "$dir/bundle/abs-internal"
ln -s ../config "$dir/bundle/external"
chmod a-w "$dir/bundle" "$dir/bundle/nested"

cat > "$dir/bin/plinth-project" <<'SH'
#!/usr/bin/env bash
set -euo pipefail
if [[ -n ${GENERATOR_RAN_MARKER:-} ]]; then
  : > "$GENERATOR_RAN_MARKER"
fi
bundle=source/website/widgets/demo
root=$(realpath -e "$bundle")
test "$(cat "$bundle/internal")" = fixture
test "$(readlink "$bundle/internal")" = nested/index.js
test "$(realpath -e "$bundle/abs-internal")" = "$root/nested/index.js"
test "$(readlink "$bundle/external")" = ../config
case "$(realpath -e "$bundle/external")" in
  "$root"/*) exit 1 ;;
esac
SH
cp "$dir/bin/plinth-project" "$dir/bin/plinth-company"
chmod +x "$dir/bin/"*
umask 022

nix-instantiate --eval --strict --json --expr "
  let
    lib = {
      escapeShellArg = builtins.toJSON;
      inherit (builtins) listToAttrs concatStringsSep;
      imap0 = f: xs: builtins.genList (i: f i (builtins.elemAt xs i)) (builtins.length xs);
      concatImapStringsSep = _: _: _: \"\";
      optionalString = b: x: if b then x else \"\";
      optionalAttrs = b: x: if b then x else {};
    };
    sites = import $repo/nix/project-site.nix {
      inherit lib;
      pkgs.stdenvNoCC.mkDerivation = x: x;
      plinthProject = \"unused\";
      plinthCompany = \"unused\";
    };
    args = { pname = \"fixture\"; domain = \"example.test\"; widgets.demo = \"unused\"; };
  in [(sites.mkProjectSite args).buildPhase (sites.mkCompanySite args).buildPhase]
" > "$dir/phases.json"
for index in 0 1; do
  mkdir "$dir/build-$index"
  jq -r ".[$index]" "$dir/phases.json" > "$dir/build.sh"
  (
    cd "$dir/build-$index"
    config="$dir/config" widget_0="$dir/bundle-link" PATH="$dir/bin:$PATH" bash -e "$dir/build.sh"
  )
  mkdir -p "$dir/collide-$index/source/website/widgets/demo"
  marker="$dir/collide-$index/generator-ran"
  if (
    cd "$dir/collide-$index"
    config="$dir/config" widget_0="$dir/bundle-link" GENERATOR_RAN_MARKER="$marker" \
      PATH="$dir/bin:$PATH" bash -e "$dir/build.sh" >/dev/null 2>&1
  ); then
    echo "expected staging collision to fail" >&2
    exit 1
  fi
  test ! -e "$marker"
  test ! -L "$dir/collide-$index/source/website/widgets/demo/bundle-link"
done
