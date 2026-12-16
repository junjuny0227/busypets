#!/bin/sh
# 앱의 CPU·메모리와 hook 지연을 잰다(계획 4 Task 12).
#
#   sh scripts/measure.sh <pid> [초]
#     3초 기다린 뒤 [초](기본 60) 동안 CPU 평균(ps -o time= 차이 / 초)과 1초 표본의 최대,
#     끝에 vmmap --summary의 Physical footprint와 (peak)를 출력한다.
#   sh scripts/measure.sh --hook <실행 파일> <fixture> [횟수]
#     fixture의 .input만 stdin으로 넣어 `hook --agent claude`를 [횟수](기본 50)번 실행하고
#     p50, p95, max(ms), 0이 아닌 종료 코드 수, stdout 바이트 합을 출력한다.
#     앱 소켓은 BUSYPETS_DATA_DIR로 고른다. Claude는 CLAUDE_CODE_ENTRYPOINT=cli가 있어야 숨지 않는다.
set -eu

cpu_seconds() {
	# ps -o time= : [[dd-]hh:]mm:ss.cc
	ps -o time= -p "$1" | awk '{
		n = split($1, a, ":"); s = 0
		for (i = 1; i <= n; i++) { v = a[i]; if (index(v, "-")) { split(v, d, "-"); s = s * 24 + d[1] * 24; v = d[2] } s = s * 60 + v }
		printf "%.3f", s
	}'
}

if [ "${1:-}" = "--hook" ]; then
	exe=$2
	fixture=$3
	runs=${4:-50}
	input=$(mktemp)
	out=$(mktemp)
	jq -c .input "$fixture" >"$input"
	# 시각은 zsh의 $EPOCHREALTIME(내장)으로 잰다. 외부 시계 프로세스의 시작 시간이 섞이지 않게 한다.
	summary=$(EXE="$exe" IN="$input" OUT="$out" RUNS="$runs" zsh -c '
		zmodload zsh/datetime
		fails=0; bytes=0
		for i in {1..$RUNS}; do
			t0=$EPOCHREALTIME
			got=$(CLAUDE_CODE_ENTRYPOINT=cli "$EXE" hook --agent claude <"$IN") || fails=$((fails + 1))
			t1=$EPOCHREALTIME
			bytes=$((bytes + ${#got}))
			printf "%.3f\n" $(( (t1 - t0) * 1000 )) >>"$OUT"
		done
		echo "$fails $bytes"')
	fails=${summary% *}
	bytes=${summary#* }
	rm -f "$input"
	sort -n "$out" | awk -v fails="$fails" -v bytes="$bytes" '
		{ v[NR] = $1 }
		END {
			p50 = v[int((NR + 1) * 0.50)]; p95 = v[int(NR * 0.95 + 0.999)]
			printf "runs %d  p50 %.1fms  p95 %.1fms  max %.1fms  nonzero_exit %d  stdout_bytes %d\n", NR, p50, p95, v[NR], fails, bytes
		}'
	rm -f "$out"
	exit 0
fi

pid=$1
secs=${2:-60}
sleep 3
start=$(cpu_seconds "$pid")
prev=$start
max=0
i=0
while [ "$i" -lt "$secs" ]; do
	sleep 1
	now=$(cpu_seconds "$pid")
	max=$(echo "$now $prev $max" | awk '{ d = ($1 - $2) * 100; if (d > $3) print d; else print $3 }')
	prev=$now
	i=$((i + 1))
done
echo "$start $prev $secs $max" | awk '{ printf "cpu avg %.2f%%  max(1s) %.1f%%\n", ($2 - $1) / $3 * 100, $4 }'
vmmap --summary "$pid" 2>/dev/null | grep -E '^Physical footprint'
