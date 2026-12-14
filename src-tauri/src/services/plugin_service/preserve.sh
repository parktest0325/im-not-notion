# B55. Preserve files ignored by plugin sync on the same host only.
# Both paths are absolute. The freshly extracted stage contains no symlinks.
set -eu
cd "$1"
find . ! -name . -name '.*' -prune -exec sh -c '
    set -eu
    dest=$1
    shift
    for name do
        parent=$(dirname "$name")
        mkdir -p "$dest/$parent"
        cp -PRp "$name" "$dest/$parent/"
    done
' sh "$2" {} +
