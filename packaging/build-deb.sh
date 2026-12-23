#!/bin/bash
# Construit les paquets dans dist/, sans rien signer ni envoyer.
#   packaging/build-deb.sh            paquet .deb pour Ubuntu 24.04
#   packaging/build-deb.sh --source   paquets sources pour le PPA, un par version d'Ubuntu
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")/.."
unset LD_PRELOAD

mode=${1:-}
case $mode in
    '') series=(noble) ;;
    --source) series=(noble resolute stonking tenacious) ;;
    *) echo "usage : $0 [--source]" >&2; exit 2 ;;
esac

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
if ! head -n 1 packaging/debian/changelog | grep -qF "($version-"; then
    echo "La version $version n'est pas en tête de packaging/debian/changelog." >&2
    exit 1
fi
if [[ -n $(git status --porcelain) ]]; then
    echo "Attention : des modifications ne sont pas dans git, à éviter pour une publication." >&2
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
name=infinityclick-$version
tree=$work/$name
mkdir -p "$tree/.cargo" dist

# Archive source commune : fichiers du projet et dépendances Rust.
git ls-files -z --cached --others --exclude-standard | tar -c --null -T - | tar -x -C "$tree"
(cd "$tree" && cargo vendor --quiet --locked vendor > /dev/null)
cat > "$tree/.cargo/config.toml" <<'EOF'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
EOF
orig=$work/infinityclick_$version.orig.tar.gz
# Reproductible : même contenu, même fichier. Launchpad refuse deux archives différentes
# pour une même version.
tar -c --sort=name --mtime="@$(git log -1 --format=%ct)" --owner=0 --group=0 --numeric-owner \
    --mode=go=rX,u+rw -C "$work" "$name" | gzip -n -9 > "$orig"

for serie in "${series[@]}"; do
    build=$work/$serie
    mkdir "$build"
    cp "$orig" "$build/"
    tar -x -C "$build" -f "$orig"
    cp -r packaging/debian "$build/$name/debian"
    rust='cargo (>= 1.85), rustc (>= 1.85)'
    [[ $serie == noble ]] && rust='cargo-1.89, rustc-1.89'
    sed -i "s/@RUST@/$rust/" "$build/$name/debian/control"
    sed -i "s/@SERIES@/$serie/g" "$build/$name/debian/changelog"
    if [[ $mode == --source ]]; then
        (cd "$build/$name" && dpkg-buildpackage -S -sa -d -us -uc)
    else
        # -d : accepte un Rust installé autrement que par les paquets d'Ubuntu.
        (cd "$build/$name" && dpkg-buildpackage -b -d -us -uc)
    fi
    find "$build" -maxdepth 1 -type f -exec cp -t dist {} +
done
ls -l dist
