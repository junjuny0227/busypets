#!/bin/sh
# pet-core의 직접 의존성이 serde, serde_json, regex뿐인지 검사한다.
# 허용 목록 밖의 의존성이 있으면 그 이름을 출력하고 1로 끝난다.
set -eu

cd "$(dirname "$0")/.."

tree=$(cargo tree -p pet-core -e normal --depth 1 --prefix depth --format '{p}') || {
    echo "check-core-deps: cargo tree failed" >&2
    exit 1
}

# 깊이 1인 줄만 고른다(앞의 숫자가 깊이). 이름은 첫 단어다.
deps=$(printf '%s\n' "$tree" | sed -n 's/^1\([^ ]*\) .*/\1/p')

offenders=""
for dep in $deps; do
    case "$dep" in
        serde | serde_json | regex) ;;
        *) offenders="$offenders $dep" ;;
    esac
done

if [ -n "$offenders" ]; then
    echo "check-core-deps: pet-core has disallowed dependencies:$offenders" >&2
    exit 1
fi
exit 0
