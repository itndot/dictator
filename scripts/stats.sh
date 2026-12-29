#!/usr/bin/env bash
# scripts/stats.sh — сводка для владельца: скачивания с GitHub и проверки обновлений по логу раздачи.
# В приложении и на страницах счётчиков нет: считаем только то, что и так видит GitHub и nginx раздачи.
# Сервер раздачи — из scripts/publish.conf (DL_HOST; контейнер — DL_CONTAINER, по умолчанию dictator-dl). Без publish.conf печатается только GitHub-часть.
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
[ -f "$ROOT/scripts/publish.conf" ] && source "$ROOT/scripts/publish.conf"
REPO="${GH_REPO:-itndot/dictator}"
DAYS="${1:-14}"

echo "=== GitHub Releases ($REPO): скачивания ==="
gh api "repos/$REPO/releases" --paginate -q '.[] | .tag_name as $t | .assets[] | [$t, .name, .download_count] | @tsv' 2>/dev/null \
  | awk -F'\t' '{printf "%-8s %-24s %6d\n", $1, $2, $3; sum[$1]+=$3; all+=$3} END {for (t in sum) printf "  итого %-8s %6d\n", t, sum[t]; printf "  ВСЕГО %13d\n", all}' \
  || echo "gh недоступен"
echo "  (Dictator.dmg и Dictator-<версия>.dmg — один файл: ссылка «latest» и ссылка на версию считаются отдельно)"

echo
if [ -z "${DL_HOST:-}" ]; then echo "DL_HOST не задан (scripts/publish.conf) — серверная часть пропущена"; exit 0; fi
echo "=== Раздача: запросы appcast.xml за последние $DAYS дн. ==="
LOG=$(mktemp); trap 'rm -f "$LOG"' EXIT
ssh -o BatchMode=yes -o ConnectTimeout=10 "$DL_HOST" "docker logs ${DL_CONTAINER:-dictator-dl} 2>&1" > "$LOG" || { echo "не удалось прочитать лог раздачи"; exit 1; }
python3 -I - "$DAYS" "$LOG" <<'PY'

import sys, re, collections, datetime
days = int(sys.argv[1]); now = datetime.datetime.now(datetime.timezone.utc)
rx = re.compile(r'^(\S+) - - \[([^\]]+)\] "(?:GET|HEAD) (\S+) [^"]*" (\d{3}) \d+ "[^"]*" "([^"]*)" "([^"]*)"')
per_day = collections.defaultdict(lambda: [0, set()])
ver = collections.defaultdict(set); first_seen = {}
live = set(); all_clients = set(); n = 0
for line in open(sys.argv[2], encoding="utf-8", errors="replace"):
    m = rx.match(line)
    if not m or not m.group(3).startswith("/dictator/appcast.xml"): continue
    peer, ts, _, code, ua, xff = m.groups()
    t = datetime.datetime.strptime(ts, "%d/%b/%Y:%H:%M:%S %z")
    if (now - t).days >= days: continue
    client = (xff.split(",")[0].strip() if xff and xff != "-" else peer)   # настоящий адрес клиента — первый в X-Forwarded-For
    d = t.astimezone().strftime("%Y-%m-%d")
    app = ua.startswith("Dictator/")     # Sparkle шлёт «Dictator/<build> Sparkle/<версия>»; остальное — браузеры и curl
    per_day[d][0] += 1
    if app: per_day[d][1].add(client); ver[ua.split(" ")[0]].add(client); all_clients.add(client)
    if app and (now - t).total_seconds() < 86400: live.add(client)
    n += 1
print(f"{"день":<12}{"запросов":>9}{"клиентов приложения":>22}")
for d in sorted(per_day): print(f"{d:<12}{per_day[d][0]:>9}{len(per_day[d][1]):>22}")
print()
print(f"Оценка «живых» установок (уникальных адресов приложения за {days} дн.): {len(all_clients)}; за последние сутки: {len(live)}")
print("(приложение проверяет обновления раз в сутки; общий NAT склеивает клиентов, смена сети — дробит)")
if ver:
    print("Версии клиентов (по User-Agent):")
    for v, s in sorted(ver.items()): print(f"  {v:<18}{len(s):>4}")
print(f"Всего запросов appcast в логе за период: {n}")
PY
